//! Rotary (rx4) integration — wraps rx4's Agent as an AI engine for omi.
//!
//! Provides prompt/response, streaming, session persistence, memory extraction
//! via rx4's graph memory, insight generation, and skill creation via rx4's
//! skill engine.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use tauri::Emitter;
use thiserror::Error;

use crate::local_device_provider::LocalDeviceProvider;
use rx4::computer_use;
use rx4::graph_memory::{ConversationExtractor, ExtractionResult, GraphMemory};
use rx4::provider::OpenAIProvider;
use rx4::skill_engine::{SkillEngine, SkillOutcome};
use rx4::{
    register_builtin_tools, Agent, Event, Provider, Scope, Session as Rx4Session,
    ToolRegistry as Rx4ToolRegistry,
};

/// Errors returned by the rotary engine.
#[derive(Debug, Error)]
pub enum RotaryError {
    #[error("provider error: {0}")]
    Provider(String),
    #[error("agent error: {0}")]
    Agent(String),
    #[error("session error: {0}")]
    Session(String),
    #[error("config error: {0}")]
    Config(String),
}

/// The LLM backend that rx4 routes prompts through.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ProviderType {
    OpenAI,
    Anthropic,
    Local,
    #[default]
    Rotary,
    Device,
}

impl ProviderType {
    pub fn parse(s: &str) -> Option<Self> {
        match s.to_ascii_lowercase().as_str() {
            "openai" => Some(Self::OpenAI),
            "anthropic" => Some(Self::Anthropic),
            "local" | "ollama" => Some(Self::Local),
            "rotary" | "rx4" => Some(Self::Rotary),
            "device" | "ondevice" | "on-device" => Some(Self::Device),
            _ => None,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::OpenAI => "openai",
            Self::Anthropic => "anthropic",
            Self::Local => "local",
            Self::Rotary => "rotary",
            Self::Device => "device",
        }
    }
}

/// Lightweight description of a registered tool.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolInfo {
    pub name: String,
    pub description: String,
}

/// Configuration for the rotary engine.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RotaryConfig {
    pub api_key: Option<String>,
    pub model: String,
    pub scope: String,
    pub data_dir: PathBuf,
    pub enable_tools: bool,
    pub enable_memory: bool,
    pub enable_graph_memory: bool,
    pub provider_type: ProviderType,
    pub endpoint: Option<String>,
    pub computer_use: bool,
}

impl Default for RotaryConfig {
    fn default() -> Self {
        let home = std::env::var_os("HOME")
            .or_else(|| std::env::var_os("USERPROFILE"))
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        Self {
            api_key: None,
            model: "gpt-4o".to_string(),
            scope: "coding".to_string(),
            data_dir: home.join(".agents"),
            enable_tools: true,
            enable_memory: true,
            enable_graph_memory: false,
            provider_type: ProviderType::Rotary,
            endpoint: None,
            computer_use: false,
        }
    }
}

/// Wraps rx4's [`Agent`] for use inside omi.
pub struct RotaryEngine {
    agent: Agent,
    session: Rx4Session,
    config: RotaryConfig,
}

impl RotaryEngine {
    pub fn new(api_key: Option<String>, model: Option<String>) -> Result<Self, RotaryError> {
        let mut config = RotaryConfig::default();
        if let Some(key) = api_key {
            config.api_key = Some(key);
        }
        if let Some(model) = model {
            config.model = model;
        }
        Self::with_config(config)
    }

