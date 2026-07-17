//! LangGraph ReAct agent adapter.
//!
//! Provides a client that POSTs chat requests to a LangGraph-compatible agent
//! service and streams SSE responses. This is the next-gen agent backend; a
//! Python LangGraph service can be connected at the configured endpoint.

use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use std::time::Duration;
use tauri::Emitter;

fn find_text_delta(value: &serde_json::Value) -> Option<String> {
    match value {
        serde_json::Value::Object(map) => {
            for key in ["content", "delta", "text"] {
                if let Some(serde_json::Value::String(s)) = map.get(key) {
                    return Some(s.clone());
                }
            }
            for v in map.values() {
                if let Some(s) = find_text_delta(v) {
                    return Some(s);
                }
            }
            None
        }
        serde_json::Value::Array(arr) => {
            for v in arr {
                if let Some(s) = find_text_delta(v) {
                    return Some(s);
                }
            }
            None
        }
        _ => None,
    }
}

fn extract_sse_delta(data: &str) -> String {
    let trimmed = data.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("[DONE]") {
        return String::new();
    }
    if trimmed.starts_with('{') || trimmed.starts_with('[') {
        if let Ok(value) = serde_json::from_str::<serde_json::Value>(trimmed) {
            return find_text_delta(&value).unwrap_or_default();
        }
        if trimmed.starts_with('[') {
            return String::new();
        }
    }
    trimmed.to_string()
}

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
            .map(str::to_owned)
            .or_else(|| {
                crate::keychain::get(crate::TAURI_PROVIDER_SERVICE, "langgraph")
                    .ok()
                    .flatten()
            });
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
    thread_id: &str,
    app: tauri::AppHandle,
) -> Result<String, String> {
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
    let mut buffer = String::new();
    let mut content = String::new();
    while let Some(chunk) = stream.next().await {
        let bytes = chunk.map_err(|error| format!("LangGraph stream error: {error}"))?;
        buffer.push_str(&String::from_utf8_lossy(&bytes));
        buffer = buffer.replace("\r\n", "\n");
        while let Some(pos) = buffer.find("\n\n") {
            let event = buffer[..pos].to_string();
            buffer = buffer[pos + 2..].to_string();
            for line in event.lines() {
                if let Some(rest) = line.trim_start().strip_prefix("data: ") {
                    let delta = extract_sse_delta(rest);
                    if !delta.is_empty() {
                        content.push_str(&delta);
                        let _ = app.emit(
                            "chat-stream",
                            serde_json::json!({
                                "thread_id": thread_id,
                                "content": content.clone(),
                                "done": false,
                                "interrupted": false,
                            }),
                        );
                    }
                }
            }
        }
    }
    if !buffer.trim().is_empty() {
        for line in buffer.lines() {
            if let Some(rest) = line.trim_start().strip_prefix("data: ") {
                let delta = extract_sse_delta(rest);
                if !delta.is_empty() {
                    content.push_str(&delta);
                    let _ = app.emit(
                        "chat-stream",
                        serde_json::json!({
                            "thread_id": thread_id,
                            "content": content.clone(),
                            "done": false,
                            "interrupted": false,
                        }),
                    );
                }
            }
        }
    }
    let _ = app.emit(
        "chat-stream",
        serde_json::json!({
            "thread_id": thread_id,
            "content": content.clone(),
            "done": true,
            "interrupted": false,
        }),
    );
    Ok(content)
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

    #[test]
    fn extracts_plain_text_sse_delta() {
        assert_eq!(extract_sse_delta("hello"), "hello");
        assert_eq!(extract_sse_delta(" world "), "world");
    }

    #[test]
    fn extracts_nested_json_content_delta() {
        let json = r#"{"event":"on_chat_model_stream","data":{"chunk":{"content":"Hello"}}}"#;
        assert_eq!(extract_sse_delta(json), "Hello");
    }

    #[test]
    fn ignores_done_terminators_and_empty_data() {
        assert_eq!(extract_sse_delta("[DONE]"), "");
        assert_eq!(extract_sse_delta(""), "");
        assert_eq!(extract_sse_delta("  "), "");
    }
}
