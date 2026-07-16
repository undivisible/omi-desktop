//! LangGraph ReAct agent adapter.
//!
//! Provides a client that POSTs chat requests to a LangGraph-compatible agent
//! service and streams SSE responses. This is the next-gen agent backend; a
//! Python LangGraph service can be connected at the configured endpoint.

use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use std::time::Duration;
use tauri::Emitter;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LangGraphMessage {
    pub role: String,
    pub content: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LangGraphRequest {
    pub messages: Vec<LangGraphMessage>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub thread_id: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub tools: Vec<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LangGraphConfig {
    pub endpoint: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub api_key: Option<String>,
}

impl Default for LangGraphConfig {
    fn default() -> Self {
        Self {
            endpoint: "http://localhost:8000".to_string(),
            api_key: None,
        }
    }
}

impl LangGraphConfig {
    pub fn from_settings(settings: &serde_json::Value) -> Self {
        let endpoint = settings
            .pointer("/langgraph/endpoint")
            .and_then(|v| v.as_str())
            .unwrap_or("http://localhost:8000");
        let api_key = settings
            .pointer("/langgraph/apiKey")
            .and_then(|v| v.as_str())
            .map(str::to_owned);
        Self {
            endpoint: endpoint.to_string(),
            api_key,
        }
    }
}

/// Stream a LangGraph chat request and emit `chat-stream` deltas.
pub async fn stream_chat(
    config: &LangGraphConfig,
    request: &LangGraphRequest,
    app: tauri::AppHandle,
) -> Result<(), String> {
    let client = reqwest::Client::new();
    let mut builder = client
        .post(format!("{}/stream", config.endpoint.trim_end_matches('/')))
        .json(request)
        .timeout(Duration::from_secs(120));
    if let Some(key) = &config.api_key {
        builder = builder.header("Authorization", format!("Bearer {key}"));
    }
    let response = builder
        .send()
        .await
        .map_err(|error| format!("LangGraph request failed: {error}"))?;
    if !response.status().is_success() {
        let status = response.status();
        let body = response.text().await.unwrap_or_default();
        return Err(format!("LangGraph error ({status}): {body}"));
    }

    let mut stream = response.bytes_stream();
    while let Some(chunk) = stream.next().await {
        let bytes = chunk.map_err(|error| format!("LangGraph stream error: {error}"))?;
        for line in String::from_utf8_lossy(&bytes).lines() {
            let trimmed = line.trim();
            if let Some(data) = trimmed.strip_prefix("data: ") {
                let _ = app.emit("chat-stream", serde_json::json!({ "delta": data }));
            } else if !trimmed.is_empty() && !trimmed.starts_with(':') {
                let _ = app.emit("chat-stream", serde_json::json!({ "delta": trimmed }));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_endpoint_points_to_localhost() {
        let config = LangGraphConfig::default();
        assert_eq!(config.endpoint, "http://localhost:8000");
        assert!(config.api_key.is_none());
    }

    #[test]
    fn from_settings_reads_endpoint_and_key() {
        let settings = serde_json::json!({
            "langgraph": {
                "endpoint": "http://127.0.0.1:9000",
                "apiKey": "secret"
            }
        });
        let config = LangGraphConfig::from_settings(&settings);
        assert_eq!(config.endpoint, "http://127.0.0.1:9000");
        assert_eq!(config.api_key, Some("secret".to_string()));
    }
}