    pub fn with_config(config: RotaryConfig) -> Result<Self, RotaryError> {
        std::fs::create_dir_all(&config.data_dir)
            .map_err(|e| RotaryError::Config(format!("data_dir create: {e}")))?;

        let mut agent = Agent::new();
        agent.set_model(&config.model);

        let scope = if config.computer_use {
            Scope::ComputerUse
        } else {
            Scope::parse_scope(&config.scope).unwrap_or(Scope::Coding)
        };
        agent.set_scope(scope);

        if config.enable_tools {
            let mut tools = Rx4ToolRegistry::new();
            register_builtin_tools(&mut tools);
            if config.computer_use {
                computer_use::register_tools(&mut tools);
            }
            agent.set_tools(tools);
        }

        if let Some(key) = &config.api_key {
            let provider: Arc<dyn Provider> = match config.provider_type {
                ProviderType::OpenAI => {
                    if let Some(ep) = &config.endpoint {
                        Arc::new(OpenAIProvider::with_base_url(ep, key, "openai", "OpenAI"))
                    } else {
                        Arc::new(OpenAIProvider::new(key))
                    }
                }
                ProviderType::Anthropic => Arc::new(OpenAIProvider::anthropic(key)),
                ProviderType::Local => Arc::new(OpenAIProvider::ollama()),
                ProviderType::Device => Arc::new(LocalDeviceProvider),
                ProviderType::Rotary => {
                    if key.is_empty() {
                        Arc::new(OpenAIProvider::ollama())
                    } else if let Some(ep) = &config.endpoint {
                        Arc::new(OpenAIProvider::with_base_url(
                            ep,
                            key,
                            "openai",
                            "OpenAI-compatible",
                        ))
                    } else {
                        Arc::new(OpenAIProvider::new(key))
                    }
                }
            };
            agent.set_provider(provider);
        }

        agent.load_project_context();

        // Workspace sandbox + optional OS seatbelt/bwrap for bash.
        let workspace = agent.workspace_root.clone();
        agent.set_sandbox(Arc::new(rx4::SandboxManager::new(
            rx4::SandboxProfile::Workspace,
            workspace,
        )));
        let _ = agent.enable_os_sandbox();
        agent.set_policy(rx4::Policy::workspace_write());

        // Skills from data_dir/skills when present (registry + post-prompt review).
        let mut skill_engine = SkillEngine::new(config.data_dir.join("skills"));
        if skill_engine.load().is_ok() {
            let mut reg = rx4::SkillRegistry::new();
            for skill in skill_engine.list() {
                reg.register(skill.clone());
            }
            agent.set_skill_registry(reg);
            agent.set_skill_engine(skill_engine);
        }

        if config.enable_graph_memory {
            agent.set_graph_memory(GraphMemory::new());
            agent.enable_auto_dream(true);
        }

        let session = Rx4Session::new("omi-rotary", "omi rotary session");

        Ok(Self {
            agent,
            session,
            config,
        })
    }

    pub async fn prompt(&mut self, text: &str) -> Result<String, RotaryError> {
        self.agent
            .prompt(text)
            .await
            .map_err(|e| RotaryError::Agent(e.to_string()))?;
        let messages = self.agent.messages.read();
        let last = messages
            .iter()
            .rev()
            .find(|m| m.role == rx4::provider::Role::Assistant)
            .map(|m| m.content.clone())
            .unwrap_or_default();
        Ok(last)
    }

