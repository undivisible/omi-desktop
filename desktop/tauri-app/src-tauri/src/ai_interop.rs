//! AI interop layer — bridges omi's multimodal meeting AI with the rotary (rx4)
//! dedicated agent so they act as one coherent system.
//!
//! The layer has three parts:
//! - [`InteropBus`]: a pub/sub channel carrying [`InteropEvent`] values that both
//!   AI stacks publish to and subscribe from.
//! - [`SharedContext`]: shared handles to `rx4::SkillEngine` and
//!   `rx4::GraphMemory` so meeting insights and rotary skills share one
//!   skill/memory layer.
//! - [`bridge_meeting_to_rotary`] / [`bridge_rotary_to_meeting`]: directional
//!   bridges that convert meeting insights into rotary context/tasks and rotary
//!   skills into meeting suggestion context.
//!
//! See `docs/ai-interop-design.md` for the full architecture.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use chrono::Utc;
use serde::{Deserialize, Serialize};
use thiserror::Error;
use tokio::sync::broadcast;

use rx4::graph_memory::{GraphMemory, MemoryEdge, MemoryNode, NodeType};
use rx4::skill_engine::SkillEngine;

/// Errors returned by the interop layer.
#[derive(Debug, Error)]
pub enum InteropError {
    #[error("interop bus publish failed: {0}")]
    Publish(String),
    #[error("shared context lock poisoned: {0}")]
    Lock(String),
    #[error("skill not found: {0}")]
    SkillNotFound(String),
}

/// A skill suggestion derived from a rotary skill, ready for the meeting AI to
/// inject into a live suggestion prompt.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SkillSuggestion {
    pub id: String,
    pub name: String,
    pub description: String,
    pub trigger_patterns: Vec<String>,
    pub instructions: String,
}

/// A meeting insight published by the multimodal meeting AI.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MeetingInsight {
    pub id: String,
    pub headline: String,
    pub category: String,
    pub confidence: f64,
    /// Whether the insight describes something the rotary agent could act on.
    pub actionable: bool,
    pub source: String,
}

/// A task suggested for the rotary agent to pick up, typically derived from an
/// actionable [`MeetingInsight`].
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TaskSuggested {
    pub id: String,
    pub title: String,
    pub description: String,
    pub priority: String,
    pub source_insight_id: String,
    pub due_hint: Option<String>,
}

/// A skill learned by the rotary agent, published so the meeting AI can surface
/// it as suggestion context.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SkillLearned {
    pub skill_id: String,
    pub name: String,
    pub description: String,
    pub trigger_patterns: Vec<String>,
    pub confidence: f64,
}

/// A generic context update published when shared state changes.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ContextUpdated {
    /// What changed: "graph", "skills", "meeting", "rotary".
    pub scope: String,
    pub summary: String,
}

/// Events flowing over the [`InteropBus`]. Both AI systems are producers and
/// consumers.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum InteropEvent {
    /// An actionable observation from the meeting AI (insight_engine, etc.).
    MeetingInsight(MeetingInsight),
    /// The rotary agent created or significantly updated a skill.
    SkillLearned(SkillLearned),
    /// A concrete task handed off to the rotary agent.
    TaskSuggested(TaskSuggested),
    /// Shared context changed (graph node added, skill saved, etc.).
    ContextUpdated(ContextUpdated),
}

impl InteropEvent {
    /// Short tag identifying the event variant, useful for logging/filtering.
    pub fn kind(&self) -> &'static str {
        match self {
            Self::MeetingInsight(_) => "meeting_insight",
            Self::SkillLearned(_) => "skill_learned",
            Self::TaskSuggested(_) => "task_suggested",
            Self::ContextUpdated(_) => "context_updated",
        }
    }
}

/// A pub/sub bus carrying [`InteropEvent`] values between the meeting AI and the
/// rotary agent. Built on `tokio::sync::broadcast` so multiple subscribers can
/// observe the same stream of events.
#[derive(Clone)]
pub struct InteropBus {
    tx: broadcast::Sender<InteropEvent>,
}

