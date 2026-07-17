//! Insight engine — generates insights from local data.
//! Combines statistical analysis with LLM-based contextual insights
//! that synthesize scan data, conversations, tasks, focus sessions,
//! and the memory graph into actionable observations.

use crate::backend_bridge::{ChatMsg, ChatRequest};
use crate::memory::{Conversation, FocusSession, MemoryDb, MemoryNode, Task};
use crate::scan::{self, ScanSnapshot};
use chrono::{DateTime, Timelike, Utc};
use serde::{Deserialize, Serialize};

pub struct InsightGen {
    pub text: String,
    pub headline: String,
    pub reasoning: String,
    pub category: String,
    pub confidence: f64,
    pub source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct LlmInsight {
    headline: String,
    insight: String,
    reasoning: String,
    category: String,
    confidence: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct LlmInsightResponse {
    insights: Vec<LlmInsight>,
}

const INSIGHT_PROMPT: &str = r#"You are a personal AI assistant analyzing a user's local data to generate actionable insights.

Return ONLY valid JSON in this format:
{"insights":[{"headline":"Short title","insight":"2-3 sentence observation","reasoning":"Why this matters","category":"productivity|health|communication|learning|work patterns|other","confidence":0.0-1.0}]}

Rules:
- Generate 3-6 insights that synthesize across data sources (don't just repeat stats).
- Be specific: reference actual project names, technologies, tasks, or patterns.
- Focus on actionable observations the user can act on.
- Vary categories — don't make everything "productivity".
- If data is sparse, generate observations about what the user is working on.
- Keep headlines under 50 chars. Keep insights under 200 chars.
- If there's not enough data to generate insights, return {"insights":[]}"#;

/// Run the full insight analysis pipeline.
/// First runs statistical analysis, then augments with LLM-based insights.
pub fn analyze(memory: &MemoryDb) -> Vec<InsightGen> {
    let mut insights = Vec::new();

    let convos = memory.list_conversations(100).unwrap_or_default();
    let tasks = memory.list_tasks(None).unwrap_or_default();
    let focus = memory.list_focus_sessions(50).unwrap_or_default();
    let (nodes, edges) = memory.graph().unwrap_or_default();

    // 1. Conversation volume trend
    if let Some(i) = analyze_conversation_trend(&convos) {
        insights.push(i);
    }

    // 2. Task completion rate
    if let Some(i) = analyze_task_completion(&tasks) {
        insights.push(i);
    }

    // 3. Focus time trend
    if let Some(i) = analyze_focus_trend(&focus) {
        insights.push(i);
    }

    // 4. Most active time of day
    if let Some(i) = analyze_active_hours(&convos) {
        insights.push(i);
    }

    // 5. Memory graph summary
    if let Some(i) = analyze_graph(&nodes, &edges) {
        insights.push(i);
    }

    insights
}

/// Run LLM-based insight generation that synthesizes all available data.
/// This is async because it calls the LLM API.
pub async fn analyze_with_llm(
    memory: &MemoryDb,
    api_key: &str,
    endpoint: Option<&str>,
    model: &str,
) -> Result<Vec<InsightGen>, String> {
    let convos = memory.list_conversations(20).map_err(|e| e.to_string())?;
    let tasks = memory.list_tasks(None).map_err(|e| e.to_string())?;
    let focus = memory.list_focus_sessions(20).map_err(|e| e.to_string())?;
    let (nodes, edges) = memory.graph().map_err(|e| e.to_string())?;
    let scan = scan::cached_scan(memory, None);

    let context = build_context(&convos, &tasks, &focus, &nodes, &edges, &scan);
    if context.len() < 100 {
        return Ok(Vec::new());
    }

    let user_msg = format!("{INSIGHT_PROMPT}\n\n--- USER DATA ---\n{context}");

    let messages = vec![ChatMsg {
        role: "user".into(),
        text: user_msg,
    }];

    let req = ChatRequest {
        messages,
        model: model.to_string(),
        api_key: api_key.to_string(),
        endpoint: endpoint.map(str::to_string),
        xai_oauth: false,
        xai_session: String::new(),
    };

    let response = crate::backend_bridge::chat_completion(req)
        .await
        .map_err(|e| format!("insight LLM call failed: {e}"))?;

    parse_llm_insights(&response.content)
}

fn build_context(
    convos: &[Conversation],
    tasks: &[Task],
    focus: &[FocusSession],
    nodes: &[MemoryNode],
    _edges: &[crate::memory::MemoryEdge],
    scan: &ScanSnapshot,
) -> String {
    let mut ctx = String::new();

    // Workspace scan
    ctx.push_str(&format!(
        "WORKSPACE: {} files across {} projects ({}). Technologies: {}. Applications: {}.\n",
        scan.file_count,
        scan.project_names.len(),
        scan.project_names
            .iter()
            .take(10)
            .cloned()
            .collect::<Vec<_>>()
            .join(", "),
        scan.technologies
            .iter()
            .take(10)
            .cloned()
            .collect::<Vec<_>>()
            .join(", "),
        scan.applications
            .iter()
            .take(10)
            .cloned()
            .collect::<Vec<_>>()
            .join(", "),
    ));

    // Recent files
    if !scan.recent_files.is_empty() {
        ctx.push_str(&format!(
            "RECENT FILES: {}\n",
            scan.recent_files
                .iter()
                .take(8)
                .cloned()
                .collect::<Vec<_>>()
                .join(", "),
        ));
    }

    // Conversations
    if !convos.is_empty() {
        ctx.push_str(&format!(
            "CONVERSATIONS: {} recent. Most recent: {}\n",
            convos.len(),
            convos
                .iter()
                .take(5)
                .map(|c| c.title.as_str())
                .collect::<Vec<_>>()
                .join(", "),
        ));
    }

    // Tasks
    if !tasks.is_empty() {
        let incomplete: Vec<_> = tasks.iter().filter(|t| t.status != "complete").collect();
        let complete: Vec<_> = tasks.iter().filter(|t| t.status == "complete").collect();
        ctx.push_str(&format!(
            "TASKS: {} total ({} complete, {} incomplete). Incomplete: {}\n",
            tasks.len(),
            complete.len(),
            incomplete.len(),
            incomplete
                .iter()
                .take(8)
                .map(|t| t.title.as_str())
                .collect::<Vec<_>>()
                .join(", "),
        ));
    }

    // Focus sessions
    if !focus.is_empty() {
        let total_mins: i64 = focus
            .iter()
            .filter_map(|s| s.duration_secs)
            .map(|s| s / 60)
            .sum();
        ctx.push_str(&format!(
            "FOCUS: {} sessions, {} min total. Recent: {}\n",
            focus.len(),
            total_mins,
            focus
                .iter()
                .take(5)
                .map(|s| s.name.as_str())
                .collect::<Vec<_>>()
                .join(", "),
        ));
    }

    // Memory graph
    let meaningful: Vec<_> = nodes
        .iter()
        .filter(|n| n.id != "user" && n.id != "omi")
        .collect();
    if !meaningful.is_empty() {
        ctx.push_str(&format!(
            "KNOWLEDGE GRAPH: {} entities. Top: {}\n",
            meaningful.len(),
            meaningful
                .iter()
                .take(15)
                .map(|n| format!("{} ({})", n.label, n.node_type))
                .collect::<Vec<_>>()
                .join(", "),
        ));
    }

    ctx
}

fn parse_llm_insights(content: &str) -> Result<Vec<InsightGen>, String> {
    let trimmed = content.trim();
    if trimmed.is_empty() {
        return Ok(Vec::new());
    }

    // Try direct parse
    if let Ok(parsed) = serde_json::from_str::<LlmInsightResponse>(trimmed) {
        return Ok(parsed.insights.into_iter().map(llm_to_gen).collect());
    }

    // Find JSON block
    if let Some(start) = trimmed.find('{') {
        if let Some(end) = trimmed.rfind('}') {
            if end > start {
                let candidate = &trimmed[start..=end];
                if let Ok(parsed) = serde_json::from_str::<LlmInsightResponse>(candidate) {
                    return Ok(parsed.insights.into_iter().map(llm_to_gen).collect());
                }
            }
        }
    }

    // Try ```json block
    if let Some(code_start) = trimmed.find("```json") {
        let after = &trimmed[code_start + 7..];
        if let Some(code_end) = after.find("```") {
            let candidate = after[..code_end].trim();
            if let Ok(parsed) = serde_json::from_str::<LlmInsightResponse>(candidate) {
                return Ok(parsed.insights.into_iter().map(llm_to_gen).collect());
            }
        }
    }

    // Try ``` block
    if let Some(code_start) = trimmed.find("```") {
        let after = &trimmed[code_start + 3..];
        if let Some(code_end) = after.find("```") {
            let candidate = after[..code_end].trim();
            if let Ok(parsed) = serde_json::from_str::<LlmInsightResponse>(candidate) {
                return Ok(parsed.insights.into_iter().map(llm_to_gen).collect());
            }
        }
    }

    Err("LLM response did not contain valid insights JSON".to_string())
}

fn llm_to_gen(i: LlmInsight) -> InsightGen {
    InsightGen {
        text: i.insight,
        headline: i.headline,
        reasoning: i.reasoning,
        category: i.category,
        confidence: i.confidence.clamp(0.0, 1.0),
        source: "ai_analysis".into(),
    }
}

fn analyze_conversation_trend(convos: &[Conversation]) -> Option<InsightGen> {
    if convos.len() < 3 {
        return None;
    }
    let total = convos.len();
    let recent = convos
        .iter()
        .filter(|c| {
            if let Ok(dt) = DateTime::parse_from_rfc3339(&c.started_at) {
                let dt_utc: DateTime<Utc> = dt.with_timezone(&Utc);
                (Utc::now() - dt_utc).num_days() < 7
            } else {
                false
            }
        })
        .count();

    let pct = (recent as f64 / total as f64) * 100.0;
    let trend = if pct > 50.0 { "increasing" } else { "steady" };
    let headline = format!("{total} conversations recorded");
    let text = format!(
        "You've had {total} conversations total, with {recent} in the last week ({pct:.0}% recent). \
         Activity is {trend}.", trend = trend
    );
    Some(InsightGen {
        text,
        headline,
        reasoning: format!("{recent} of {total} conversations are from the past 7 days"),
        category: "productivity".into(),
        confidence: (pct / 100.0).clamp(0.3, 0.95),
        source: "local_analysis".into(),
    })
}

fn analyze_task_completion(tasks: &[Task]) -> Option<InsightGen> {
    if tasks.is_empty() {
        return None;
    }
    let total = tasks.len();
    let done = tasks.iter().filter(|t| t.status == "complete").count();
    let rate = if total > 0 {
        done as f64 / total as f64
    } else {
        0.0
    };
    let headline = format!("{done}/{total} tasks completed ({:.0}%)", rate * 100.0);
    let text = if rate > 0.5 {
        format!(
            "Strong task completion at {:.0}%. Keep it up!",
            rate * 100.0
        )
    } else {
        format!(
            "Task completion at {:.0}%. Try breaking down remaining tasks.",
            rate * 100.0
        )
    };
    Some(InsightGen {
        text,
        headline,
        reasoning: format!("{done} complete out of {total} tasks"),
        category: "productivity".into(),
        confidence: 0.7 + (rate * 0.2),
        source: "local_analysis".into(),
    })
}

fn analyze_focus_trend(sessions: &[FocusSession]) -> Option<InsightGen> {
    if sessions.len() < 2 {
        return None;
    }
    let total_mins: i64 = sessions
        .iter()
        .filter_map(|s| s.duration_secs)
        .map(|s| s / 60)
        .sum();
    let headline = format!("{:.0} min total focus time", total_mins as f64);
    let avg = total_mins as f64 / sessions.len() as f64;
    let text = format!(
        "Average focus session: {:.0} min across {} sessions.",
        avg,
        sessions.len()
    );
    Some(InsightGen {
        text,
        headline,
        reasoning: format!(
            "{} sessions, {:.0} min total, {:.0} min avg",
            sessions.len(),
            total_mins as f64,
            avg
        ),
        category: "productivity".into(),
        confidence: 0.6,
        source: "local_analysis".into(),
    })
}

fn analyze_active_hours(convos: &[Conversation]) -> Option<InsightGen> {
    if convos.is_empty() {
        return None;
    }
    let mut hours = [0u32; 24];
    for c in convos {
        if let Ok(dt) = DateTime::parse_from_rfc3339(&c.started_at) {
            hours[dt.hour() as usize] += 1;
        }
    }
    let peak = hours
        .iter()
        .enumerate()
        .max_by_key(|&(_, &c)| c)
        .map(|(h, _)| h)?;
    let headline = format!("Most active around {:02}:00", peak);
    Some(InsightGen {
        text: format!("Your conversations peak at {:02}:00. Consider scheduling focused work outside this window.", peak),
        headline,
        reasoning: format!("Peak hour {:02}:00 with {} conversations", peak, hours[peak]),
        category: "habits".into(),
        confidence: 0.5,
        source: "local_analysis".into(),
    })
}

fn analyze_graph(nodes: &[MemoryNode], edges: &[crate::memory::MemoryEdge]) -> Option<InsightGen> {
    let meaningful: Vec<_> = nodes
        .iter()
        .filter(|n| n.id != "user" && n.id != "omi")
        .collect();
    if meaningful.len() < 3 {
        return None;
    }
    let by_type: std::collections::HashMap<&str, usize> = {
        let mut m = std::collections::HashMap::new();
        for n in &meaningful {
            *m.entry(n.node_type.as_str()).or_insert(0) += 1;
        }
        m
    };
    let top_type = by_type.iter().max_by_key(|(_, &c)| c)?;
    let headline = format!("{} entities in knowledge graph", meaningful.len());
    let text = format!(
        "Your knowledge graph has {} entities, mostly {}s ({}). {} connections tracked.",
        meaningful.len(),
        top_type.0,
        top_type.1,
        edges.len()
    );
    Some(InsightGen {
        text,
        headline,
        reasoning: format!(
            "{} entities, {} edges, dominant type: {} ({})",
            meaningful.len(),
            edges.len(),
            top_type.0,
            top_type.1
        ),
        category: "learning".into(),
        confidence: 0.5,
        source: "local_analysis".into(),
    })
}

/// Store generated insights directly into the DB.
pub fn generate_and_store(memory: &MemoryDb) -> Result<usize, String> {
    let insights = analyze(memory);
    let mut stored = 0usize;
    for i in &insights {
        memory
            .generate_insight(
                &i.text,
                Some(&i.headline),
                Some(&i.reasoning),
                &i.category,
                &i.source,
                i.confidence,
            )
            .map_err(|e| format!("store insight: {e}"))?;
        stored += 1;
    }
    Ok(stored)
}

/// Run LLM-based insight generation and store results.
pub async fn generate_and_store_with_llm(
    memory: &MemoryDb,
    api_key: &str,
    endpoint: Option<&str>,
    model: &str,
) -> Result<usize, String> {
    if api_key.is_empty() {
        return Err("No API key configured for AI insight generation".into());
    }

    let llm_insights = analyze_with_llm(memory, api_key, endpoint, model).await?;
    let mut stored = 0usize;
    for i in &llm_insights {
        memory
            .generate_insight(
                &i.text,
                Some(&i.headline),
                Some(&i.reasoning),
                &i.category,
                &i.source,
                i.confidence,
            )
            .map_err(|e| format!("store insight: {e}"))?;
        stored += 1;
    }
    Ok(stored)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_llm_insights_handles_plain_json() {
        let json = r#"{"insights":[{"headline":"Test","insight":"Test insight","reasoning":"Because","category":"productivity","confidence":0.8}]}"#;
        let result = parse_llm_insights(json).expect("should parse plain JSON");
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].headline, "Test");
        assert_eq!(result[0].source, "ai_analysis");
    }

    #[test]
    fn parse_llm_insights_handles_markdown_wrapped_json() {
        let content = "Here are insights:\n```json\n{\"insights\":[{\"headline\":\"Focus\",\"insight\":\"You focus well\",\"reasoning\":\"Data shows it\",\"category\":\"productivity\",\"confidence\":0.9}]}\n```\nDone.";
        let result = parse_llm_insights(content).expect("should parse markdown wrapped JSON");
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].headline, "Focus");
    }

    #[test]
    fn parse_llm_insights_returns_empty_for_invalid_json() {
        assert!(parse_llm_insights("not json").is_err());
        let empty = parse_llm_insights("").expect("empty should be empty");
        assert!(empty.is_empty());
    }

    #[test]
    fn parse_llm_insights_clamps_confidence() {
        let json = r#"{"insights":[{"headline":"Test","insight":"Test","reasoning":"R","category":"other","confidence":1.5}]}"#;
        let result = parse_llm_insights(json).expect("should parse and clamp");
        assert_eq!(result[0].confidence, 1.0);
    }
}