    pub async fn prompt_stream(
        &mut self,
        text: &str,
        app: &tauri::AppHandle,
        thread_id: &str,
    ) -> Result<String, RotaryError> {
        let app = app.clone();
        let thread_id = thread_id.to_string();
        self.agent.subscribe(move |event: &Event| match event {
            Event::MessageDelta { delta } => {
                let payload = serde_json::json!({ "thread_id": &thread_id, "delta": delta });
                let _ = app.emit("chat-stream", payload);
            }
            Event::ToolCall(call) => {
                let payload = serde_json::json!({
                    "thread_id": &thread_id,
                    "tool_call": { "id": &call.id, "name": &call.name, "arguments": &call.arguments }
                });
                let _ = app.emit("chat-stream", payload);
            }
            _ => {}
        });

        self.agent
            .prompt(text)
            .await
            .map_err(|e| RotaryError::Agent(e.to_string()))?;

        let messages = self.agent.messages.read();
        let full: String = messages
            .iter()
            .filter(|m| m.role == rx4::provider::Role::Assistant)
            .map(|m| m.content.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        Ok(full)
    }

    pub fn set_model(&mut self, model: &str) -> Result<(), RotaryError> {
        self.agent.set_model(model);
        self.config.model = model.to_string();
        Ok(())
    }

    pub fn set_scope(&mut self, scope: &str) -> Result<(), RotaryError> {
        let parsed = Scope::parse_scope(scope)
            .ok_or_else(|| RotaryError::Config(format!("unknown scope: {scope}")))?;
        self.agent.set_scope(parsed);
        self.config.scope = scope.to_string();
        Ok(())
    }

    pub fn tools(&self) -> Vec<ToolInfo> {
        self.agent
            .tools
            .definitions()
            .into_iter()
            .filter_map(|v| {
                let name = v.get("name").and_then(|n| n.as_str())?.to_string();
                let description = v
                    .get("description")
                    .and_then(|d| d.as_str())
                    .unwrap_or("")
                    .to_string();
                Some(ToolInfo { name, description })
            })
            .collect()
    }

    pub fn compact(&mut self) -> Result<(), RotaryError> {
        self.agent.compact("manual compact");
        Ok(())
    }

    pub fn session(&self) -> &Rx4Session {
        &self.session
    }

    pub fn save_session(&self, path: &Path) -> Result<(), RotaryError> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| RotaryError::Session(format!("mkdir: {e}")))?;
        }
        self.session
            .save_jsonl(path.parent().unwrap_or(Path::new(".")))
            .map_err(|e| RotaryError::Session(e.to_string()))?;
        Ok(())
    }

    pub fn load_session(&mut self, path: &Path) -> Result<(), RotaryError> {
        let loaded =
            Rx4Session::load_jsonl(path).map_err(|e| RotaryError::Session(e.to_string()))?;
        self.session = loaded;
        Ok(())
    }

    pub fn config(&self) -> &RotaryConfig {
        &self.config
    }
}

/// Context passed to the assistant for a single message.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AssistantContext {
    pub memories: Vec<String>,
    pub recent_conversations: Vec<String>,
    pub user_preferences: Vec<String>,
    pub workspace_files: Vec<String>,
}

/// A memory entity extracted from conversation by rx4's graph memory.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemoryExtraction {
    pub entity: String,
    pub entity_type: String,
    pub relationships: Vec<(String, String)>,
}

/// An insight generated by rx4.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InsightGen {
    pub headline: String,
    pub reasoning: String,
    pub category: String,
    pub confidence: f64,
}

/// A skill suggestion extracted from conversation by rx4's skill engine.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkillSuggestion {
    pub name: String,
    pub description: String,
    pub trigger_patterns: Vec<String>,
    pub instructions: String,
}

/// Integrates rx4 with omi's assistant system.
pub struct RotaryAssistant {
    engine: RotaryEngine,
    graph_memory: Option<GraphMemory>,
    skill_engine: SkillEngine,
}

impl RotaryAssistant {
    pub fn new(config: RotaryConfig) -> Result<Self, RotaryError> {
        let enable_graph = config.enable_graph_memory;
        let engine = RotaryEngine::with_config(config)?;
        let graph_memory = if enable_graph {
            Some(GraphMemory::new())
        } else {
            None
        };
        let skills_dir = engine.config().data_dir.join("skills");
        let skill_engine = SkillEngine::new(skills_dir);
        Ok(Self {
            engine,
            graph_memory,
            skill_engine,
        })
    }

    pub async fn process_message(&mut self, message: &str) -> Result<String, RotaryError> {
        self.engine.prompt(message).await
    }

