//! On-device LLM provider for the rotary (rx4) agent loop.
//!
//! Wraps `local_inference` (Apple Foundation Models, Windows Phi Silica,
//! Android Gemini Nano) so the rx4 `Agent` can use it as a `Provider`.
//! This is intentionally simple: the device runtimes expose a single-shot
//! prompt API, so streaming is emulated as one delta plus `Done`.

use async_trait::async_trait;
use futures_util::stream;
use rx4::provider::{Message, Provider, ProviderError, Role, StreamEvent, StreamResult};

/// Provider that routes prompts through the platform's on-device model API.
pub struct LocalDeviceProvider;

impl LocalDeviceProvider {
    /// Format a message list and optional system instruction into a single
    /// prompt string the on-device runtime can consume.
    fn build_prompt(messages: &[Message], system: Option<&str>) -> String {
        let mut parts = Vec::new();
        if let Some(sys) = system {
            if !sys.is_empty() {
                parts.push(format!("System: {sys}"));
            }
        }
        for message in messages {
            let label = match message.role {
                Role::System => "System",
                Role::User => "User",
                Role::Assistant => "Assistant",
                Role::Tool => "Tool",
            };
            if let Some(id) = &message.tool_call_id {
                parts.push(format!("{label} ({id}): {}", message.content));
            } else {
                parts.push(format!("{label}: {}", message.content));
            }
        }
        parts.join("\n\n")
    }
}

#[async_trait]
impl Provider for LocalDeviceProvider {
    fn id(&self) -> &str {
        "device"
    }

    fn name(&self) -> &str {
        "On-device"
    }

    async fn stream(
        &self,
        messages: &[Message],
        system: &Option<String>,
        _model: &str,
        _tools: &[serde_json::Value],
        _reasoning_effort: Option<&str>,
    ) -> Result<StreamResult, ProviderError> {
        if !crate::local_inference::is_available() {
            return Err(ProviderError::Api(
                "On-device inference is not available on this platform".into(),
            ));
        }

        let prompt = Self::build_prompt(messages, system.as_deref());
        let response = crate::local_inference::respond(&prompt)
            .await
            .map_err(ProviderError::Api)?;

        let events: Vec<Result<StreamEvent, ProviderError>> =
            vec![Ok(StreamEvent::Delta(response)), Ok(StreamEvent::Done)];
        Ok(Box::new(stream::iter(events)))
    }
}
