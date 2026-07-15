use rs_ai_core::{AiStream, Message, Prompt};
use serde::{Deserialize, Serialize};

#[derive(Default)]
pub struct SseDecoder {
    buffer: Vec<u8>,
    complete: bool,
}

impl SseDecoder {
    pub fn push(&mut self, bytes: &[u8]) -> Result<Vec<String>, String> {
        self.buffer.extend_from_slice(bytes);
        let mut events = Vec::new();

        while let Some(end) = event_end(&self.buffer) {
            let event = self.buffer.drain(..end).collect::<Vec<_>>();
            let event = std::str::from_utf8(&event).map_err(|error| error.to_string())?;
            let data = event
                .lines()
                .filter_map(|line| line.strip_prefix("data:"))
                .map(str::trim_start)
                .collect::<Vec<_>>()
                .join("\n");
            if data.is_empty() {
                continue;
            }
            if data == "[DONE]" {
                self.complete = true;
                continue;
            }
            events.push(data);
        }

        Ok(events)
    }

    pub fn is_complete(&self) -> bool {
        self.complete
    }
}

fn event_end(buffer: &[u8]) -> Option<usize> {
    buffer
        .windows(4)
        .position(|window| window == b"\r\n\r\n")
        .map(|index| index + 4)
        .or_else(|| {
            buffer
                .windows(2)
                .position(|window| window == b"\n\n")
                .map(|index| index + 2)
        })
}

pub fn stream_delta(data: &str) -> Option<String> {
    serde_json::from_str::<serde_json::Value>(data)
        .ok()
        .and_then(|value| {
            value["choices"][0]["delta"]["content"]
                .as_str()
                .map(str::to_owned)
                .or_else(|| gemini_content(&value))
        })
}

pub fn xai_responses_body(messages: &[ChatMsg], model: &str, stream: bool) -> serde_json::Value {
    let instructions = messages
        .iter()
        .filter(|message| message.role == "system" || message.role == "developer")
        .map(|message| message.text.as_str())
        .collect::<Vec<_>>()
        .join("\n\n");
    let input = messages
        .iter()
        .filter(|message| message.role != "system" && message.role != "developer")
        .map(|message| {
            serde_json::json!({
                "role": message.role,
                "content": [{ "type": "input_text", "text": message.text }],
            })
        })
        .collect::<Vec<_>>();
    let mut body = serde_json::json!({
        "model": model,
        "input": input,
        "stream": stream,
    });
    if !instructions.is_empty() {
        body["instructions"] = serde_json::Value::String(instructions);
    }
    body
}

pub fn xai_responses_content(value: &serde_json::Value) -> Option<String> {
    value["output_text"]
        .as_str()
        .map(str::to_owned)
        .or_else(|| {
            let content = value["output"]
                .as_array()?
                .iter()
                .flat_map(|output| output["content"].as_array().into_iter().flatten())
                .filter_map(|part| part["text"].as_str())
                .collect::<String>();
            (!content.is_empty()).then_some(content)
        })
}

pub fn xai_responses_delta(data: &str) -> Option<String> {
    serde_json::from_str::<serde_json::Value>(data)
        .ok()
        .and_then(|value| {
            (value["type"].as_str() == Some("response.output_text.delta"))
                .then(|| value["delta"].as_str().map(str::to_owned))
                .flatten()
        })
}

pub fn xai_oauth_url(endpoint: &str, model: &str) -> String {
    if xai_cli_proxy_model(model) {
        "https://cli-chat-proxy.grok.com/v1/responses".to_string()
    } else {
        format!("{endpoint}/responses")
    }
}

pub fn xai_oauth_headers(model: &str, session_id: &str) -> Vec<(&'static str, String)> {
    if !xai_cli_proxy_model(model) {
        return Vec::new();
    }
    vec![
        ("x-grok-client-identifier", "pi-xai-oauth".to_string()),
        ("x-grok-client-version", "0.2.16".to_string()),
        ("x-xai-token-auth", "xai-grok-cli".to_string()),
        ("x-grok-model-override", normalized_xai_model(model)),
        ("x-grok-conv-id", session_id.to_string()),
    ]
}

fn xai_cli_proxy_model(model: &str) -> bool {
    matches!(
        normalized_xai_model(model).as_str(),
        "grok-build" | "grok-composer-2.5-fast"
    )
}

fn normalized_xai_model(model: &str) -> String {
    model.rsplit('/').next().unwrap_or_default().to_lowercase()
}