    pub async fn process_message_with_context(
        &mut self,
        message: &str,
        context: &AssistantContext,
    ) -> Result<String, RotaryError> {
        let mut prompt = String::new();
        if !context.memories.is_empty() {
            prompt.push_str("Relevant memories:\n");
            for m in &context.memories {
                prompt.push_str(&format!("- {m}\n"));
            }
            prompt.push('\n');
        }
        if !context.recent_conversations.is_empty() {
            prompt.push_str("Recent conversations:\n");
            for c in &context.recent_conversations {
                prompt.push_str(&format!("- {c}\n"));
            }
            prompt.push('\n');
        }
        if !context.user_preferences.is_empty() {
            prompt.push_str("User preferences:\n");
            for p in &context.user_preferences {
                prompt.push_str(&format!("- {p}\n"));
            }
            prompt.push('\n');
        }
        if !context.workspace_files.is_empty() {
            prompt.push_str("Workspace files:\n");
            for f in &context.workspace_files {
                prompt.push_str(&format!("- {f}\n"));
            }
            prompt.push('\n');
        }
        prompt.push_str("User message:\n");
        prompt.push_str(message);
        self.engine.prompt(&prompt).await
    }

    pub fn extract_memories(
        &mut self,
        conversation: &[String],
    ) -> Result<Vec<MemoryExtraction>, RotaryError> {
        let graph = self
            .graph_memory
            .as_mut()
            .ok_or_else(|| RotaryError::Config("graph memory not enabled".into()))?;
        let turns: Vec<rx4::graph_memory::ConversationTurn> = conversation
            .iter()
            .map(|line| rx4::graph_memory::ConversationTurn {
                role: "user".to_string(),
                content: line.clone(),
            })
            .collect();
        let extractor = ConversationExtractor::new();
        let result: ExtractionResult = extractor.extract(&turns);
        for node in &result.nodes {
            graph.add_node(node.clone());
        }
        for edge in &result.edges {
            let _ = graph.add_edge(edge.clone());
        }
        let extractions = result
            .nodes
            .into_iter()
            .map(|node| {
                let relationships: Vec<(String, String)> = result
                    .edges
                    .iter()
                    .filter(|e| e.source == node.id || e.target == node.id)
                    .map(|e| {
                        let target = if e.source == node.id {
                            e.target.clone()
                        } else {
                            e.source.clone()
                        };
                        (target, format!("{:?}", e.relation))
                    })
                    .collect();
                MemoryExtraction {
                    entity: node.label.clone(),
                    entity_type: format!("{:?}", node.node_type),
                    relationships,
                }
            })
            .collect();
        Ok(extractions)
    }

    pub async fn generate_insights(
        &mut self,
        memory_context: &str,
    ) -> Result<Vec<InsightGen>, RotaryError> {
        let prompt = format!(
            "Analyze the following memory context and generate insights. \
             Return ONLY valid JSON: {{\"insights\":[{{\"headline\":\"...\",\"reasoning\":\"...\",\
             \"category\":\"productivity|health|communication|learning|other\",\"confidence\":0.0-1.0}}]}}\n\n\
             Memory context:\n{memory_context}"
        );
        let response = self.engine.prompt(&prompt).await?;
        Ok(parse_insights(&response))
    }

    pub fn create_skill(
        &mut self,
        conversation: &[String],
    ) -> Result<Option<SkillSuggestion>, RotaryError> {
        if conversation.is_empty() {
            return Ok(None);
        }
        let turns: Vec<rx4::skill_engine::ConversationTurn> = conversation
            .iter()
            .map(|line| rx4::skill_engine::ConversationTurn {
                role: "user".to_string(),
                content: line.clone(),
                tool_calls: Vec::new(),
            })
            .collect();
        let skill = self
            .skill_engine
            .create_from_conversation(&turns, SkillOutcome::Success)
            .map_err(|e| RotaryError::Agent(e.to_string()))?;
        Ok(Some(SkillSuggestion {
            name: skill.name,
            description: skill.description,
            trigger_patterns: skill.trigger_patterns,
            instructions: skill.instructions,
        }))
    }

    pub fn engine(&self) -> &RotaryEngine {
        &self.engine
    }

    pub fn engine_mut(&mut self) -> &mut RotaryEngine {
        &mut self.engine
    }
}