impl InteropBus {
    /// Create a new bus with the given channel capacity. Slow subscribers that
    /// fall behind by more than `capacity` events will miss events (Lagged).
    pub fn new(capacity: usize) -> Self {
        let (tx, _rx) = broadcast::channel(capacity.max(1));
        Self { tx }
    }

    /// Publish an event to all current subscribers. If there are no
    /// subscribers the event is silently dropped (notification-bus
    /// semantics — producers never block on absent consumers).
    pub fn publish(&self, event: InteropEvent) -> Result<(), InteropError> {
        match self.tx.send(event) {
            Ok(_) => Ok(()),
            Err(_) => Ok(()),
        }
    }

    /// Subscribe to the bus. Each subscriber gets its own receiver starting from
    /// the next published event.
    pub fn subscribe(&self) -> broadcast::Receiver<InteropEvent> {
        self.tx.subscribe()
    }

    /// Number of active subscribers.
    pub fn subscriber_count(&self) -> usize {
        self.tx.receiver_count()
    }
}

impl Default for InteropBus {
    fn default() -> Self {
        Self::new(256)
    }
}

/// Shared handles to the unified skill engine and graph memory. Both AI stacks
/// read and write through these so there is a single source of truth for skills
/// and memory.
pub struct SharedContext {
    pub skills: Arc<Mutex<SkillEngine>>,
    pub graph: Arc<Mutex<GraphMemory>>,
}

impl SharedContext {
    /// Create a new shared context. `skills_dir` is where the `SkillEngine`
    /// persists learned skills; the graph memory starts empty.
    pub fn new(skills_dir: PathBuf) -> Self {
        Self {
            skills: Arc::new(Mutex::new(SkillEngine::new(skills_dir))),
            graph: Arc::new(Mutex::new(GraphMemory::new())),
        }
    }

    /// Create a shared context from pre-existing engine/graph handles, useful
    /// when wiring into an already-constructed `RotaryAssistant`.
    pub fn from_handles(skills: Arc<Mutex<SkillEngine>>, graph: Arc<Mutex<GraphMemory>>) -> Self {
        Self { skills, graph }
    }

    /// Add a meeting-derived node to the shared graph memory and return the id
    /// under which it was stored.
    pub fn add_meeting_node(&self, node: MemoryNode) -> Result<String, InteropError> {
        let id = self
            .graph
            .lock()
            .map_err(|e| InteropError::Lock(e.to_string()))?
            .add_node(node);
        Ok(id)
    }

    /// Link two nodes in the shared graph memory.
    pub fn add_edge(&self, edge: MemoryEdge) -> Result<(), InteropError> {
        self.graph
            .lock()
            .map_err(|e| InteropError::Lock(e.to_string()))?
            .add_edge(edge)
            .map_err(|e| InteropError::Lock(e.to_string()))
    }

    /// Keyword search across the shared skill engine. Returns suggestions
    /// formatted for the meeting AI.
    pub fn search_skills(&self, query: &str) -> Result<Vec<SkillSuggestion>, InteropError> {
        let skills = self
            .skills
            .lock()
            .map_err(|e| InteropError::Lock(e.to_string()))?;
        Ok(skills
            .search(query)
            .into_iter()
            .map(|s| SkillSuggestion {
                id: s.id.clone(),
                name: s.name.clone(),
                description: s.description.clone(),
                trigger_patterns: s.trigger_patterns.clone(),
                instructions: s.instructions.clone(),
            })
            .collect())
    }

    /// Look up a single skill by id for the meeting AI.
    pub fn skill_for_meeting(
        &self,
        skill_id: &str,
    ) -> Result<Option<SkillSuggestion>, InteropError> {
        let skills = self
            .skills
            .lock()
            .map_err(|e| InteropError::Lock(e.to_string()))?;
        Ok(skills.get(skill_id).map(|s| SkillSuggestion {
            id: s.id.clone(),
            name: s.name.clone(),
            description: s.description.clone(),
            trigger_patterns: s.trigger_patterns.clone(),
            instructions: s.instructions.clone(),
        }))
    }
}

