use std::sync::Mutex;

static ACTIVE_CONTEXT: Mutex<Option<DictationContext>> = Mutex::new(None);

pub fn set_active_context(ctx: DictationContext) {
    if let Ok(mut guard) = ACTIVE_CONTEXT.lock() {
        *guard = Some(ctx);
    }
}

pub fn take_active_context() -> Option<DictationContext> {
    ACTIVE_CONTEXT
        .lock()
        .ok()
        .and_then(|mut guard| guard.take())
}

pub fn type_text(text: &str) -> Result<(), String> {
    use enigo::{Direction, Enigo, Keyboard, Settings};

    let mut enigo =
        Enigo::new(&Settings::default()).map_err(|error| format!("Input unavailable: {error}"))?;

    let mut pending = String::new();
    for character in text.chars() {
        if character == '\n' {
            if !pending.is_empty() {
                enigo
                    .text(&pending)
                    .map_err(|error| format!("Type failed: {error}"))?;
                pending.clear();
            }
            enigo
                .key(enigo::Key::Return, Direction::Click)
                .map_err(|error| format!("Return failed: {error}"))?;
        } else {
            pending.push(character);
        }
    }
    if !pending.is_empty() {
        enigo
            .text(&pending)
            .map_err(|error| format!("Type failed: {error}"))?;
    }
    Ok(())
}

#[derive(Debug, Clone, Default)]
pub struct DictationContext {
    pub app_name: Option<String>,
    pub window_title: Option<String>,
}

pub fn capture_context() -> DictationContext {
    let app = crate::rewind_scheduler::frontmost_app();
    DictationContext {
        app_name: app.as_ref().map(|a| a.name.clone()),
        window_title: app.as_ref().and_then(|a| a.window_title.clone()),
    }
}

fn parse_dictionary(text: &str) -> Vec<(String, String)> {
    text.lines()
        .filter_map(|line| {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                return None;
            }
            let mut parts = line.splitn(2, "->");
            let from = parts.next()?.trim();
            let to = parts.next()?.trim();
            if from.is_empty() || to.is_empty() {
                return None;
            }
            Some((from.to_lowercase(), to.to_string()))
        })
        .collect()
}

pub fn apply_dictionary(text: &str, dictionary: &str) -> String {
    let entries = parse_dictionary(dictionary);
    if entries.is_empty() {
        return text.to_string();
    }
    let mut result = text.to_string();
    for (from, to) in entries {
        result = result.replace(&from, &to);
    }
    result
}

pub async fn cleanup_transcript(
    app: &tauri::AppHandle,
    raw: &str,
    context: &DictationContext,
    vocabulary: &str,
    dictionary: &str,
) -> Option<String> {
    let (provider, api_key, endpoint, model) = crate::current_llm_config(app, "dictation");
    if provider.is_empty() || api_key.is_empty() {
        return None;
    }

    let context_block = match (&context.app_name, &context.window_title) {
        (Some(name), Some(title)) => format!("Active application: {name} — {title}"),
        (Some(name), None) => format!("Active application: {name}"),
        _ => "No active application context available.".to_string(),
    };

    let vocab_block = if vocabulary.is_empty() {
        String::new()
    } else {
        format!("\nUse these custom terms: {vocabulary}.")
    };

    let dict_block = if dictionary.is_empty() {
        String::new()
    } else {
        format!("\nApply these exact replacements: {dictionary}.")
    };

    let prompt = format!(
        "You are a dictation cleanup assistant. Correct capitalization, punctuation, and spacing. \
         Respect the active application context. \
         Expand shorthand only when it is obvious. \
         Do not add commentary, headings, or explanations. Output only the cleaned text.{vocab_block}{dict_block}\n\n{context_block}\n\nRaw dictation:\n{raw}"
    );

    let req = crate::backend_bridge::ChatRequest {
        messages: vec![crate::backend_bridge::ChatMsg {
            role: "user".to_string(),
            text: prompt,
        }],
        model,
        api_key,
        endpoint,
        xai_oauth: false,
        xai_session: String::new(),
    };

    match crate::backend_bridge::chat_completion(req).await {
        Ok(resp) => Some(resp.content.trim().to_string()),
        Err(_) => None,
    }
}