fn parse_insights(content: &str) -> Vec<InsightGen> {
    let trimmed = content.trim();
    let candidates: Vec<&str> = vec![trimmed];
    for candidate in candidates {
        if let Ok(parsed) = serde_json::from_str::<serde_json::Value>(candidate) {
            if let Some(insights) = parsed.get("insights").and_then(|v| v.as_array()) {
                return insights
                    .iter()
                    .filter_map(|i| {
                        Some(InsightGen {
                            headline: i.get("headline")?.as_str()?.to_string(),
                            reasoning: i.get("reasoning")?.as_str()?.to_string(),
                            category: i
                                .get("category")
                                .and_then(|c| c.as_str())
                                .unwrap_or("other")
                                .to_string(),
                            confidence: i
                                .get("confidence")
                                .and_then(|c| c.as_f64())
                                .unwrap_or(0.5)
                                .clamp(0.0, 1.0),
                        })
                    })
                    .collect();
            }
        }
    }
    if let Some(start) = trimmed.find('{') {
        if let Some(end) = trimmed.rfind('}') {
            if end > start {
                let inner = &trimmed[start..=end];
                if let Ok(parsed) = serde_json::from_str::<serde_json::Value>(inner) {
                    if let Some(insights) = parsed.get("insights").and_then(|v| v.as_array()) {
                        return insights
                            .iter()
                            .filter_map(|i| {
                                Some(InsightGen {
                                    headline: i.get("headline")?.as_str()?.to_string(),
                                    reasoning: i.get("reasoning")?.as_str()?.to_string(),
                                    category: i
                                        .get("category")
                                        .and_then(|c| c.as_str())
                                        .unwrap_or("other")
                                        .to_string(),
                                    confidence: i
                                        .get("confidence")
                                        .and_then(|c| c.as_f64())
                                        .unwrap_or(0.5)
                                        .clamp(0.0, 1.0),
                                })
                            })
                            .collect();
                    }
                }
            }
        }
    }
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn provider_type_parses_known_strings() {
        assert_eq!(ProviderType::parse("openai"), Some(ProviderType::OpenAI));
        assert_eq!(
            ProviderType::parse("anthropic"),
            Some(ProviderType::Anthropic)
        );
        assert_eq!(ProviderType::parse("ollama"), Some(ProviderType::Local));
        assert_eq!(ProviderType::parse("rx4"), Some(ProviderType::Rotary));
        assert_eq!(ProviderType::parse("device"), Some(ProviderType::Device));
        assert!(ProviderType::parse("unknown").is_none());
    }

    #[test]
    fn rotary_config_defaults_to_rotary_provider() {
        let config = RotaryConfig::default();
        assert_eq!(config.provider_type, ProviderType::Rotary);
        assert_eq!(config.scope, "coding");
        assert!(config.enable_tools);
    }

    #[test]
    fn parse_insights_handles_valid_json() {
        let json = r#"{"insights":[{"headline":"Test","reasoning":"Because","category":"productivity","confidence":0.8}]}"#;
        let result = parse_insights(json);
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].headline, "Test");
        assert!((result[0].confidence - 0.8).abs() < f64::EPSILON);
    }

    #[test]
    fn parse_insights_handles_markdown_wrapped_json() {
        let content = "Here:\n```json\n{\"insights\":[{\"headline\":\"Focus\",\"reasoning\":\"Data\",\"category\":\"productivity\",\"confidence\":0.9}]}\n```\nDone.";
        let result = parse_insights(content);
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].headline, "Focus");
    }

    #[test]
    fn parse_insights_returns_empty_for_invalid_json() {
        assert!(parse_insights("not json").is_empty());
        assert!(parse_insights("").is_empty());
    }

    #[test]
    fn parse_insights_clamps_confidence() {
        let json = r#"{"insights":[{"headline":"T","reasoning":"R","category":"other","confidence":1.5}]}"#;
        let result = parse_insights(json);
        assert_eq!(result[0].confidence, 1.0);
    }
}