/// Classify a meeting insight's category into a graph memory [`NodeType`].
fn insight_node_type(category: &str) -> NodeType {
    match category.to_ascii_lowercase().as_str() {
        "bug" | "defect" | "issue" => NodeType::Bug,
        "feature" | "request" => NodeType::Feature,
        "decision" | "choice" => NodeType::Decision,
        "pattern" | "technique" | "practice" => NodeType::Pattern,
        "concept" | "idea" => NodeType::Concept,
        _ => NodeType::Other,
    }
}

/// Convert a meeting insight into rotary context: insert a memory node into the
/// shared graph, publish a `TaskSuggested` event for actionable insights, and
/// emit a `ContextUpdated` event. Returns the suggested task (if the insight
/// was actionable) so callers can additionally enqueue it on a rotary session.
pub fn bridge_meeting_to_rotary(
    insight: &MeetingInsight,
    context: &SharedContext,
    bus: &InteropBus,
) -> Result<Option<TaskSuggested>, InteropError> {
    let node = MemoryNode {
        id: format!("meeting:{}", insight.id),
        label: insight.headline.clone(),
        node_type: insight_node_type(&insight.category),
        description: format!(
            "meeting insight (confidence {:.2}, source {}): {}",
            insight.confidence, insight.source, insight.headline
        ),
        source_file: None,
        source_location: Some(format!("meeting:{}", insight.id)),
        tags: vec!["meeting".to_string(), insight.category.clone()],
        created_at: Utc::now(),
    };
    context.add_meeting_node(node)?;

    let _ = bus.publish(InteropEvent::ContextUpdated(ContextUpdated {
        scope: "graph".to_string(),
        summary: format!("added meeting insight node: {}", insight.headline),
    }));

    if !insight.actionable {
        return Ok(None);
    }

    let task = TaskSuggested {
        id: format!("task:{}", insight.id),
        title: insight.headline.clone(),
        description: format!(
            "Follow up on meeting insight ({}): {}",
            insight.category, insight.headline
        ),
        priority: if insight.confidence >= 0.75 {
            "high".to_string()
        } else {
            "normal".to_string()
        },
        source_insight_id: insight.id.clone(),
        due_hint: None,
    };
    bus.publish(InteropEvent::TaskSuggested(task.clone()))?;
    Ok(Some(task))
}

/// Make a rotary skill available to the meeting AI as a [`SkillSuggestion`].
/// Looks the skill up in the shared skill engine and returns it formatted for
/// injection into a meeting suggestion prompt. Returns `None` if the skill id
/// is unknown.
pub fn bridge_rotary_to_meeting(
    skill_id: &str,
    context: &SharedContext,
) -> Result<Option<SkillSuggestion>, InteropError> {
    context.skill_for_meeting(skill_id)
}

/// Publish a [`SkillLearned`] event for a skill id after the rotary agent has
/// created or updated it. The skill is read from the shared skill engine.
pub fn publish_skill_learned(
    skill_id: &str,
    context: &SharedContext,
    bus: &InteropBus,
) -> Result<(), InteropError> {
    let suggestion = context
        .skill_for_meeting(skill_id)?
        .ok_or_else(|| InteropError::SkillNotFound(skill_id.to_string()))?;
    bus.publish(InteropEvent::SkillLearned(SkillLearned {
        skill_id: suggestion.id,
        name: suggestion.name,
        description: suggestion.description,
        trigger_patterns: suggestion.trigger_patterns,
        confidence: 0.5,
    }))?;
    Ok(())
}

/// Collect the set of event kinds observed on a bus within a test. Subscribes
/// and drains until the channel is empty or the receiver lags.
#[cfg(test)]
fn drain_kinds(rx: &mut broadcast::Receiver<InteropEvent>) -> Vec<&'static str> {
    let mut kinds = Vec::new();
    while let Ok(event) = rx.try_recv() {
        kinds.push(event.kind());
    }
    kinds
}

