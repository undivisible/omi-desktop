//! Screen capture for the meeting overlay.
//!
//! Captures the display (or a specific window) as a JPEG, returns base64, and
//! feeds frames to a vision-capable model for live meeting insights. Mirrors
//! cheating-daddy's `getDisplayMedia` + Gemini vision loop, but runs natively on
//! macOS via `rs_peekaboo` (screen) and the `screencapture` CLI (window).

use std::ffi::c_void;
use std::hash::{DefaultHasher, Hasher};
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{LazyLock, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use base64::Engine;
use serde::{Deserialize, Serialize};
use tauri::async_runtime::JoinHandle;
use tauri::Emitter;

use crate::keychain;
use crate::meeting;
use crate::meeting_overlay;

const TAURI_PROVIDER_SERVICE: &str = "com.omi.desktop-tauri.provider";
const DEFAULT_CAPTURE_INTERVAL_SECS: u64 = 10;
const MAX_FRAME_WIDTH: u32 = 1920;

/// A capturable window returned by [`list_windows`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WindowInfo {
    pub id: u32,
    pub owner: String,
    pub title: Option<String>,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// Capture the current screen and return a base64-encoded JPEG.
pub fn capture_screen() -> Result<String, String> {
    let png_path = capture_screen_png()?;
    let base64_jpeg = png_path_to_base64_jpeg(&png_path)?;
    let _ = std::fs::remove_file(&png_path);
    Ok(base64_jpeg)
}

/// Capture a specific window by its CGWindowID and return a base64 JPEG.
#[cfg(target_os = "macos")]
pub fn capture_window(window_id: u32) -> Result<String, String> {
    let path = temp_jpeg_path("omi-window");
    let status = Command::new("screencapture")
        .arg("-x")
        .arg("-t")
        .arg("jpg")
        .arg("-l")
        .arg(window_id.to_string())
        .arg(&path)
        .status()
        .map_err(|e| format!("screencapture failed to launch: {e}"))?;
    if !status.success() {
        let _ = std::fs::remove_file(&path);
        return Err(format!(
            "screencapture exited with status {} for window {window_id}",
            status.code().unwrap_or(-1)
        ));
    }
    let bytes = std::fs::read(&path).map_err(|e| format!("read window capture: {e}"))?;
    let _ = std::fs::remove_file(&path);
    Ok(base64::engine::general_purpose::STANDARD.encode(&bytes))
}

#[cfg(not(target_os = "macos"))]
pub fn capture_window(_window_id: u32) -> Result<String, String> {
    Err("Window capture is only available on macOS.".into())
}

/// List capturable on-screen windows (normal-layer windows only).
#[cfg(target_os = "macos")]
pub fn list_windows() -> Vec<WindowInfo> {
    macos_list_windows().unwrap_or_default()
}

#[cfg(not(target_os = "macos"))]
pub fn list_windows() -> Vec<WindowInfo> {
    Vec::new()
}

fn capture_screen_png() -> Result<PathBuf, String> {
    use rs_peekaboo::{ImageMode, Peekaboo, PeekabooConfig};
    let pk = Peekaboo::with_config(PeekabooConfig::default());
    let cap = pk
        .image(ImageMode::Screen, None, false)
        .map_err(|e| format!("screen capture failed: {e}"))?;
    Ok(cap.path)
}

fn png_path_to_base64_jpeg(path: &PathBuf) -> Result<String, String> {
    let img = image::open(path).map_err(|e| format!("decode capture: {e}"))?;
    let resized = if img.width() > MAX_FRAME_WIDTH {
        img.resize(
            MAX_FRAME_WIDTH,
            u32::MAX,
            image::imageops::FilterType::Lanczos3,
        )
    } else {
        img
    };
    let mut buf = Vec::new();
    resized
        .write_to(
            &mut std::io::Cursor::new(&mut buf),
            image::ImageFormat::Jpeg,
        )
        .map_err(|e| format!("jpeg encode: {e}"))?;
    Ok(base64::engine::general_purpose::STANDARD.encode(&buf))
}

fn temp_jpeg_path(prefix: &str) -> PathBuf {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    std::env::temp_dir().join(format!("{prefix}-{stamp}.jpg"))
}

// --- macOS window enumeration via CGWindowListCopyWindowInfo -----------------

#[cfg(target_os = "macos")]
mod macos {
    use super::*;

    const K_CF_STRING_ENCODING_UTF8: u32 = 0x0800_0100;
    const K_CF_NUMBER_SINT32_TYPE: u32 = 3;
    const K_CF_NUMBER_FLOAT64_TYPE: u32 = 13;
    const K_CG_WINDOW_LIST_OPTION_ON_SCREEN_ONLY: u32 = 1;

    extern "C" {
        fn CGWindowListCopyWindowInfo(option: u32, relative_to_window: u32) -> *const c_void;
        fn CFArrayGetCount(array: *const c_void) -> isize;
        fn CFArrayGetValueAtIndex(array: *const c_void, idx: isize) -> *const c_void;
        fn CFDictionaryGetValue(dict: *const c_void, key: *const c_void) -> *const c_void;
        fn CFNumberGetValue(num: *const c_void, the_type: u32, value: *mut c_void) -> bool;
        fn CFStringGetCStringPtr(s: *const c_void, encoding: u32) -> *const std::ffi::c_char;
        fn CFRelease(cf: *const c_void);
        static kCGWindowNumber: *const c_void;
        static kCGWindowName: *const c_void;
        static kCGWindowOwnerName: *const c_void;
        static kCGWindowLayer: *const c_void;
        static kCGWindowBounds: *const c_void;
    }

    fn cf_string_to_string(s: *const c_void) -> Option<String> {
        if s.is_null() {
            return None;
        }
        // SAFETY: CFStringGetCStringPtr returns either a valid null-terminated C string pointer or null.
        unsafe {
            let ptr = CFStringGetCStringPtr(s, K_CF_STRING_ENCODING_UTF8);
            if ptr.is_null() {
                return None;
            }
            std::ffi::CStr::from_ptr(ptr)
                .to_str()
                .ok()
                .map(str::to_owned)
        }
    }

    fn cf_number_i32(num: *const c_void) -> Option<i32> {
        if num.is_null() {
            return None;
        }
        let mut value: i32 = 0;
        // SAFETY: CFNumberGetValue writes to the provided buffer matching the requested numeric type.
        unsafe {
            if CFNumberGetValue(
                num,
                K_CF_NUMBER_SINT32_TYPE,
                &mut value as *mut _ as *mut c_void,
            ) {
                Some(value)
            } else {
                None
            }
        }
    }

    fn cf_number_f64(num: *const c_void) -> Option<f64> {
        if num.is_null() {
            return None;
        }
        let mut value: f64 = 0.0;
        // SAFETY: CFNumberGetValue writes to the provided buffer matching the requested numeric type.
        unsafe {
            if CFNumberGetValue(
                num,
                K_CF_NUMBER_FLOAT64_TYPE,
                &mut value as *mut _ as *mut c_void,
            ) {
                Some(value)
            } else {
                None
            }
        }
    }

    fn bounds_value(bounds: *const c_void, key: &str) -> Option<f64> {
        if bounds.is_null() {
            return None;
        }
        let cf_key = cf_string(key)?;
        // SAFETY: CFDictionaryGetValue returns the value pointer for the key or null;
        // the key is a valid CFString created by cf_string below.
        let value = unsafe { cf_number_f64(CFDictionaryGetValue(bounds, cf_key)) };
        if !cf_key.is_null() {
            // SAFETY: cf_string transferred ownership of the CFString to us; release it.
            unsafe { CFRelease(cf_key) };
        }
        value
    }

    fn cf_string(s: &str) -> Option<*const c_void> {
        // CGWindow bounds keys are CFString constants created via CFSTR at
        // runtime; they are not exported as symbols, so build them from the
        // known CoreGraphics dictionary keys through the exported window-list
        // constants instead. Bounds keys ("X","Y","Width","Height") are plain
        // CFStrings we construct lazily via CFStringCreateWithCString.
        extern "C" {
            fn CFStringCreateWithCString(
                alloc: *const c_void,
                cstr: *const std::ffi::c_char,
                encoding: u32,
            ) -> *const c_void;
        }
        let c = std::ffi::CString::new(s).ok()?;
        // SAFETY: CFStringCreateWithCString returns either a valid CFString reference or null.
        unsafe {
            let cf_str =
                CFStringCreateWithCString(std::ptr::null(), c.as_ptr(), K_CF_STRING_ENCODING_UTF8);
            if cf_str.is_null() {
                None
            } else {
                Some(cf_str)
            }
        }
    }

    pub(super) fn list_windows() -> Result<Vec<WindowInfo>, String> {
        // SAFETY: CoreGraphics returns a CFArray we own and must release; values are borrowed only for the loop.
        unsafe {
            let array = CGWindowListCopyWindowInfo(K_CG_WINDOW_LIST_OPTION_ON_SCREEN_ONLY, 0);
            if array.is_null() {
                return Ok(Vec::new());
            }
            let count = CFArrayGetCount(array);
            let mut windows = Vec::new();
            for idx in 0..count {
                let dict = CFArrayGetValueAtIndex(array, idx);
                if dict.is_null() {
                    continue;
                }
                let layer = cf_number_i32(CFDictionaryGetValue(dict, kCGWindowLayer));
                if layer != Some(0) {
                    continue;
                }
                let id = match cf_number_i32(CFDictionaryGetValue(dict, kCGWindowNumber)) {
                    Some(id) if id > 0 => id as u32,
                    _ => continue,
                };
                let owner = cf_string_to_string(CFDictionaryGetValue(dict, kCGWindowOwnerName))
                    .unwrap_or_default();
                if owner.trim().is_empty() {
                    continue;
                }
                let title = cf_string_to_string(CFDictionaryGetValue(dict, kCGWindowName));
                let bounds = CFDictionaryGetValue(dict, kCGWindowBounds);
                let x = bounds_value(bounds, "X").unwrap_or(0.0);
                let y = bounds_value(bounds, "Y").unwrap_or(0.0);
                let width = bounds_value(bounds, "Width").unwrap_or(0.0);
                let height = bounds_value(bounds, "Height").unwrap_or(0.0);
                if width <= 0.0 || height <= 0.0 {
                    continue;
                }
                windows.push(WindowInfo {
                    id,
                    owner,
                    title: title.filter(|t| !t.trim().is_empty()),
                    x,
                    y,
                    width,
                    height,
                });
            }
            CFRelease(array);
            Ok(windows)
        }
    }
}

#[cfg(target_os = "macos")]
fn macos_list_windows() -> Result<Vec<WindowInfo>, String> {
    macos::list_windows()
}

// --- Vision analysis --------------------------------------------------------

/// Map a meeting profile name to a vision-analysis system prompt.
fn profile_prompt(profile: &str) -> String {
    let base = "You are a live meeting assistant watching the participant's screen. \
        Analyze the shared screen and surface concise, actionable insights for the meeting. \
        Reply with ONLY valid JSON: {\"insights\":[{\"kind\":\"note|decision|action|response\",\
        \"text\":\"one-sentence insight\"}]}. If nothing actionable is visible, return {\"insights\":[]}.";
    let role = match profile.trim().to_ascii_lowercase().as_str() {
        "interview" => {
            "Context: a technical interview. Surface key topics, hints, and concise answers."
        }
        "sales" => {
            "Context: a sales call. Surface objections, next steps, and relevant data points."
        }
        "negotiation" => "Context: a negotiation. Surface leverage points, concessions, and risks.",
        "presentation" => {
            "Context: a presentation. Surface slide takeaways and audience questions to anticipate."
        }
        "meeting" | "" => {
            "Context: a working meeting. Surface decisions, action items, and open questions."
        }
        other => return format!("{base}\nContext: {other}."),
    };
    format!("{base}\n{role}")
}

fn parse_insights(content: &str) -> Vec<ScreenInsight> {
    let trimmed = content.trim();
    let candidate = trimmed
        .find('{')
        .and_then(|start| trimmed.rfind('}').map(|end| &trimmed[start..=end]))
        .unwrap_or(trimmed);
    serde_json::from_str::<serde_json::Value>(candidate)
        .ok()
        .and_then(|v| v.get("insights").and_then(|i| i.as_array()).cloned())
        .map(|arr| {
            arr.iter()
                .filter_map(|i| {
                    Some(ScreenInsight {
                        kind: i
                            .get("kind")
                            .and_then(|k| k.as_str())
                            .unwrap_or("note")
                            .to_string(),
                        text: i.get("text")?.as_str()?.to_string(),
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScreenInsight {
    pub kind: String,
    pub text: String,
}

const GEMINI_VISION_MODEL: &str = "gemini-3.5-flash";

/// Send a base64 JPEG to a vision-capable model and return parsed insights.
///
/// Provider precedence: Gemini (gemini-3.5-flash) → OpenAI (gpt-4o) → local
/// Ollama (llava). Keys are read from the keychain.
pub async fn analyze_frame(base64_jpeg: &str, profile: &str) -> Result<Vec<ScreenInsight>, String> {
    let prompt = profile_prompt(profile);
    if let Ok(Some(key)) = keychain::get(TAURI_PROVIDER_SERVICE, "gemini") {
        if !key.trim().is_empty() {
            return analyze_with_gemini(&key, GEMINI_VISION_MODEL, base64_jpeg, &prompt).await;
        }
    }
    if let Ok(Some(key)) = keychain::get(TAURI_PROVIDER_SERVICE, "openai") {
        if !key.trim().is_empty() {
            return analyze_with_openai(&key, "gpt-4o", base64_jpeg, &prompt).await;
        }
    }
    if let Ok(Some(_)) = keychain::get(TAURI_PROVIDER_SERVICE, "ollama") {
        return analyze_with_ollama("llava", base64_jpeg, &prompt).await;
    }
    Err(
        "No vision provider configured. Add a Gemini or OpenAI key, or run Ollama with llava."
            .into(),
    )
}

async fn analyze_with_gemini(
    api_key: &str,
    model: &str,
    base64_jpeg: &str,
    prompt: &str,
) -> Result<Vec<ScreenInsight>, String> {
    let url = format!(
        "https://generativelanguage.googleapis.com/v1beta/models/{model}:generateContent?key={api_key}"
    );
    let body = serde_json::json!({
        "contents": [{
            "parts": [
                { "inline_data": { "mime_type": "image/jpeg", "data": base64_jpeg } },
                { "text": prompt }
            ]
        }]
    });
    let response = reqwest::Client::new()
        .post(&url)
        .json(&body)
        .timeout(std::time::Duration::from_secs(30))
        .send()
        .await
        .map_err(|e| format!("gemini request: {e}"))?;
    let status = response.status();
    let text = response
        .text()
        .await
        .map_err(|e| format!("gemini body: {e}"))?;
    if !status.is_success() {
        return Err(format!("gemini {status}: {}", truncate(&text, 200)));
    }
    let value: serde_json::Value =
        serde_json::from_str(&text).map_err(|e| format!("gemini parse: {e}"))?;
    let output = value
        .get("candidates")
        .and_then(|c| c.get(0))
        .and_then(|c| c.get("content"))
        .and_then(|c| c.get("parts"))
        .and_then(|p| p.get(0))
        .and_then(|p| p.get("text"))
        .and_then(|t| t.as_str())
        .ok_or_else(|| "gemini returned no text".to_string())?;
    Ok(parse_insights(output))
}

async fn analyze_with_openai(
    api_key: &str,
    model: &str,
    base64_jpeg: &str,
    prompt: &str,
) -> Result<Vec<ScreenInsight>, String> {
    let data_url = format!("data:image/jpeg;base64,{base64_jpeg}");
    let body = serde_json::json!({
        "model": model,
        "messages": [{
            "role": "user",
            "content": [
                { "type": "text", "text": prompt },
                { "type": "image_url", "image_url": { "url": data_url } }
            ]
        }]
    });
    let response = reqwest::Client::new()
        .post("https://api.openai.com/v1/chat/completions")
        .bearer_auth(api_key)
        .json(&body)
        .timeout(std::time::Duration::from_secs(30))
        .send()
        .await
        .map_err(|e| format!("openai request: {e}"))?;
    let status = response.status();
    let text = response
        .text()
        .await
        .map_err(|e| format!("openai body: {e}"))?;
    if !status.is_success() {
        return Err(format!("openai {status}: {}", truncate(&text, 200)));
    }
    let value: serde_json::Value =
        serde_json::from_str(&text).map_err(|e| format!("openai parse: {e}"))?;
    let output = value
        .get("choices")
        .and_then(|c| c.get(0))
        .and_then(|c| c.get("message"))
        .and_then(|m| m.get("content"))
        .and_then(|t| t.as_str())
        .ok_or_else(|| "openai returned no content".to_string())?;
    Ok(parse_insights(output))
}

async fn analyze_with_ollama(
    model: &str,
    base64_jpeg: &str,
    prompt: &str,
) -> Result<Vec<ScreenInsight>, String> {
    let body = serde_json::json!({
        "model": model,
        "stream": false,
        "messages": [{
            "role": "user",
            "content": prompt,
            "images": [base64_jpeg]
        }]
    });
    let response = reqwest::Client::new()
        .post("http://127.0.0.1:11434/api/chat")
        .json(&body)
        .timeout(std::time::Duration::from_secs(60))
        .send()
        .await
        .map_err(|e| format!("ollama request: {e}"))?;
    let status = response.status();
    let text = response
        .text()
        .await
        .map_err(|e| format!("ollama body: {e}"))?;
    if !status.is_success() {
        return Err(format!("ollama {status}: {}", truncate(&text, 200)));
    }
    let value: serde_json::Value =
        serde_json::from_str(&text).map_err(|e| format!("ollama parse: {e}"))?;
    let output = value
        .get("message")
        .and_then(|m| m.get("content"))
        .and_then(|t| t.as_str())
        .ok_or_else(|| "ollama returned no content".to_string())?;
    Ok(parse_insights(output))
}

fn truncate(s: &str, max: usize) -> String {
    if s.len() <= max {
        s.to_string()
    } else {
        format!("{}…", &s[..max])
    }
}

// --- Periodic capture loop --------------------------------------------------

static CAPTURE_RUNNING: AtomicBool = AtomicBool::new(false);
static CAPTURE_TASK: LazyLock<Mutex<Option<JoinHandle<()>>>> = LazyLock::new(|| Mutex::new(None));
static LAST_FRAME_HASH: LazyLock<Mutex<Option<u64>>> = LazyLock::new(|| Mutex::new(None));

fn frame_hash(frame: &str) -> u64 {
    let mut hasher = DefaultHasher::new();
    hasher.write(frame.as_bytes());
    hasher.finish()
}

/// Start a background task that captures the screen every `interval_secs`
/// seconds while a meeting is active and the overlay is visible, then emits
/// insights to the meeting overlay.
pub fn start_periodic_capture(app: tauri::AppHandle, interval_secs: u64, profile: String) {
    if CAPTURE_RUNNING
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .is_err()
    {
        return;
    }
    let interval = interval_secs.max(2);
    let handle = tauri::async_runtime::spawn(async move {
        let mut ticker = tokio::time::interval(std::time::Duration::from_secs(interval));
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        loop {
            ticker.tick().await;
            if !CAPTURE_RUNNING.load(Ordering::Acquire) {
                break;
            }
            if !meeting::is_active() || !meeting_overlay::overlay_visible() {
                continue;
            }
            let app = app.clone();
            let profile = profile.clone();
            let capture = tauri::async_runtime::spawn_blocking(capture_screen)
                .await
                .map_err(|e| e.to_string())
                .and_then(|r| r);
            let base64_jpeg = match capture {
                Ok(data) => data,
                Err(error) => {
                    let _ = app.emit(
                        "meeting-overlay-screen-analysis",
                        serde_json::json!({ "error": error }),
                    );
                    continue;
                }
            };
            let hash = frame_hash(&base64_jpeg);
            if let Ok(mut last) = LAST_FRAME_HASH.lock() {
                if *last == Some(hash) {
                    continue;
                }
                *last = Some(hash);
            }
            match analyze_frame(&base64_jpeg, &profile).await {
                Ok(insights) => {
                    let _ = app.emit(
                        "meeting-overlay-screen-analysis",
                        serde_json::json!({
                            "insights": &insights,
                            "frame": base64_jpeg,
                        }),
                    );
                    for insight in insights {
                        let id = format!(
                            "screen-{}",
                            SystemTime::now()
                                .duration_since(UNIX_EPOCH)
                                .unwrap_or_default()
                                .as_nanos()
                        );
                        let kind = match insight.kind.as_str() {
                            "decision" => "decision",
                            "action" => "action",
                            "response" => "note",
                            _ => "note",
                        };
                        let _ = app.emit(
                            "meeting-overlay-suggestion",
                            serde_json::json!({
                                "id": id,
                                "text": insight.text,
                                "kind": kind,
                            }),
                        );
                    }
                }
                Err(error) => {
                    let _ = app.emit(
                        "meeting-overlay-screen-analysis",
                        serde_json::json!({ "error": error }),
                    );
                }
            }
        }
    });
    if let Ok(mut slot) = CAPTURE_TASK.lock() {
        *slot = Some(handle);
    }
}

/// Stop the periodic capture task.
pub fn stop_periodic_capture() {
    CAPTURE_RUNNING.store(false, Ordering::Release);
    if let Ok(mut slot) = CAPTURE_TASK.lock() {
        if let Some(handle) = slot.take() {
            handle.abort();
        }
    }
    if let Ok(mut last) = LAST_FRAME_HASH.lock() {
        *last = None;
    }
}

pub fn periodic_capture_running() -> bool {
    CAPTURE_RUNNING.load(Ordering::Acquire)
}

pub fn default_capture_interval() -> u64 {
    DEFAULT_CAPTURE_INTERVAL_SECS
}

// --- Tests ------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::{parse_insights, profile_prompt, GEMINI_VISION_MODEL};

    #[test]
    fn uses_the_current_gemini_vision_model() {
        assert_eq!(GEMINI_VISION_MODEL, "gemini-3.5-flash");
    }

    #[test]
    fn profile_prompt_includes_context_for_known_profiles() {
        assert!(profile_prompt("interview").contains("technical interview"));
        assert!(profile_prompt("sales").contains("sales call"));
        assert!(profile_prompt("").contains("working meeting"));
        assert!(profile_prompt("standup").contains("standup"));
    }

    #[test]
    fn parse_insights_extracts_kind_and_text() {
        let json = r#"{"insights":[{"kind":"decision","text":"Approve the rollout"},{"kind":"action","text":"Send the plan"}]}"#;
        let insights = parse_insights(json);
        assert_eq!(insights.len(), 2);
        assert_eq!(insights[0].kind, "decision");
        assert_eq!(insights[1].text, "Send the plan");
    }

    #[test]
    fn parse_insights_returns_empty_for_no_array() {
        assert!(parse_insights("not json").is_empty());
        assert!(parse_insights(r#"{"insights":[]}"#).is_empty());
    }

    #[test]
    fn parse_insights_recovers_json_embedded_in_prose() {
        let prose = "Here is the analysis: {\"insights\":[{\"kind\":\"note\",\"text\":\"Slide 3 shows revenue up 12%\"}]} done.";
        let insights = parse_insights(prose);
        assert_eq!(insights.len(), 1);
        assert_eq!(insights[0].text, "Slide 3 shows revenue up 12%");
    }
}