pub fn is_gemini_endpoint(endpoint: Option<&str>) -> bool {
    endpoint.is_some_and(|value| value.contains("generativelanguage.googleapis.com"))
}

pub fn gemini_url(endpoint: &str, model: &str, stream: bool) -> String {
    let method = if stream {
        "streamGenerateContent?alt=sse"
    } else {
        "generateContent"
    };
    format!(
        "{}/models/{}:{method}",
        endpoint.trim_end_matches('/'),
        model.trim_start_matches("models/")
    )
}

pub fn gemini_body(messages: &[ChatMsg]) -> serde_json::Value {
    let system = messages
        .iter()
        .filter(|message| message.role == "system")
        .map(|message| message.text.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    let contents = messages
        .iter()
        .filter(|message| message.role != "system")
        .map(|message| {
            serde_json::json!({
                "role": if message.role == "assistant" { "model" } else { "user" },
                "parts": [{ "text": message.text }],
            })
        })
        .collect::<Vec<_>>();
    let mut body = serde_json::json!({
        "contents": contents,
        "generationConfig": { "maxOutputTokens": 4096 },
    });
    if !system.is_empty() {
        body["systemInstruction"] = serde_json::json!({ "parts": [{ "text": system }] });
    }
    body
}

pub fn gemini_content(value: &serde_json::Value) -> Option<String> {
    let content = value["candidates"][0]["content"]["parts"]
        .as_array()?
        .iter()
        .filter_map(|part| part["text"].as_str())
        .collect::<String>();
    (!content.is_empty()).then_some(content)
}

#[cfg(test)]
mod tests {
    use super::{
        gemini_body, gemini_url, rs_ai_prompt, stream_delta, xai_oauth_headers, xai_oauth_url,
        xai_responses_body, xai_responses_content, xai_responses_delta, ChatMsg, SseDecoder,
    };
    use rs_ai_core::Prompt;

    #[test]
    fn decoder_keeps_an_event_split_across_chunks() {
        let mut decoder = SseDecoder::default();
        assert!(decoder
            .push(b"data: {\"choices\":[{\"delta\":{\"content\":\"")
            .unwrap()
            .is_empty());
        let events = decoder.push("hi\"}}]}\n\n".as_bytes()).unwrap();
        assert_eq!(events, [r#"{"choices":[{"delta":{"content":"hi"}}]}"#]);
    }

    #[test]
    fn decoder_preserves_utf8_split_across_chunks() {
        let mut decoder = SseDecoder::default();
        let payload = "data: {\"choices\":[{\"delta\":{\"content\":\"caf\u{e9}\"}}]}\n\n";
        let split = payload.find('\u{e9}').unwrap() + 1;
        assert!(decoder
            .push(&payload.as_bytes()[..split])
            .unwrap()
            .is_empty());
        let events = decoder.push(&payload.as_bytes()[split..]).unwrap();
        assert_eq!(stream_delta(&events[0]).as_deref(), Some("café"));
    }

    #[test]
    fn decoder_marks_done_only_after_the_complete_event() {
        let mut decoder = SseDecoder::default();
        decoder.push(b"data: [DONE]").unwrap();
        assert!(!decoder.is_complete());
        decoder.push(b"\n\n").unwrap();
        assert!(decoder.is_complete());
    }

    #[test]
    fn reads_gemini_stream_content() {
        assert_eq!(
            stream_delta(r#"{"candidates":[{"content":{"parts":[{"text":"hi"},{"text":"!"}]}}]}"#)
                .as_deref(),
            Some("hi!")
        );
    }

    #[test]
    fn builds_gemini_requests_with_system_instruction() {
        let messages = vec![
            ChatMsg {
                role: "system".into(),
                text: "Be brief".into(),
            },
            ChatMsg {
                role: "user".into(),
                text: "Hello".into(),
            },
            ChatMsg {
                role: "assistant".into(),
                text: "Hi".into(),
            },
        ];
        let body = gemini_body(&messages);
        assert_eq!(body["systemInstruction"]["parts"][0]["text"], "Be brief");
        assert_eq!(body["contents"][1]["role"], "model");
        assert_eq!(gemini_url("https://generativelanguage.googleapis.com/v1beta", "models/gemini-2.0-flash", true), "https://generativelanguage.googleapis.com/v1beta/models/gemini-2.0-flash:streamGenerateContent?alt=sse");
    }

    #[test]
    fn builds_and_reads_xai_responses_requests() {
        let messages = vec![
            ChatMsg {
                role: "system".into(),
                text: "Be brief".into(),
            },
            ChatMsg {
                role: "user".into(),
                text: "Hello".into(),
            },
        ];
        let body = xai_responses_body(&messages, "grok-4.5", true);
        assert_eq!(body["instructions"], "Be brief");
        assert_eq!(body["input"][0]["content"][0]["type"], "input_text");
        assert_eq!(
            xai_responses_content(&serde_json::json!({ "output_text": "hi" })).as_deref(),
            Some("hi")
        );
        assert_eq!(
            xai_oauth_url("https://api.x.ai/v1", "grok-build"),
            "https://cli-chat-proxy.grok.com/v1/responses"
        );
        assert_eq!(
            xai_oauth_headers("grok-build", "session")[3],
            ("x-grok-model-override", "grok-build".to_string())
        );
        assert_eq!(
            xai_responses_delta(r#"{"type":"response.output_text.delta","delta":"hi"}"#).as_deref(),
            Some("hi")
        );
    }

    #[test]
    fn preserves_chat_roles_in_rs_ai_prompts() {
        let prompt = rs_ai_prompt(&[
            ChatMsg {
                role: "developer".into(),
                text: "Use the user's context".into(),
            },
            ChatMsg {
                role: "assistant".into(),
                text: "I can help".into(),
            },
            ChatMsg {
                role: "user".into(),
                text: "Plan my day".into(),
            },
        ]);
        let Prompt::Messages(messages) = prompt else {
            panic!("expected structured messages");
        };
        assert_eq!(messages[0].role, rs_ai_core::Role::System);
        assert_eq!(messages[1].role, rs_ai_core::Role::Assistant);
        assert_eq!(messages[2].role, rs_ai_core::Role::User);
        assert!(matches!(
            messages[2].content.as_slice(),
            [rs_ai_core::ContentPart::Text { text }] if text == "Plan my day"
        ));
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatRequest {
    pub messages: Vec<ChatMsg>,
    pub model: String,
    pub api_key: String,
    pub endpoint: Option<String>,
    pub xai_oauth: bool,
    pub xai_session: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMsg {
    pub role: String,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatResponse {
    pub content: String,
    pub model: String,
    pub usage: Option<Usage>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Usage {
    pub prompt_tokens: u32,
    pub completion_tokens: u32,
}

fn rs_ai_prompt(messages: &[ChatMsg]) -> Prompt {
    Prompt::Messages(
        messages
            .iter()
            .map(|message| match message.role.as_str() {
                "system" | "developer" => Message::system(&message.text),
                "assistant" => Message::assistant(&message.text),
                _ => Message::user(&message.text),
            })
            .collect(),
    )
}

async fn rs_ai_completion(req: &ChatRequest) -> Result<String, String> {
    let prompt = rs_ai_prompt(&req.messages);
    let endpoint = req.endpoint.as_deref();
    let result = if is_gemini_endpoint(endpoint) {
        rs_ai::gemini()
            .api_key(&req.api_key)
            .model(&req.model)
            .generate_prompt(prompt)
            .await
    } else if endpoint.is_some_and(|url| url.contains("anthropic")) {
        rs_ai::claude()
            .api_key(&req.api_key)
            .model(&req.model)
            .generate_prompt(prompt)
            .await
    } else if endpoint.is_some_and(|url| url.contains("api.x.ai")) {
        rs_ai::xai()
            .api_key(&req.api_key)
            .model(&req.model)
            .generate_prompt(prompt)
            .await
    } else if endpoint.is_none() || endpoint == Some("https://api.openai.com/v1") {
        rs_ai::chatgpt()
            .api_key(&req.api_key)
            .model(&req.model)
            .generate_prompt(prompt)
            .await
    } else {
        rs_ai::compatible(endpoint.unwrap_or_default())
            .api_key(&req.api_key)
            .model(&req.model)
            .generate_prompt(prompt)
            .await
    };
    result.map_err(|error| error.to_string())
}

pub async fn chat_completion_stream(req: &ChatRequest) -> Result<AiStream, String> {
    let prompt = rs_ai_prompt(&req.messages);
    let endpoint = req.endpoint.as_deref();
    let result = if is_gemini_endpoint(endpoint) {
        rs_ai::gemini()
            .api_key(&req.api_key)
            .model(&req.model)
            .stream_prompt(prompt)
            .await
    } else if endpoint.is_some_and(|url| url.contains("anthropic")) {
        rs_ai::claude()
            .api_key(&req.api_key)
            .model(&req.model)
            .stream_prompt(prompt)
            .await
    } else if endpoint.is_some_and(|url| url.contains("api.x.ai")) {
        rs_ai::xai()
            .api_key(&req.api_key)
            .model(&req.model)
            .stream_prompt(prompt)
            .await
    } else if endpoint.is_none() || endpoint == Some("https://api.openai.com/v1") {
        rs_ai::chatgpt()
            .api_key(&req.api_key)
            .model(&req.model)
            .stream_prompt(prompt)
            .await
    } else {
        rs_ai::compatible(endpoint.unwrap_or_default())
            .api_key(&req.api_key)
            .model(&req.model)
            .stream_prompt(prompt)
            .await
    };
    result.map_err(|error| error.to_string())
}

/// Send chat completion to provider API
pub async fn chat_completion(req: ChatRequest) -> Result<ChatResponse, String> {
    if !req.xai_oauth {
        let content = rs_ai_completion(&req).await?;
        return Ok(ChatResponse {
            content,
            model: req.model,
            usage: None,
        });
    }
    let client = reqwest::Client::new();
    let endpoint = req
        .endpoint
        .as_deref()
        .unwrap_or("https://api.openai.com/v1");
    if is_gemini_endpoint(Some(endpoint)) {
        let response = client
            .post(gemini_url(endpoint, &req.model, false))
            .header("x-goog-api-key", &req.api_key)
            .json(&gemini_body(&req.messages))
            .send()
            .await
            .map_err(|error| format!("Request failed: {error}"))?;
        if !response.status().is_success() {
            let status = response.status();
            let text = response.text().await.unwrap_or_default();
            return Err(format!("API error {status}: {text}"));
        }
        let data = response
            .json::<serde_json::Value>()
            .await
            .map_err(|error| format!("Parse error: {error}"))?;
        return gemini_content(&data)
            .map(|content| ChatResponse {
                content,
                model: req.model,
                usage: None,
            })
            .ok_or("Gemini returned no text content".into());
    }
    let url = if req.xai_oauth {
        xai_oauth_url(endpoint, &req.model)
    } else {
        format!("{endpoint}/chat/completions")
    };

    let messages: Vec<serde_json::Value> = req
        .messages
        .iter()
        .map(|m| {
            serde_json::json!({
                "role": m.role,
                "content": m.text
            })
        })
        .collect();

    let body = if req.xai_oauth {
        xai_responses_body(&req.messages, &req.model, false)
    } else {
        serde_json::json!({
            "model": req.model,
            "messages": messages,
            "max_tokens": 2048,
        })
    };

    // Anthropic uses different headers and endpoint
    let is_anthropic = url.contains("anthropic");
    let resp = if is_anthropic {
        let anthropic_url = "https://api.anthropic.com/v1/messages";
        client
            .post(anthropic_url)
            .header("x-api-key", &req.api_key)
            .header("anthropic-version", "2023-06-01")
            .header("Content-Type", "application/json")
            .json(&serde_json::json!({
                "model": req.model,
                "max_tokens": 2048,
                "messages": messages
            }))
            .send()
            .await
            .map_err(|e| format!("Request failed: {}", e))?
    } else {
        let request = client
            .post(&url)
            .header("Authorization", format!("Bearer {}", req.api_key))
            .header("Content-Type", "application/json")
            .json(&body);
        let request = if req.xai_oauth {
            xai_oauth_headers(&req.model, &req.xai_session)
                .into_iter()
                .fold(request, |request, (name, value)| {
                    request.header(name, value)
                })
        } else {
            request
        };
        request
            .send()
            .await
            .map_err(|e| format!("Request failed: {}", e))?
    };

    if !resp.status().is_success() {
        let status = resp.status();
        let text = resp.text().await.unwrap_or_default();
        return Err(format!("API error {}: {}", status, text));
    }

    let data: serde_json::Value = resp
        .json()
        .await
        .map_err(|e| format!("Parse error: {}", e))?;

    let content = if req.xai_oauth {
        xai_responses_content(&data).ok_or("xAI returned no text content")?
    } else {
        data["choices"][0]["message"]["content"]
            .as_str()
            .unwrap_or("")
            .to_string()
    };

    let model = data["model"].as_str().unwrap_or(&req.model).to_string();

    Ok(ChatResponse {
        content,
        model,
        usage: None,
    })
}

/// Check if backend service is healthy
pub async fn health_check(url: &str) -> Result<bool, String> {
    let client = reqwest::Client::new();
    let resp = client
        .get(format!("{}/health", url))
        .timeout(std::time::Duration::from_secs(3))
        .send()
        .await
        .map_err(|e| format!("Health check failed: {}", e))?;
    Ok(resp.status().is_success())
}