/// Deduplicate a vector of strings preserving first-seen order.
#[cfg(test)]
fn dedup_preserve_order(items: Vec<String>) -> Vec<String> {
    use std::collections::HashSet;
    let mut seen = HashSet::new();
    items
        .into_iter()
        .filter(|s| seen.insert(s.clone()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use rx4::graph_memory::EdgeRelation;

    fn test_context() -> SharedContext {
        let dir = std::env::temp_dir().join(format!(
            "omi-interop-test-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        SharedContext::new(dir)
    }

    fn sample_insight(actionable: bool) -> MeetingInsight {
        MeetingInsight {
            id: "login-redirect-bug".to_string(),
            headline: "Follow up on login redirect bug".to_string(),
            category: "bug".to_string(),
            confidence: 0.9,
            actionable,
            source: "audio_capture".to_string(),
        }
    }

    #[test]
    fn event_kind_tags_each_variant() {
        assert_eq!(
            InteropEvent::MeetingInsight(sample_insight(true)).kind(),
            "meeting_insight"
        );
        assert_eq!(
            InteropEvent::SkillLearned(SkillLearned {
                skill_id: "s".into(),
                name: "n".into(),
                description: "d".into(),
                trigger_patterns: vec![],
                confidence: 0.0,
            })
            .kind(),
            "skill_learned"
        );
        assert_eq!(
            InteropEvent::TaskSuggested(TaskSuggested {
                id: "t".into(),
                title: "t".into(),
                description: "d".into(),
                priority: "normal".into(),
                source_insight_id: "i".into(),
                due_hint: None,
            })
            .kind(),
            "task_suggested"
        );
        assert_eq!(
            InteropEvent::ContextUpdated(ContextUpdated {
                scope: "graph".into(),
                summary: "s".into(),
            })
            .kind(),
            "context_updated"
        );
    }

    #[tokio::test]
    async fn bus_publish_delivers_to_subscribers() {
        let bus = InteropBus::new(16);
        let mut rx = bus.subscribe();
        assert_eq!(bus.subscriber_count(), 1);

        bus.publish(InteropEvent::MeetingInsight(sample_insight(true)))
            .unwrap();

        let received = rx.recv().await.unwrap();
        match received {
            InteropEvent::MeetingInsight(m) => {
                assert_eq!(m.headline, "Follow up on login redirect bug");
            }
            _ => panic!("expected MeetingInsight"),
        }
    }

    #[test]
    fn bus_default_capacity_is_positive() {
        let bus = InteropBus::default();
        let _rx = bus.subscribe();
        assert!(bus.subscriber_count() >= 1);
    }

    #[test]
    fn bridge_meeting_to_rotary_inserts_graph_node_for_non_actionable() {
        let context = test_context();
        let bus = InteropBus::new(16);
        let mut rx = bus.subscribe();

        let task = bridge_meeting_to_rotary(&sample_insight(false), &context, &bus).unwrap();
        assert!(task.is_none());

        let graph = context.graph.lock().unwrap();
        assert_eq!(graph.stats().node_count, 1);
        drop(graph);

        let kinds = drain_kinds(&mut rx);
        assert!(kinds.contains(&"context_updated"));
        assert!(!kinds.contains(&"task_suggested"));
    }

    #[test]
    fn bridge_meeting_to_rotary_emits_task_for_actionable() {
        let context = test_context();
        let bus = InteropBus::new(16);
        let mut rx = bus.subscribe();

        let task = bridge_meeting_to_rotary(&sample_insight(true), &context, &bus).unwrap();
        let task = task.expect("actionable insight should produce a task");
        assert_eq!(task.source_insight_id, "login-redirect-bug");
        assert_eq!(task.priority, "high");

        let kinds = drain_kinds(&mut rx);
        assert!(kinds.contains(&"context_updated"));
        assert!(kinds.contains(&"task_suggested"));
    }

    #[test]
    fn bridge_meeting_to_rotary_classifies_bug_category() {
        let context = test_context();
        let bus = InteropBus::new(16);

        bridge_meeting_to_rotary(&sample_insight(true), &context, &bus).unwrap();

        let graph = context.graph.lock().unwrap();
        let node = graph.get_node("meeting:login-redirect-bug").unwrap();
        assert_eq!(node.node_type, NodeType::Bug);
    }

    #[test]
    fn bridge_rotary_to_meeting_returns_known_skill() {
        let context = test_context();
        let skill = context
            .skills
            .lock()
            .unwrap()
            .create_from_pattern(
                "Git bisect debugging",
                "Bisect commits to find regressions",
                "Run git bisect between last known good and bad",
                vec!["regression".to_string(), "bisect".to_string()],
            )
            .unwrap();

        let suggestion = bridge_rotary_to_meeting(&skill.id, &context)
            .unwrap()
            .expect("skill should be found");
        assert_eq!(suggestion.name, "Git bisect debugging");
        assert_eq!(suggestion.trigger_patterns.len(), 2);
    }

    #[test]
    fn bridge_rotary_to_meeting_returns_none_for_unknown() {
        let context = test_context();
        let suggestion = bridge_rotary_to_meeting("nope", &context).unwrap();
        assert!(suggestion.is_none());
    }

    #[test]
    fn search_skills_returns_matching_suggestions() {
        let context = test_context();
        context
            .skills
            .lock()
            .unwrap()
            .create_from_pattern(
                "Regex debugging",
                "Debug regex patterns",
                "Use a regex tester",
                vec!["regex".to_string()],
            )
            .unwrap();

        let results = context.search_skills("regex").unwrap();
        assert_eq!(results.len(), 1);
        assert!(results[0].name.contains("Regex"));

        let empty = context.search_skills("nonexistent").unwrap();
        assert!(empty.is_empty());
    }

    #[test]
    fn publish_skill_learned_emits_event() {
        let context = test_context();
        let bus = InteropBus::new(16);
        let mut rx = bus.subscribe();

        let skill = context
            .skills
            .lock()
            .unwrap()
            .create_from_pattern("Skill one", "desc", "do the thing", vec![])
            .unwrap();

        publish_skill_learned(&skill.id, &context, &bus).unwrap();

        let kinds = drain_kinds(&mut rx);
        assert!(kinds.contains(&"skill_learned"));
    }

    #[test]
    fn publish_skill_learned_errors_for_unknown_skill() {
        let context = test_context();
        let bus = InteropBus::new(16);
        let err = publish_skill_learned("missing", &context, &bus).unwrap_err();
        assert!(matches!(err, InteropError::SkillNotFound(_)));
    }

    #[test]
    fn dedup_preserve_order_keeps_first_occurrence() {
        let input = vec![
            "a".to_string(),
            "b".to_string(),
            "a".to_string(),
            "c".to_string(),
            "b".to_string(),
        ];
        assert_eq!(dedup_preserve_order(input), vec!["a", "b", "c"]);
    }

    #[test]
    fn insight_node_type_maps_known_categories() {
        assert_eq!(insight_node_type("bug"), NodeType::Bug);
        assert_eq!(insight_node_type("Bug"), NodeType::Bug);
        assert_eq!(insight_node_type("feature"), NodeType::Feature);
        assert_eq!(insight_node_type("decision"), NodeType::Decision);
        assert_eq!(insight_node_type("pattern"), NodeType::Pattern);
        assert_eq!(insight_node_type("concept"), NodeType::Concept);
        assert_eq!(insight_node_type("unknown"), NodeType::Other);
    }

    #[test]
    fn add_edge_links_two_nodes() {
        let context = test_context();
        let a = context
            .add_meeting_node(MemoryNode {
                id: "meeting:a".to_string(),
                label: "A".to_string(),
                node_type: NodeType::Bug,
                description: "bug a".to_string(),
                source_file: None,
                source_location: None,
                tags: vec![],
                created_at: Utc::now(),
            })
            .unwrap();
        let b = context
            .add_meeting_node(MemoryNode {
                id: "meeting:b".to_string(),
                label: "B".to_string(),
                node_type: NodeType::Pattern,
                description: "pattern b".to_string(),
                source_file: None,
                source_location: None,
                tags: vec![],
                created_at: Utc::now(),
            })
            .unwrap();
        context
            .add_edge(MemoryEdge {
                source: a.clone(),
                target: b.clone(),
                relation: EdgeRelation::FixedBy,
                confidence: 0.9,
                source_file: None,
            })
            .unwrap();
        let graph = context.graph.lock().unwrap();
        assert_eq!(graph.stats().edge_count, 1);
    }
}
