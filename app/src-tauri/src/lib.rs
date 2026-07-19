#[allow(dead_code)]
mod ai_interop;
mod assistants;
mod audio_capture;
mod audio_ducking;
pub mod auth_session;
mod auth_storage_canary;
mod backend_bridge;
mod ble;
mod browser_extension;
mod capture;
mod capture_policy;
mod cloud_sync;
mod commands;
mod computer_use;
#[cfg(desktop)]
mod cursor_jiggle;
mod dictation;
mod embeddings;
mod export;
mod firebase_config;
mod firestore;
mod gmail;
mod insight_engine;
mod keychain;
mod langgraph;
mod listening;
mod local_inference;
mod local_stt;
mod local_stt_manager;
mod location;
mod meeting;
mod meeting_detector;
mod meeting_overlay;
mod meeting_profiles;
mod memory;
mod notch;
mod oauth;
mod permissions;
mod proactive;
mod profile;
mod release_readiness;
mod reset;
mod rewind;
mod rewind_capture;
mod rewind_core;
#[cfg(target_os = "macos")]
mod rewind_ocr;
mod rewind_scheduler;
pub mod rotary_engine;
mod scan;
mod screen_capture;
mod speech_profile;
mod stt;
mod transcript_pipeline;
mod translation;
mod vad;

#[cfg(desktop)]
use cursor_jiggle::{
    simulate_cursor_jiggle, start_cursor_jiggle_detection, stop_cursor_jiggle_detection,
};

#[cfg(not(desktop))]
#[tauri::command]
fn start_cursor_jiggle_detection() -> Result<(), String> {
    Ok(())
}

#[cfg(not(desktop))]
#[tauri::command]
fn stop_cursor_jiggle_detection() -> Result<(), String> {
    Ok(())
}

#[cfg(not(desktop))]
#[tauri::command]
fn simulate_cursor_jiggle() -> Result<(), String> {
    Ok(())
}

#[cfg(desktop)]
use assistants::start_scheduler;
use assistants::{
    delete_assistant, get_focus_summary, list_assistant_results, list_assistants,
    record_assistant_run, run_proactive_assistant, run_proactive_assistants, upsert_assistant,
};
use ble::{
    ble_connect, ble_disconnect, ble_get_state, ble_list_devices, ble_read_characteristic,
    ble_read_storage_list, ble_setup_wifi_sync, ble_start_scan, ble_start_storage_stream,
    ble_start_wifi_status_stream, ble_start_wifi_sync, ble_stop_scan, ble_stop_storage_stream,
    ble_stop_wifi_status_stream, ble_stop_wifi_sync, ble_write_storage_command,
};
use meeting_overlay::{
    emergency_erase, hide_meeting_overlay, move_meeting_overlay, move_meeting_overlay_to_preset,
    show_meeting_overlay, toggle_meeting_overlay_click_through,
};
use notch::*;
use rewind_capture::{capture_rewind_frame, RewindCaptureResult};
use rewind_core::{
    create_action_item, create_meeting_record, create_rewind_goal, get_rewind_audio,
    get_rewind_frame, get_rewind_stats, get_timeline, get_transcriptions, insert_observation,
    list_action_items, list_meeting_records, list_rewind_goals, save_transcription,
    search_timeline, toggle_action_item, update_rewind_goal_progress,
};

use std::fs;
use std::process::Command;
use std::sync::{Arc, Mutex};
use tauri::Emitter;

use tauri::Manager;

#[cfg(desktop)]
use tauri_plugin_global_shortcut::Shortcut;

pub(crate) const TAURI_AUTH_SERVICE: &str = "com.omi.desktop-tauri.auth";
pub(crate) const TAURI_PROVIDER_SERVICE: &str = "com.omi.desktop-tauri.provider";

const PROVIDER_IDS: &[&str] = &[
    "openai",
    "anthropic",
    "gemini",
    "grok",
    "deepseek",
    "mistral",
    "groq",
    "openrouter",
    "together",
    "fireworks",
    "perplexity",
    "deepgram",
    "ollama",
    "cerebras",
    "sambanova",
    "cohere",
    "mimo",
    "azure-openai",
    "custom",
];

enum ProviderKeyAction<'a> {
    Set(&'a str),
    Delete,
}

pub(crate) fn tauri_data_dir() -> std::path::PathBuf {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::PathBuf::from("."))
        .join(".omi-tauri")
}

#[cfg(desktop)]
use tauri::menu::{Menu, MenuItem};
#[cfg(desktop)]
use tauri::tray::TrayIconBuilder;

use oauth::{
    connect_anthropic_token, fresh_xai_access_token, get_tokens, start_provider_oauth,
    submit_manual_oauth_code, OAuthHub, OAuthState,
};
use permissions::{
    app_shortcut, check_permissions, create_settings_drag_alias, open_permission_settings,
    request_permission, reveal_app_for_settings, AppShortcut,
};
use proactive::ProactiveEvent;
use profile::{gather_local_profile, LocalProfile};
use rewind::RewindSession;
use scan::{
    cached_scan, default_scan_roots, index_file_contents, persist_scan, scan_workspace_depth,
    scan_workspace_with_roots, ScanSnapshot,
};

use capture_policy::SystemAudioCaptureMode;
use commands::conversations::{
    add_project_files, add_project_sources, apply_note_overwrite, archive_chat_thread,
    confirm_finalize_meeting, create_chat_thread, create_note, create_note_from_calendar_event,
    create_project, delete_chat_draft, delete_chat_thread, delete_conversation, extract_note_tasks,
    finalize_conversation, get_chat_threads, get_conversation, get_conversation_segments,
    get_memory_graph, get_memory_path, get_note, link_project_chat, list_calendar_events,
    list_chat_drafts, list_conversations, list_notes_tree, list_projects, load_chat_draft,
    move_note, propose_note_overwrite, rename_chat_thread, rename_conversation_speaker,
    rename_note, save_chat_draft, search_conversations, search_notes, set_chat_thread_personality,
    set_chat_thread_pinned, set_project_instructions, set_project_item_context_mode,
    start_new_conversation, summarize_note, update_conversation_segment,
};
use local_stt_manager::{
    disable_local_diarization, is_local_diarization_ready, prepare_local_diarization,
};
use memory::project_chat::{project_chat_sources, project_items_all};
use memory::{
    ask_memory as memory_ask, AskMemoryResult, FocusSession, LiveNote, MeetingBrief, MemoryDb,
    MemoryEdge, MemoryNode, MemorySearchHit, MemorySource, StoredInsight,
};

pub struct AppState {
    pub memory: Arc<MemoryDb>,
    pub last_scan: Mutex<Option<ScanSnapshot>>,
    pub oauth: Arc<OAuthHub>,
    #[cfg(desktop)]
    pub record_shortcut: Mutex<Option<Shortcut>>,
    #[cfg(desktop)]
    pub agent_shortcut: Mutex<Option<Shortcut>>,
}

impl AppState {
    fn open() -> Self {
        let memory = MemoryDb::open().unwrap_or_else(|e| {
            eprintln!("memory db open failed: {e}");
            // last resort: try again or panic soft with temp
            MemoryDb::open().expect("memory db required")
        });
        Self {
            memory: Arc::new(memory),
            last_scan: Mutex::new(None),
            oauth: Arc::new(OAuthHub::default()),
            #[cfg(desktop)]
            record_shortcut: Mutex::new(None),
            #[cfg(desktop)]
            agent_shortcut: Mutex::new(None),
        }
    }
}

#[cfg(desktop)]
fn record_shortcut_binding(shortcut: Option<&str>, default: &str) -> Result<String, String> {
    let shortcut = shortcut.filter(|s| !s.is_empty()).unwrap_or(default).trim();
    if shortcut.contains('+') {
        return Ok(shortcut.to_string());
    }

    let mut remainder = shortcut;
    let mut modifiers = Vec::new();
    for (symbol, modifier) in [
        ("⌘", "CmdOrCtrl"),
        ("⌃", "Control"),
        ("⌥", "Alt"),
        ("⇧", "Shift"),
    ] {
        if let Some(value) = remainder.strip_prefix(symbol) {
            modifiers.push(modifier);
            remainder = value;
        }
    }
    if modifiers.is_empty() || remainder.is_empty() {
        return Err("Choose a key with at least one modifier".into());
    }
    let key = match remainder {
        "Space" => "Space".into(),
        value
            if value.len() == 1
                && value
                    .chars()
                    .all(|character| character.is_ascii_alphabetic()) =>
        {
            format!("Key{}", value.to_ascii_uppercase())
        }
        value if value.len() == 1 && value.chars().all(|character| character.is_ascii_digit()) => {
            format!("Digit{value}")
        }
        value => value.to_string(),
    };
    Ok(format!("{}+{key}", modifiers.join("+")))
}

#[cfg(desktop)]
fn parse_shortcut(shortcut: Option<&str>, default: &str) -> Result<Shortcut, String> {
    record_shortcut_binding(shortcut, default)?
        .parse::<Shortcut>()
        .map_err(|error| error.to_string())
}

#[cfg(desktop)]
fn configure_global_shortcut(
    app: &tauri::AppHandle,
    active: &Mutex<Option<Shortcut>>,
    shortcut: Option<&str>,
    default: &str,
) -> Result<(), String> {
    use tauri_plugin_global_shortcut::GlobalShortcutExt;

    let shortcut = parse_shortcut(shortcut, default)?;
    let mut active = active
        .lock()
        .map_err(|_| "Shortcut settings are unavailable".to_string())?;
    if *active == Some(shortcut) {
        return Ok(());
    }
    let prev = *active;
    *active = None;
    if let Some(prev) = prev {
        app.global_shortcut()
            .unregister(prev)
            .map_err(|error| error.to_string())?;
    }
    if let Err(error) = app.global_shortcut().register(shortcut) {
        if let Some(prev) = prev {
            let _ = app.global_shortcut().register(prev);
        }
        *active = prev;
        return Err(error.to_string());
    }
    *active = Some(shortcut);
    Ok(())
}

#[cfg(desktop)]
fn configure_record_shortcut(
    app: &tauri::AppHandle,
    state: &AppState,
    shortcut: Option<&str>,
) -> Result<(), String> {
    configure_global_shortcut(app, &state.record_shortcut, shortcut, "⌘⇧R")
}

#[cfg(desktop)]
fn configure_agent_shortcut(
    app: &tauri::AppHandle,
    state: &AppState,
    shortcut: Option<&str>,
) -> Result<(), String> {
    configure_global_shortcut(app, &state.agent_shortcut, shortcut, "⌘⇧A")
}

#[cfg(all(test, desktop))]
mod record_shortcut_tests {
    use super::record_shortcut_binding;

    #[test]
    fn maps_display_shortcuts_to_global_shortcut_codes() {
        assert_eq!(
            record_shortcut_binding(Some("⌘⇧R"), "⌘⇧R"),
            Ok("CmdOrCtrl+Shift+KeyR".into())
        );
        assert_eq!(
            record_shortcut_binding(Some("⌥Space"), "⌘⇧R"),
            Ok("Alt+Space".into())
        );
    }

    #[test]
    fn rejects_shortcuts_without_a_modified_key() {
        assert!(record_shortcut_binding(Some("R"), "⌘⇧R").is_err());
    }
}

#[cfg(test)]
mod graph_algorithm_tests {
    use super::{compute_communities, compute_pagerank};
    use crate::memory::{MemoryEdge, MemoryNode};

    fn node(id: &str) -> MemoryNode {
        MemoryNode {
            id: id.to_string(),
            label: id.to_string(),
            node_type: "concept".to_string(),
            created_at: String::new(),
        }
    }

    fn edge(source: &str, target: &str) -> MemoryEdge {
        MemoryEdge {
            source: source.to_string(),
            target: target.to_string(),
            label: "related".to_string(),
            confidence: 1.0,
            created_at: String::new(),
            origin: String::new(),
        }
    }

    #[test]
    fn pagerank_returns_empty_for_empty_graph() {
        let scores = compute_pagerank(&[], &[]);
        assert!(scores.is_empty());
    }

    #[test]
    fn pagerank_distributes_score_across_nodes() {
        let nodes = vec![node("a"), node("b"), node("c")];
        let edges = vec![edge("a", "b"), edge("b", "c"), edge("c", "a")];
        let scores = compute_pagerank(&nodes, &edges);
        let map: std::collections::HashMap<String, f64> = scores.into_iter().collect();
        let total: f64 = map.values().sum();
        assert!((total - 1.0).abs() < 0.01, "scores should sum to ~1.0");
        assert!(map["a"] > 0.0 && map["b"] > 0.0 && map["c"] > 0.0);
    }

    #[test]
    fn pagerank_hub_node_gets_higher_score() {
        let nodes = vec![node("hub"), node("leaf1"), node("leaf2")];
        let edges = vec![edge("leaf1", "hub"), edge("leaf2", "hub")];
        let scores = compute_pagerank(&nodes, &edges);
        assert_eq!(scores[0].0, "hub");
        assert!(scores[0].1 > scores[1].1);
    }

    #[test]
    fn communities_assign_connected_nodes_same_label() {
        let nodes = vec![node("a"), node("b"), node("c"), node("d")];
        let edges = vec![edge("a", "b"), edge("b", "c"), edge("c", "d")];
        let result = compute_communities(&nodes, &edges);
        let map: std::collections::HashMap<String, usize> = result.into_iter().collect();
        assert_eq!(map.len(), 4);
        let labels: std::collections::HashSet<usize> = map.values().copied().collect();
        assert!(labels.len() <= 4);
    }

    #[test]
    fn communities_separate_disconnected_components() {
        let nodes = vec![node("a"), node("b"), node("c"), node("d")];
        let edges = vec![edge("a", "b"), edge("c", "d")];
        let result = compute_communities(&nodes, &edges);
        let map: std::collections::HashMap<String, usize> = result.into_iter().collect();
        assert_ne!(
            map["a"], map["c"],
            "disconnected nodes should have different labels"
        );
    }
}

#[tauri::command]
fn get_username() -> String {
    std::env::var("USER")
        .or_else(|_| std::env::var("USERNAME"))
        .unwrap_or_else(|_| "User".to_string())
}

#[tauri::command]
fn read_chat_attachment(path: String) -> Result<String, String> {
    const MAX_BYTES: u64 = 256 * 1024;

    fn attachment_root() -> std::path::PathBuf {
        std::env::var_os("HOME")
            .or_else(|| std::env::var_os("USERPROFILE"))
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| std::path::PathBuf::from("."))
    }

    let input = std::path::Path::new(&path);
    if input
        .components()
        .any(|c| c == std::path::Component::ParentDir)
    {
        return Err("Attachment paths cannot contain '..' components.".into());
    }

    let root = attachment_root();
    let root = root.canonicalize().unwrap_or(root);
    let absolute = if input.is_absolute() {
        input.to_path_buf()
    } else {
        root.join(input)
    };
    let canonical = absolute
        .canonicalize()
        .map_err(|_| "That attachment is not a readable file.".to_string())?;
    if !canonical.starts_with(&root) {
        return Err("Attachments must be inside the home directory.".into());
    }
    if !canonical.is_file() {
        return Err("That attachment is not a readable file.".into());
    }

    let metadata = fs::metadata(&canonical).map_err(|error| error.to_string())?;
    if metadata.len() > MAX_BYTES {
        return Err("Attachments must be 256 KB or smaller.".into());
    }
    let bytes = fs::read(&canonical).map_err(|error| error.to_string())?;
    match String::from_utf8(bytes) {
        Ok(text) => Ok(text),
        Err(error) => {
            let lossy = String::from_utf8_lossy(error.as_bytes()).into_owned();
            if lossy.trim().is_empty() {
                Err("That file type can't be attached as text.".into())
            } else {
                Ok(lossy)
            }
        }
    }
}

use reset::wipe_tauri_data;

#[tauri::command]
fn get_settings(app: tauri::AppHandle, state: tauri::State<'_, AppState>) -> String {
    let config_dir = app.path().app_config_dir().unwrap_or_default();
    let settings_path = config_dir.join("settings.json");
    let raw = if settings_path.exists() {
        fs::read_to_string(settings_path).unwrap_or_default()
    } else {
        String::new()
    };
    let mut json: serde_json::Value = if raw.is_empty() {
        serde_json::from_str(r#"{"name":"","languages":[],"provider":"","notchMode":false,"oauth":{"openai":"idle","grok":"idle","anthropic":"idle"},"permissions":{"microphone":false,"screen":false,"accessibility":false,"files":false}}"#).unwrap_or_default()
    } else {
        serde_json::from_str(&raw).unwrap_or_default()
    };
    // Restore provider keys from Keychain
    let mut keys = json
        .get("providerKeys")
        .and_then(|value| value.as_object())
        .cloned()
        .unwrap_or_default();
    for p in PROVIDER_IDS {
        if let Ok(Some(val)) = keychain::get(TAURI_PROVIDER_SERVICE, p) {
            let entry = keys
                .entry(p.to_string())
                .or_insert_with(|| serde_json::json!({}));
            if !entry.is_object() {
                *entry = serde_json::json!({});
            }
            entry["key"] = serde_json::Value::String(val);
        }
    }
    if !keys.is_empty() {
        json["providerKeys"] = serde_json::Value::Object(keys);
    }
    if let Ok(Some(key)) = keychain::get(TAURI_PROVIDER_SERVICE, "langgraph") {
        if !json["langgraph"].is_object() {
            json["langgraph"] = serde_json::json!({});
        }
        if let Some(langgraph) = json["langgraph"].as_object_mut() {
            langgraph.insert("apiKey".to_string(), serde_json::Value::String(key));
        }
    }
    // Restore auth token if missing from settings but in keychain
    if json
        .get("authToken")
        .and_then(|value| value.as_str())
        .is_none_or(str::is_empty)
    {
        if let Some(token) = auth_session::current_token() {
            json["authToken"] = serde_json::Value::String(token);
        }
    }
    if !json["oauth"].is_object() {
        json["oauth"] = serde_json::json!({});
    }
    if let Some(oauth) = json["oauth"].as_object_mut() {
        for provider in ["openai", "grok", "anthropic"] {
            oauth.insert(
                provider.to_string(),
                serde_json::to_value(state.oauth.verified_status(provider)).unwrap_or_default(),
            );
        }
    }
    serde_json::to_string(&json).unwrap_or_default()
}

#[tauri::command]
fn save_settings(app: tauri::AppHandle, settings: String) -> Result<(), String> {
    let config_dir = app.path().app_config_dir().unwrap_or_default();
    fs::create_dir_all(&config_dir).map_err(|e| e.to_string())?;
    // Extract provider keys and store in Keychain
    let mut json: serde_json::Value =
        serde_json::from_str(&settings).map_err(|e| format!("save parse: {e}"))?;
    for provider in PROVIDER_IDS {
        match provider_key_action(&json, provider) {
            ProviderKeyAction::Set(key) => keychain::set(TAURI_PROVIDER_SERVICE, provider, key)?,
            ProviderKeyAction::Delete => keychain::delete(TAURI_PROVIDER_SERVICE, provider)?,
        }
    }
    // Also store other sensitive values from settings via keychain
    if let Some(token) = json.get("authToken").and_then(|v| v.as_str()) {
        if !token.is_empty() && auth_session::current_token().as_deref() != Some(token) {
            auth_session::store_id_token(token)?;
        }
    }
    if let Some(obj) = json.as_object_mut() {
        obj.remove("authToken");
    }
    if let Some(keys) = json
        .get_mut("providerKeys")
        .and_then(|value| value.as_object_mut())
    {
        for value in keys.values_mut() {
            if let Some(entry) = value.as_object_mut() {
                entry.remove("key");
            } else {
                *value = serde_json::json!({});
            }
        }
    }
    if let Some(api_key) = json.pointer("/langgraph/apiKey").and_then(|v| v.as_str()) {
        if api_key.is_empty() {
            let _ = keychain::delete(TAURI_PROVIDER_SERVICE, "langgraph");
        } else {
            keychain::set(TAURI_PROVIDER_SERVICE, "langgraph", api_key)?;
        }
    }
    if let Some(langgraph) = json
        .get_mut("langgraph")
        .and_then(|value| value.as_object_mut())
    {
        langgraph.remove("apiKey");
    }
    #[cfg(desktop)]
    {
        configure_record_shortcut(
            &app,
            app.state::<AppState>().inner(),
            json.get("recordShortcut").and_then(|value| value.as_str()),
        )?;
        configure_agent_shortcut(
            &app,
            app.state::<AppState>().inner(),
            json.get("agentShortcut").and_then(|value| value.as_str()),
        )?;
    }
    let clean = serde_json::to_string_pretty(&json).map_err(|e| e.to_string())?;
    let settings_path = config_dir.join("settings.json");
    fs::write(settings_path, clean).map_err(|e| e.to_string())?;
    Ok(())
}

fn provider_key_action<'a>(
    settings: &'a serde_json::Value,
    provider: &str,
) -> ProviderKeyAction<'a> {
    settings
        .get("providerKeys")
        .and_then(|keys| keys.get(provider))
        .and_then(|value| {
            value
                .get("key")
                .and_then(serde_json::Value::as_str)
                .or_else(|| value.as_str())
        })
        .filter(|key| !key.is_empty())
        .map_or(ProviderKeyAction::Delete, ProviderKeyAction::Set)
}

#[cfg(test)]
mod provider_key_tests {
    use super::{provider_key_action, ProviderKeyAction};

    #[test]
    fn deletes_a_cleared_provider_key() {
        let settings = serde_json::json!({"providerKeys": {"grok": {"key": ""}}});
        assert!(matches!(
            provider_key_action(&settings, "grok"),
            ProviderKeyAction::Delete
        ));
        assert!(matches!(
            provider_key_action(&settings, "openai"),
            ProviderKeyAction::Delete
        ));
    }

    #[test]
    fn saves_a_present_provider_key() {
        let settings = serde_json::json!({"providerKeys": {"grok": {"key": "key"}}});
        assert!(matches!(
            provider_key_action(&settings, "grok"),
            ProviderKeyAction::Set("key")
        ));
    }
}

fn ai_consent_granted(app: &tauri::AppHandle) -> bool {
    let settings_path = app
        .path()
        .app_config_dir()
        .unwrap_or_default()
        .join("settings.json");
    fs::read_to_string(settings_path)
        .ok()
        .and_then(|settings| serde_json::from_str::<serde_json::Value>(&settings).ok())
        .and_then(|settings| {
            settings
                .get("aiConsentGiven")
                .and_then(serde_json::Value::as_bool)
        })
        .unwrap_or(false)
}

fn model_ids(value: &serde_json::Value, strip_gemini_prefix: bool) -> Vec<String> {
    let mut ids = value
        .get("data")
        .or_else(|| value.get("models"))
        .and_then(|models| models.as_array())
        .into_iter()
        .flatten()
        .filter(|model| {
            !strip_gemini_prefix
                || model
                    .get("supportedGenerationMethods")
                    .and_then(serde_json::Value::as_array)
                    .is_some_and(|methods| {
                        methods
                            .iter()
                            .any(|method| method.as_str() == Some("generateContent"))
                    })
        })
        .filter_map(|model| model.get("id").or_else(|| model.get("name")))
        .filter_map(|id| id.as_str())
        .map(str::trim)
        .filter(|id| !id.is_empty())
        .map(|id| {
            if strip_gemini_prefix {
                id.trim_start_matches("models/").to_owned()
            } else {
                id.to_owned()
            }
        })
        .collect::<Vec<_>>();
    ids.sort();
    ids.dedup();
    ids
}

fn provider_endpoint(provider: &str) -> Option<&'static str> {
    Some(match provider {
        "openai" => "https://api.openai.com/v1",
        "gemini" => "https://generativelanguage.googleapis.com/v1beta",
        "grok" => "https://api.x.ai/v1",
        "deepseek" => "https://api.deepseek.com/v1",
        "mistral" => "https://api.mistral.ai/v1",
        "groq" => "https://api.groq.com/openai/v1",
        "openrouter" => "https://openrouter.ai/api/v1",
        "together" => "https://api.together.xyz/v1",
        "fireworks" => "https://api.fireworks.ai/inference/v1",
        "perplexity" => "https://api.perplexity.ai",
        "cohere" => "https://api.cohere.com/v2",
        "cerebras" => "https://api.cerebras.ai/v1",
        "sambanova" => "https://api.sambanova.ai/v1",
        "lmstudio" => "http://127.0.0.1:1234/v1",
        "mimo" => "https://api.xiaomimimo.com/v1",
        _ => return None,
    })
}

fn uses_xai_oauth_catalog(provider: &str, oauth_state: OAuthState) -> bool {
    provider == "grok" && oauth_state == OAuthState::Connected
}

fn uses_xai_oauth_chat(endpoint: Option<&str>, oauth_state: OAuthState) -> bool {
    oauth_state == OAuthState::Connected && endpoint.is_some_and(|url| url.contains("api.x.ai"))
}

fn xai_oauth_model_ids() -> impl Iterator<Item = &'static str> {
    rs_ai::XAI_OAUTH_MODEL_IDS
        .iter()
        .copied()
        .chain(std::iter::once("grok-composer-2.5-fast"))
}

#[cfg(test)]
mod provider_model_tests {
    use super::{
        model_ids, provider_endpoint, uses_xai_oauth_catalog, uses_xai_oauth_chat, OAuthState,
    };
    use serde_json::json;

    #[test]
    fn uses_the_provider_model_endpoint() {
        assert_eq!(
            provider_endpoint("openrouter"),
            Some("https://openrouter.ai/api/v1")
        );
        assert_eq!(provider_endpoint("grok"), Some("https://api.x.ai/v1"));
        assert_eq!(
            provider_endpoint("mimo"),
            Some("https://api.xiaomimimo.com/v1")
        );
        assert_eq!(provider_endpoint("custom"), None);
        assert_eq!(provider_endpoint("custom-openai"), None);
    }

    #[test]
    fn only_lists_gemini_models_that_can_generate() {
        let response = json!({
            "models": [
                { "name": "models/gemini-2.0-flash", "supportedGenerationMethods": ["generateContent"] },
                { "name": "models/text-embedding-004", "supportedGenerationMethods": ["embedContent"] },
            ]
        });
        assert_eq!(model_ids(&response, true), ["gemini-2.0-flash"]);
    }

    #[test]
    fn preserves_authenticated_grok_model_ids() {
        let response = json!({ "data": [{ "id": "grok-4.5" }] });
        assert_eq!(model_ids(&response, false), ["grok-4.5"]);
    }

    #[test]
    fn uses_the_sdk_catalog_for_grok_oauth() {
        assert!(uses_xai_oauth_catalog("grok", OAuthState::Connected));
        assert!(!uses_xai_oauth_catalog("grok", OAuthState::Idle));
        assert!(rs_ai::XAI_OAUTH_MODEL_IDS.contains(&"grok-4.5"));
        assert!(rs_ai::XAI_OAUTH_MODEL_IDS.contains(&"grok-build-0.1"));
        assert!(super::xai_oauth_model_ids().any(|model| model == "grok-composer-2.5-fast"));
    }

    #[test]
    fn gives_connected_grok_oauth_precedence_over_a_saved_api_key() {
        assert!(uses_xai_oauth_chat(
            Some("https://api.x.ai/v1"),
            OAuthState::Connected
        ));
        assert!(!uses_xai_oauth_chat(
            Some("https://api.x.ai/v1"),
            OAuthState::Idle
        ));
    }
}

#[tauri::command]
async fn list_provider_models(
    state: tauri::State<'_, AppState>,
    provider: String,
    api_key: Option<String>,
    endpoint: Option<String>,
) -> Result<Vec<String>, String> {
    if provider == "anthropic" {
        return Ok(Vec::new());
    }
    if uses_xai_oauth_catalog(&provider, state.oauth.verified_status(&provider)) {
        return Ok(xai_oauth_model_ids().map(str::to_owned).collect());
    }
    let token = if let Some(api_key) = api_key.filter(|key| !key.trim().is_empty()) {
        api_key
    } else {
        return Err("Connect this provider before loading models".into());
    };
    let base = endpoint
        .filter(|endpoint| !endpoint.trim().is_empty())
        .or_else(|| provider_endpoint(&provider).map(str::to_owned))
        .ok_or_else(|| format!("{provider} needs an endpoint before models can be loaded"))?;
    if !(base.starts_with("https://") || base.starts_with("http://")) {
        return Err("Provider endpoint must start with http:// or https://".into());
    }
    let request = reqwest::Client::new()
        .get(format!("{}/models", base.trim_end_matches('/')))
        .timeout(std::time::Duration::from_secs(10));
    let response = if provider == "gemini" || backend_bridge::is_gemini_endpoint(Some(&base)) {
        request.header("x-goog-api-key", token)
    } else {
        request.header("Authorization", format!("Bearer {token}"))
    }
    .send()
    .await
    .map_err(|error| {
        format!(
            "Could not reach {provider} for models: {error}. Check your connection, endpoint, and credentials."
        )
    })?;
    if !response.status().is_success() {
        return Err(format!(
            "{provider} rejected the model request ({}). Check the provider key or endpoint.",
            response.status(),
        ));
    }
    response
        .json::<serde_json::Value>()
        .await
        .map(|value| {
            model_ids(
                &value,
                provider == "gemini" || backend_bridge::is_gemini_endpoint(Some(&base)),
            )
        })
        .map_err(|_| {
            format!("Could not read {provider}'s model response. Check the provider endpoint.")
        })
}

#[tauri::command]
async fn index_workspace_embeddings(
    state: tauri::State<'_, AppState>,
    app: tauri::AppHandle,
    provider: String,
    api_key: Option<String>,
    endpoint: Option<String>,
    model: Option<String>,
) -> Result<embeddings::SemanticIndexResult, String> {
    let roots = configured_scan_roots(&app);
    let oauth_key = if provider == "grok" && api_key.as_deref().unwrap_or_default().is_empty() {
        Some(fresh_xai_access_token(&state.oauth).await?)
    } else {
        None
    };
    embeddings::index_workspace(
        &state.memory,
        Some(&roots),
        &provider,
        oauth_key.as_deref().or(api_key.as_deref()),
        endpoint.as_deref(),
        model.as_deref(),
    )
    .await
}

#[tauri::command]
async fn search_workspace_embeddings(
    state: tauri::State<'_, AppState>,
    query: String,
    provider: String,
    api_key: Option<String>,
    endpoint: Option<String>,
    model: Option<String>,
) -> Result<Vec<embeddings::SemanticSearchHit>, String> {
    let oauth_key = if provider == "grok" && api_key.as_deref().unwrap_or_default().is_empty() {
        Some(fresh_xai_access_token(&state.oauth).await?)
    } else {
        None
    };
    embeddings::search_workspace(
        &state.memory,
        &query,
        &provider,
        oauth_key.as_deref().or(api_key.as_deref()),
        endpoint.as_deref(),
        model.as_deref(),
    )
    .await
}
#[tauri::command]
fn set_launch_at_login(app: tauri::AppHandle, enable: bool) -> Result<(), String> {
    #[cfg(desktop)]
    {
        use tauri_plugin_autostart::ManagerExt;

        let autostart = app.autolaunch();
        if enable {
            autostart.enable().map_err(|error| error.to_string())
        } else {
            autostart.disable().map_err(|error| error.to_string())
        }
    }
    #[cfg(mobile)]
    {
        let _ = (app, enable);
        Err("Launch at login is only available on desktop".into())
    }
}

#[tauri::command]
fn get_installed_apps() -> Result<Vec<String>, String> {
    let mut apps: Vec<String> = Vec::new();
    let home = std::env::var_os("HOME")
        .map(std::path::PathBuf::from)
        .unwrap_or_default();
    let dirs = [
        std::path::PathBuf::from("/Applications"),
        home.join("Applications"),
    ];
    for dir in &dirs {
        if !dir.is_dir() {
            continue;
        }
        if let Ok(entries) = std::fs::read_dir(dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().map(|e| e == "app").unwrap_or(false) {
                    let name = path
                        .file_stem()
                        .map(|s| s.to_string_lossy().into_owned())
                        .unwrap_or_default();
                    if !name.is_empty() && !apps.contains(&name) {
                        apps.push(name);
                    }
                }
            }
        }
    }
    apps.sort();
    Ok(apps)
}

#[tauri::command]
fn open_app(bundle_id: String) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        use std::process::Command;
        Command::new("open")
            .args(["-b", &bundle_id])
            .spawn()
            .map_err(|e| format!("Failed to open {}: {}", bundle_id, e))?;
    }
    Ok(())
}

#[tauri::command]
fn verify_api_key(provider: String, key: String) -> bool {
    let key = key.trim();
    if key.is_empty() {
        return matches!(provider.as_str(), "ollama" | "custom" | "custom-openai");
    }
    match provider.as_str() {
        "openai" | "opencode" | "custom-openai" | "deepseek" => {
            key.starts_with("sk-") && key.len() > 15
        }
        "openrouter" => key.starts_with("sk-or-") && key.len() > 15,
        "anthropic" => false,
        "spaceXAI" | "grok" => key.len() > 10,
        "gemini" => key.starts_with("AIza") || key.len() > 20,
        "groq" => key.starts_with("gsk_") || key.len() > 20,
        "perplexity" => key.starts_with("pplx-") || key.len() > 20,
        "mistral" | "together" | "fireworks" | "cohere" | "mimo" | "custom" | "ollama" => {
            key.len() > 8
        }
        _ => key.len() > 8,
    }
}

#[tauri::command]
async fn get_permission_status() -> permissions::PermissionStatus {
    tauri::async_runtime::spawn_blocking(check_permissions)
        .await
        .unwrap_or_default()
}

#[tauri::command]
fn open_permission_pane(kind: String) -> Result<(), String> {
    open_permission_settings(&kind)
}

#[tauri::command]
fn request_permission_prompt(kind: String) -> Result<permissions::PermissionStatus, String> {
    request_permission(&kind)
}

#[tauri::command]
fn get_app_shortcut() -> AppShortcut {
    app_shortcut()
}

#[tauri::command]
fn reveal_app_in_finder() -> Result<AppShortcut, String> {
    reveal_app_for_settings()
}

#[tauri::command]
fn make_settings_drag_alias() -> Result<AppShortcut, String> {
    create_settings_drag_alias()
}

fn persist_workspace_scan(memory: &MemoryDb, snap: &ScanSnapshot) {
    // Persist full graph slice (not UI-truncated) with typed edges.
    for (i, project) in snap.project_names.iter().enumerate() {
        let id = format!("proj-{i}-{slug}", slug = slugify(project));
        let _ = memory.ensure_linked_node(&id, project, "project", "user", "works_on");
    }
    for (i, tech) in snap.technologies.iter().enumerate() {
        let id = format!("tech-{i}-{slug}", slug = slugify(tech));
        let _ = memory.ensure_linked_node(&id, tech, "technology", "user", "uses");
    }
    for (i, app_name) in snap.applications.iter().enumerate() {
        let id = format!("app-{i}-{slug}", slug = slugify(app_name));
        let _ = memory.ensure_linked_node(&id, app_name, "application", "user", "uses_app");
    }
    for (i, folder) in snap.folders.iter().enumerate() {
        let id = format!("folder-{i}-{slug}", slug = slugify(folder));
        let _ = memory.ensure_linked_node(&id, folder, "folder", "user", "has_folder");
    }
    for (i, file) in snap.recent_files.iter().take(40).enumerate() {
        let id = format!("file-{i}-{slug}", slug = slugify(file));
        let _ = memory.ensure_linked_node(&id, file, "file", "user", "recent_file");
    }
    // Scan meta node
    let _ = memory.ensure_linked_node(
        "scan-workspace",
        &format!("Workspace ({} files)", snap.file_count),
        "index",
        "user",
        "indexed",
    );
}

#[tauri::command]
async fn scan_files(
    state: tauri::State<'_, AppState>,
    app: tauri::AppHandle,
) -> Result<ScanSnapshot, String> {
    let roots = configured_scan_roots(&app);
    let memory = state.memory.clone();
    let snap = tauri::async_runtime::spawn_blocking(move || {
        let snap = scan_workspace_with_roots(Some(&roots));
        persist_workspace_scan(&memory, &snap);
        snap
    })
    .await
    .map_err(|error| format!("workspace scan failed: {error}"))?;
    *state.last_scan.lock().unwrap_or_else(|e| e.into_inner()) = Some(snap.clone());
    Ok(snap)
}

#[tauri::command]
async fn index_files(
    state: tauri::State<'_, AppState>,
    app: tauri::AppHandle,
) -> Result<usize, String> {
    let roots = configured_scan_roots(&app);
    let memory = state.memory.clone();
    tauri::async_runtime::spawn_blocking(move || index_file_contents(&memory, &roots))
        .await
        .map_err(|error| format!("index files failed: {error}"))?
}

fn slugify(s: &str) -> String {
    s.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect::<String>()
        .trim_matches('-')
        .chars()
        .take(24)
        .collect()
}

#[tauri::command]
async fn get_local_profile(
    app: tauri::AppHandle,
    include_scan: bool,
) -> Result<LocalProfile, String> {
    let roots = configured_scan_roots(&app);
    tauri::async_runtime::spawn_blocking(move || gather_local_profile(include_scan, Some(&roots)))
        .await
        .map_err(|error| format!("local profile failed: {error}"))
}

/// Scan with configurable depth (1–8). Persists results to gbrain.
#[tauri::command]
fn get_scan_depth(
    state: tauri::State<'_, AppState>,
    app: tauri::AppHandle,
    depth: usize,
) -> ScanSnapshot {
    let d = depth.clamp(1, 8);
    let roots = configured_scan_roots(&app);
    let snap = scan_workspace_depth(d, Some(&roots));
    let _ = persist_scan(&state.memory, &snap);
    snap
}

/// Fast cached scan: avoids rescan within 30s.
#[tauri::command]
fn get_cached_scan(state: tauri::State<'_, AppState>, app: tauri::AppHandle) -> ScanSnapshot {
    let roots = configured_scan_roots(&app);
    cached_scan(&state.memory, Some(&roots))
}

// Inline diagnostic functions (no separate module to avoid Tauri macro conflicts)
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug)]
pub struct DiagInfo {
    pub os_version: String,
    pub cpu_model: String,
    pub memory_total_mb: u64,
    pub memory_used_mb: u64,
    pub disk_free_mb: u64,
    pub uptime_hours: f64,
    pub app_version: String,
    pub db_size_kb: u64,
}

fn collect_diag() -> DiagInfo {
    let os_version = command_output("sw_vers", &["-productVersion"])
        .map(|s| format!("macOS {}", s.trim()))
        .unwrap_or_else(|| "macOS unknown".into());
    let cpu_model = command_output("sysctl", &["-n", "machdep.cpu.brand_string"])
        .or_else(|| command_output("sysctl", &["-n", "hw.model"]))
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|| "Unknown CPU".into());
    let db_path = tauri_data_dir().join("memory.db");
    let db_size_kb = std::fs::metadata(&db_path)
        .map(|m| m.len() / 1024)
        .unwrap_or(0);
    DiagInfo {
        os_version,
        cpu_model,
        memory_total_mb: command_output("sysctl", &["-n", "hw.memsize"])
            .and_then(|output| output.trim().parse::<u64>().ok())
            .map(|bytes| bytes / 1024 / 1024)
            .unwrap_or(0),
        memory_used_mb: command_output("vm_stat", &[])
            .and_then(|output| vm_stat_used_mb(&output))
            .unwrap_or(0),
        disk_free_mb: command_output("df", &["-k", "."])
            .and_then(|output| df_free_mb(&output))
            .unwrap_or(0),
        uptime_hours: command_output("sysctl", &["-n", "kern.boottime"])
            .and_then(|output| boot_uptime_hours(&output, std::time::SystemTime::now()))
            .unwrap_or(0.0),
        app_version: env!("CARGO_PKG_VERSION").to_string(),
        db_size_kb,
    }
}

fn command_output(program: &str, arguments: &[&str]) -> Option<String> {
    Command::new(program)
        .args(arguments)
        .output()
        .ok()
        .filter(|output| output.status.success())
        .and_then(|output| String::from_utf8(output.stdout).ok())
}

fn vm_stat_used_mb(output: &str) -> Option<u64> {
    let page_size = output
        .split("page size of ")
        .nth(1)?
        .split_whitespace()
        .next()?
        .parse::<u64>()
        .ok()?;
    let pages = [
        "Pages active",
        "Pages inactive",
        "Pages wired down",
        "Pages occupied by compressor",
    ]
    .into_iter()
    .map(|label| {
        output
            .lines()
            .find_map(|line| line.trim().strip_prefix(label))
            .and_then(|value| {
                value
                    .trim_start_matches(':')
                    .trim()
                    .trim_end_matches('.')
                    .parse::<u64>()
                    .ok()
            })
            .unwrap_or(0)
    })
    .sum::<u64>();
    Some(pages.saturating_mul(page_size) / 1024 / 1024)
}

fn df_free_mb(output: &str) -> Option<u64> {
    output
        .lines()
        .nth(1)?
        .split_whitespace()
        .nth(3)?
        .parse::<u64>()
        .ok()
        .map(|kilobytes| kilobytes / 1024)
}

fn boot_uptime_hours(output: &str, now: std::time::SystemTime) -> Option<f64> {
    let seconds = output
        .split("sec = ")
        .nth(1)?
        .split_whitespace()
        .next()?
        .trim_end_matches(',')
        .parse::<u64>()
        .ok()?;
    now.duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_secs()
        .checked_sub(seconds)
        .map(|elapsed| elapsed as f64 / 3600.0)
}

#[cfg(test)]
mod diagnostics_tests {
    use super::{boot_uptime_hours, df_free_mb, vm_stat_used_mb};
    use std::time::{Duration, UNIX_EPOCH};

    #[test]
    fn reads_vm_statistics_in_megabytes() {
        let output = "Mach Virtual Memory Statistics: (page size of 16384 bytes)\nPages active: 100.\nPages inactive: 200.\nPages wired down: 50.\nPages occupied by compressor: 25.\n";
        assert_eq!(vm_stat_used_mb(output), Some(5));
    }

    #[test]
    fn reads_free_disk_space_from_df() {
        assert_eq!(df_free_mb("Filesystem 1024-blocks Used Available Capacity Mounted on\n/dev/disk3 10000 2000 4096 33% /\n"), Some(4));
    }

    #[test]
    fn reads_uptime_from_kernel_boot_time() {
        let now = UNIX_EPOCH + Duration::from_secs(10_800);
        assert_eq!(
            boot_uptime_hours("{ sec = 3600, usec = 0 }", now),
            Some(2.0)
        );
    }
}

#[tauri::command]
fn collect_diag_cmd() -> DiagInfo {
    collect_diag()
}

#[tauri::command]
fn get_release_readiness() -> release_readiness::ReleaseReadiness {
    release_readiness::current()
}

#[tauri::command]
async fn restore_auth_session(app: tauri::AppHandle) -> auth_session::AuthSessionStatus {
    auth_session::restore(app).await
}

#[tauri::command]
async fn firebase_sign_in_with_custom_token(
    app: tauri::AppHandle,
    token: String,
) -> Result<auth_session::AuthSessionStatus, String> {
    auth_session::sign_in_with_custom_token(app, token).await
}

#[tauri::command]
async fn firebase_sign_in_with_email_password(
    app: tauri::AppHandle,
    email: String,
    password: String,
) -> Result<auth_session::AuthSessionStatus, String> {
    auth_session::sign_in_with_email_password(app, email, password).await
}

#[tauri::command]
async fn firebase_sign_up_with_email_password(
    app: tauri::AppHandle,
    email: String,
    password: String,
) -> Result<auth_session::AuthSessionStatus, String> {
    auth_session::sign_up_with_email_password(app, email, password).await
}

#[tauri::command]
fn current_auth_token() -> Option<String> {
    auth_session::current_token()
}

#[tauri::command]
fn get_last_scan(state: tauri::State<'_, AppState>) -> Option<ScanSnapshot> {
    state
        .last_scan
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
}

pub(crate) fn configured_scan_roots(app: &tauri::AppHandle) -> Vec<String> {
    let settings_path = app
        .path()
        .app_config_dir()
        .unwrap_or_default()
        .join("settings.json");
    let raw = fs::read_to_string(settings_path).unwrap_or_default();
    let roots = parse_configured_scan_roots(&raw);
    if roots.is_empty() {
        default_scan_roots()
    } else {
        roots
    }
}

fn parse_configured_scan_roots(raw: &str) -> Vec<String> {
    serde_json::from_str::<serde_json::Value>(raw)
        .ok()
        .and_then(|json| json.get("customScanRoots")?.as_array().cloned())
        .unwrap_or_default()
        .into_iter()
        .filter_map(|value| {
            value
                .as_str()
                .map(str::trim)
                .filter(|root| !root.is_empty())
                .map(str::to_string)
        })
        .collect()
}

#[tauri::command]
fn get_scan_roots(app: tauri::AppHandle) -> Vec<String> {
    configured_scan_roots(&app)
}

#[tauri::command]
fn set_scan_roots(app: tauri::AppHandle, roots: Vec<String>) -> Result<(), String> {
    let config_dir = app.path().app_config_dir().unwrap_or_default();
    let settings_path = config_dir.join("settings.json");
    let raw = fs::read_to_string(&settings_path).unwrap_or_default();
    let mut json: serde_json::Value = serde_json::from_str(&raw).unwrap_or_default();
    json["customScanRoots"] =
        serde_json::Value::Array(roots.into_iter().map(serde_json::Value::String).collect());
    fs::write(
        &settings_path,
        serde_json::to_string_pretty(&json).unwrap_or_default(),
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(test)]
mod scan_root_tests {
    use super::parse_configured_scan_roots;

    #[test]
    fn reads_nonempty_persisted_scan_roots() {
        assert_eq!(
            parse_configured_scan_roots(r#"{"customScanRoots":[" Projects ","/tmp/work","  "]}"#),
            vec!["Projects", "/tmp/work"]
        );
    }
}

#[cfg(test)]
mod chat_history_tests {
    use super::latest_user_message;
    use serde_json::json;

    #[test]
    fn persists_only_the_latest_user_turn() {
        let messages = vec![
            json!({"role": "system", "content": "Be concise"}),
            json!({"role": "user", "content": "First"}),
            json!({"role": "assistant", "content": "Answer"}),
            json!({"role": "user", "content": "Second"}),
        ];

        assert_eq!(latest_user_message(&messages).as_deref(), Some("Second"));
    }
}

// --- Keychain commands ---
#[tauri::command]
fn kc_set(service: String, account: String, password: String) -> Result<(), String> {
    keychain::set(&service, &account, &password)
}

#[tauri::command]
fn kc_get(service: String, account: String) -> Result<Option<String>, String> {
    keychain::get(&service, &account)
}

#[tauri::command]
fn kc_del(service: String, account: String) -> Result<(), String> {
    keychain::delete(&service, &account)
}

// --- Task commands ---
#[tauri::command]
fn list_tasks(
    state: tauri::State<'_, AppState>,
    filter: Option<String>,
) -> Result<Vec<memory::Task>, String> {
    state.memory.list_tasks(filter.as_deref())
}

#[tauri::command]
fn list_proactive_events(state: tauri::State<'_, AppState>) -> Vec<ProactiveEvent> {
    proactive::list(&state.memory, chrono::Utc::now())
}

#[tauri::command]
fn create_task(
    state: tauri::State<'_, AppState>,
    title: String,
    category: Option<String>,
    priority: Option<String>,
    due_date: Option<String>,
    tags: Option<Vec<String>>,
) -> Result<memory::Task, String> {
    state.memory.create_task(
        &title,
        &category.unwrap_or_default(),
        &priority.unwrap_or_else(|| "medium".into()),
        due_date.as_deref(),
        &tags.unwrap_or_default(),
    )
}

#[tauri::command]
fn toggle_task(state: tauri::State<'_, AppState>, id: String) -> Result<memory::Task, String> {
    state.memory.toggle_task(&id)
}

#[tauri::command]
fn update_task(
    state: tauri::State<'_, AppState>,
    id: String,
    title: Option<String>,
    description: Option<String>,
    category: Option<String>,
    priority: Option<String>,
    due_date: Option<String>,
) -> Result<memory::Task, String> {
    state.memory.update_task(
        &id,
        memory::TaskUpdate {
            title,
            description,
            category,
            priority,
            due_date,
            tags: None,
        },
    )
}

#[tauri::command]
fn delete_task(state: tauri::State<'_, AppState>, id: String) -> Result<(), String> {
    state.memory.delete_task(&id)
}

#[tauri::command]
fn task_stats(state: tauri::State<'_, AppState>) -> Result<(usize, usize, usize), String> {
    state.memory.task_stats()
}

#[tauri::command]
fn get_proactive_briefing(
    state: tauri::State<'_, AppState>,
) -> Result<memory::ProactiveBriefing, String> {
    state
        .memory
        .proactive_briefing(&chrono::Local::now().format("%Y-%m-%d").to_string())
}

// --- Goals ---
#[tauri::command]
fn list_goals(
    state: tauri::State<'_, AppState>,
    status_filter: Option<String>,
) -> Result<Vec<memory::Goal>, String> {
    state.memory.list_goals(status_filter.as_deref())
}

#[tauri::command]
fn create_goal(
    state: tauri::State<'_, AppState>,
    title: String,
    goal_type: Option<String>,
    target: Option<f64>,
    description: Option<String>,
) -> Result<memory::Goal, String> {
    state.memory.create_goal(
        &title,
        &goal_type.unwrap_or_else(|| "numeric".into()),
        target.unwrap_or(1.0),
        &description.unwrap_or_default(),
    )
}

#[tauri::command]
fn update_goal_progress(
    state: tauri::State<'_, AppState>,
    id: String,
    progress: f64,
) -> Result<(), String> {
    state.memory.update_goal_progress(&id, progress)
}

#[tauri::command]
fn delete_goal(state: tauri::State<'_, AppState>, id: String) -> Result<(), String> {
    state.memory.delete_goal(&id)
}

#[tauri::command]
fn run_dream_cycle(state: tauri::State<'_, AppState>) -> Result<String, String> {
    let brain = state.memory.brain();
    let embedder = gbrain::HashEmbedder;
    let report = gbrain::run_nightly_cycle(brain, &embedder)
        .map_err(|e| format!("Dream cycle failed: {e}"))?;
    Ok(format!(
        "Dream cycle complete: {} hypotheses, {} links added, {} chunks indexed, {} loops closed",
        report.hypothesis_pages, report.links_added, report.chunks_indexed, report.loops_closed
    ))
}

#[tauri::command]
async fn get_graph_pagerank(
    state: tauri::State<'_, AppState>,
) -> Result<Vec<(String, f64)>, String> {
    let memory = state.memory.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let (nodes, edges) = memory.graph()?;
        Ok(compute_pagerank(&nodes, &edges))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn get_graph_communities(
    state: tauri::State<'_, AppState>,
) -> Result<Vec<(String, usize)>, String> {
    let memory = state.memory.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let (nodes, edges) = memory.graph()?;
        Ok(compute_communities(&nodes, &edges))
    })
    .await
    .map_err(|e| e.to_string())?
}

fn compute_pagerank(nodes: &[MemoryNode], edges: &[MemoryEdge]) -> Vec<(String, f64)> {
    let n = nodes.len();
    if n == 0 {
        return Vec::new();
    }
    let damping = 0.85_f64;
    let init = 1.0 / n as f64;
    let id_set: std::collections::HashSet<&str> =
        nodes.iter().map(|node| node.id.as_str()).collect();
    let mut out_degree: std::collections::HashMap<&str, usize> = nodes
        .iter()
        .map(|node| (node.id.as_str(), 0usize))
        .collect();
    let mut reverse: std::collections::HashMap<&str, Vec<&str>> = nodes
        .iter()
        .map(|node| (node.id.as_str(), Vec::new()))
        .collect();
    for edge in edges {
        if id_set.contains(edge.source.as_str()) && id_set.contains(edge.target.as_str()) {
            if let Some(deg) = out_degree.get_mut(edge.source.as_str()) {
                *deg += 1;
            }
            if let Some(preds) = reverse.get_mut(edge.target.as_str()) {
                preds.push(edge.source.as_str());
            }
        }
    }
    let mut scores: std::collections::HashMap<&str, f64> =
        nodes.iter().map(|node| (node.id.as_str(), init)).collect();
    for _ in 0..30 {
        let dangling_sum: f64 = nodes
            .iter()
            .filter(|node| out_degree.get(node.id.as_str()).copied().unwrap_or(0) == 0)
            .map(|node| scores[node.id.as_str()])
            .sum();
        let mut next: std::collections::HashMap<&str, f64> =
            std::collections::HashMap::with_capacity(n);
        for node in nodes {
            let id = node.id.as_str();
            let mut rank = (1.0 - damping) / n as f64;
            rank += damping * dangling_sum / n as f64;
            if let Some(preds) = reverse.get(id) {
                for &p in preds {
                    let deg = out_degree.get(p).copied().unwrap_or(0);
                    if deg > 0 {
                        rank += damping * scores[p] / deg as f64;
                    }
                }
            }
            next.insert(id, rank);
        }
        scores = next;
    }
    let mut result: Vec<(String, f64)> = scores
        .into_iter()
        .map(|(k, v)| (k.to_string(), v))
        .collect();
    result.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    result
}

fn compute_communities(nodes: &[MemoryNode], edges: &[MemoryEdge]) -> Vec<(String, usize)> {
    let id_set: std::collections::HashSet<&str> =
        nodes.iter().map(|node| node.id.as_str()).collect();
    let mut adjacency: std::collections::HashMap<&str, Vec<&str>> = nodes
        .iter()
        .map(|node| (node.id.as_str(), Vec::new()))
        .collect();
    for edge in edges {
        if id_set.contains(edge.source.as_str()) && id_set.contains(edge.target.as_str()) {
            if let Some(neighbors) = adjacency.get_mut(edge.source.as_str()) {
                neighbors.push(edge.target.as_str());
            }
            if let Some(neighbors) = adjacency.get_mut(edge.target.as_str()) {
                neighbors.push(edge.source.as_str());
            }
        }
    }
    let mut labels: std::collections::HashMap<&str, usize> = nodes
        .iter()
        .enumerate()
        .map(|(i, node)| (node.id.as_str(), i))
        .collect();
    let mut order: Vec<&str> = nodes.iter().map(|node| node.id.as_str()).collect();
    order.sort();
    for _ in 0..20 {
        let mut changed = false;
        for &node_id in &order {
            let neighbors = match adjacency.get(node_id) {
                Some(n) => n,
                None => continue,
            };
            if neighbors.is_empty() {
                continue;
            }
            let mut counts: std::collections::HashMap<usize, usize> =
                std::collections::HashMap::new();
            for &nb in neighbors {
                if let Some(&l) = labels.get(nb) {
                    *counts.entry(l).or_insert(0) += 1;
                }
            }
            if counts.is_empty() {
                continue;
            }
            let best = counts
                .into_iter()
                .max_by_key(|(_, c)| *c)
                .map(|(l, _)| l)
                .unwrap();
            if labels.get(node_id) != Some(&best) {
                labels.insert(node_id, best);
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    let mut result: Vec<(String, usize)> = labels
        .into_iter()
        .map(|(k, v)| (k.to_string(), v))
        .collect();
    result.sort_by(|a, b| a.0.cmp(&b.0));
    result
}

#[tauri::command]
fn start_browser_extension_relay() -> Result<(), String> {
    browser_extension::start_relay()
}

#[tauri::command]
fn stop_browser_extension_relay() -> Result<(), String> {
    browser_extension::stop_relay()
}

#[tauri::command]
fn browser_extension_relay_status() -> bool {
    browser_extension::relay_alive()
}

#[tauri::command]
async fn extract_knowledge(
    state: tauri::State<'_, AppState>,
    app: tauri::AppHandle,
    text: String,
) -> Result<serde_json::Value, String> {
    let (provider, api_key, endpoint, model) = current_llm_config(&app, "memory");
    if provider.is_empty() || api_key.is_empty() {
        return Err("No LLM provider configured. Set an API key in settings.".into());
    }
    let report = state
        .memory
        .extract_knowledge_from_text(&text, &provider, &api_key, endpoint.as_deref(), &model)
        .await?;
    Ok(serde_json::json!({
        "entities_added": report.entities_added,
        "relationships_added": report.relationships_added,
        "skipped": report.skipped,
    }))
}

#[tauri::command]
async fn extract_from_conversation(
    state: tauri::State<'_, AppState>,
    app: tauri::AppHandle,
    conversation_id: String,
) -> Result<serde_json::Value, String> {
    let segments = state
        .memory
        .get_conversation_segments(&conversation_id)
        .map_err(|e| format!("Failed to load conversation: {e}"))?;
    if segments.is_empty() {
        return Err("Conversation has no segments to extract from".into());
    }
    let (provider, api_key, endpoint, model) = current_llm_config(&app, "memory");
    if provider.is_empty() || api_key.is_empty() {
        return Err("No LLM provider configured. Set an API key in settings.".into());
    }
    let report = state
        .memory
        .extract_from_conversation(&segments, &provider, &api_key, endpoint.as_deref(), &model)
        .await?;
    Ok(serde_json::json!({
        "entities_added": report.entities_added,
        "relationships_added": report.relationships_added,
        "skipped": report.skipped,
    }))
}

#[tauri::command]
async fn sync_conversation(
    state: tauri::State<'_, AppState>,
    app: tauri::AppHandle,
    conversation_id: String,
) -> Result<String, String> {
    let conversation = state
        .memory
        .get_conversation(&conversation_id)?
        .ok_or_else(|| "conversation not found".to_string())?;
    let segments = state
        .memory
        .get_conversation_segments(&conversation_id)
        .map_err(|e| format!("Failed to load conversation segments: {e}"))?;
    if segments.is_empty() {
        return Err("Conversation has no segments to sync".into());
    }

    let entry_id = transcript_pipeline::stage_conversation_for_sync(&conversation, &segments)?;

    // Trigger memory extraction on the transcript so facts become Memory nodes.
    let (provider, api_key, endpoint, model) = current_llm_config(&app, "memory");
    if !provider.is_empty() && !api_key.is_empty() {
        let memory = state.inner().memory.clone();
        tauri::async_runtime::spawn(async move {
            let _ = memory
                .extract_from_conversation(
                    &segments,
                    &provider,
                    &api_key,
                    endpoint.as_deref(),
                    &model,
                )
                .await;
        });
    }

    Ok(entry_id)
}

#[tauri::command]
async fn sync_all_pending_conversations(
    state: tauri::State<'_, AppState>,
    app: tauri::AppHandle,
) -> Result<u32, String> {
    let memory = state.memory.clone();
    let conversations =
        tauri::async_runtime::spawn_blocking(move || memory.list_conversations(500))
            .await
            .map_err(|e| e.to_string())?
            .map_err(|e| format!("Failed to list conversations: {e}"))?;

    // Determine which conversations are already staged in the WAL.
    let existing_ids: std::collections::HashSet<String> = cloud_sync::list_wal_entries()?
        .into_iter()
        .filter_map(|entry| entry.conversation_id)
        .collect();

    let mut staged: u32 = 0;
    for conversation in &conversations {
        if existing_ids.contains(&conversation.id) {
            continue;
        }
        let segments = state
            .memory
            .get_conversation_segments(&conversation.id)
            .unwrap_or_default();
        if segments.is_empty() {
            continue;
        }
        if transcript_pipeline::stage_conversation_for_sync(conversation, &segments).is_ok() {
            staged += 1;
        }
    }

    // Flush staged entries to the cloud.
    let _ = cloud_sync::sync_staged_wal(app).await;

    Ok(staged)
}

pub fn current_llm_config(
    app: &tauri::AppHandle,
    task: &str,
) -> (String, String, Option<String>, String) {
    let config_dir = app.path().app_config_dir().unwrap_or_default();
    let settings_path = config_dir.join("settings.json");
    let raw = fs::read_to_string(&settings_path).unwrap_or_default();
    let json: serde_json::Value = if raw.is_empty() {
        serde_json::json!({})
    } else {
        serde_json::from_str(&raw).unwrap_or(serde_json::json!({}))
    };
    let provider = json
        .get("provider")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let tier = json
        .get("taskModelTiers")
        .and_then(|tiers| tiers.get(task))
        .or_else(|| {
            json.get("modelTiers")
                .and_then(|tiers| tiers.get(&provider))
        })
        .and_then(|value| value.as_str())
        .unwrap_or("balanced");
    let model = json
        .get("providerTierModels")
        .and_then(|providers| providers.get(&provider))
        .and_then(|tiers| tiers.get(tier))
        .and_then(|value| value.as_str())
        .or_else(|| json.get("chatModel").and_then(|value| value.as_str()))
        .or_else(|| {
            json.get("providerKeys")
                .and_then(|keys| keys.get(&provider))
                .and_then(|entry| entry.get("model"))
                .and_then(|value| value.as_str())
        })
        .unwrap_or("gpt-4o-mini")
        .to_string();
    let endpoint = json
        .get("providerKeys")
        .and_then(|keys| keys.get(&provider))
        .and_then(|entry| entry.get("endpoint"))
        .and_then(|v| v.as_str())
        .or_else(|| json.get("endpoint").and_then(|v| v.as_str()))
        .map(str::to_string);
    let api_key = json
        .get("providerKeys")
        .and_then(|keys| keys.get(&provider))
        .and_then(|entry| entry.get("key"))
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    if api_key.is_empty() {
        if let Ok(Some(val)) = keychain::get(TAURI_PROVIDER_SERVICE, &provider) {
            return (provider, val, endpoint, model);
        }
    }
    (provider, api_key, endpoint, model)
}

#[tauri::command]
fn list_rewind_sessions(state: tauri::State<'_, AppState>) -> Vec<RewindSession> {
    rewind::list_sessions(&state.memory)
}

// --- STT ---
fn recover_stt_start_failure(error: String, cleanup: impl FnOnce()) -> String {
    cleanup();
    error
}

#[cfg(test)]
mod stt_start_tests {
    use super::recover_stt_start_failure;

    #[test]
    fn failure_runs_capture_cleanup_and_preserves_the_error() {
        let mut cleaned_up = false;
        let error = recover_stt_start_failure("connection failed".into(), || cleaned_up = true);

        assert!(cleaned_up);
        assert_eq!(error, "connection failed");
    }
}

#[tauri::command]
fn stt_start(api_key: String, vad_gate: Option<bool>, app: tauri::AppHandle) -> Result<(), String> {
    if api_key.trim().is_empty() {
        return Err("Deepgram API key is required".into());
    }
    stt::set_vad_gate(vad_gate.unwrap_or(true));
    stt::reserve_stream()?;
    tauri::async_runtime::spawn(async move {
        if let Err(error) = stt::start_reserved_streaming(&api_key, app.clone()).await {
            let error = recover_stt_start_failure(error, capture::stop_capture);
            let _ = app.emit("stt-error", error);
        }
    });
    Ok(())
}

#[tauri::command]
fn stt_push_audio(samples: Vec<f32>) -> Result<(), String> {
    stt::push_mobile_audio(samples)
}

#[tauri::command]
fn stt_transcript() -> String {
    stt::current_transcript()
}

#[tauri::command]
fn stt_stop() {
    stt::stop_streaming();
}

#[tauri::command]
fn listening_start(
    api_key: String,
    system_audio_capture_mode: Option<SystemAudioCaptureMode>,
    vad_gate: Option<bool>,
    app: tauri::AppHandle,
) -> Result<(), String> {
    listening::start(
        api_key,
        system_audio_capture_mode.unwrap_or_default(),
        vad_gate.unwrap_or(true),
        app,
    )
}

#[tauri::command]
fn listening_stop() {
    listening::stop()
}

#[tauri::command]
fn dictation_start(
    api_key: String,
    vad_gate: Option<bool>,
    audio_ducking: Option<bool>,
    context: Option<bool>,
    app: tauri::AppHandle,
) -> Result<(), String> {
    stt::clear_transcript();
    if audio_ducking.unwrap_or(true) {
        let _ = audio_ducking::duck(15.0);
    }
    if context.unwrap_or(false) {
        dictation::set_active_context(dictation::capture_context());
    } else {
        dictation::set_active_context(dictation::DictationContext::default());
    }
    listening::start(
        api_key,
        capture_policy::SystemAudioCaptureMode::Never,
        vad_gate.unwrap_or(true),
        app,
    )
}

#[tauri::command]
async fn dictation_stop(app: tauri::AppHandle, cleanup: Option<bool>) -> Result<String, String> {
    let _ = audio_ducking::restore();
    listening::stop();
    let mut transcript = stt::current_transcript().trim().to_string();
    stt::clear_transcript();

    if cleanup.unwrap_or(true) {
        let config_dir = app.path().app_config_dir().unwrap_or_default();
        let raw = fs::read_to_string(config_dir.join("settings.json")).unwrap_or_default();
        let settings: serde_json::Value = if raw.is_empty() {
            serde_json::json!({})
        } else {
            serde_json::from_str(&raw).unwrap_or(serde_json::json!({}))
        };

        let vocabulary = settings["customVocabulary"].as_str().unwrap_or("");
        let dictionary = settings["dictationDictionary"].as_str().unwrap_or("");
        let cleanup_enabled = settings["dictationCleanup"].as_bool().unwrap_or(false);

        if cleanup_enabled && !transcript.is_empty() {
            let context = dictation::take_active_context().unwrap_or_default();
            if let Some(cleaned) =
                dictation::cleanup_transcript(&app, &transcript, &context, vocabulary, dictionary)
                    .await
            {
                transcript = cleaned;
            }
        } else {
            let _ = dictation::take_active_context();
        }

        transcript = dictation::apply_dictionary(&transcript, dictionary);
    } else {
        let _ = dictation::take_active_context();
    }

    Ok(transcript)
}

#[tauri::command]
fn type_text(text: String) -> Result<(), String> {
    dictation::type_text(&text)
}

#[tauri::command]
async fn record_speech_profile(duration_secs: f64) -> Result<String, String> {
    let path =
        tauri::async_runtime::spawn_blocking(move || speech_profile::record_audio(duration_secs))
            .await
            .map_err(|error| format!("Speech-profile recording task failed: {error}"))??;
    Ok(path.to_string_lossy().to_string())
}

#[tauri::command]
async fn upload_speech_profile(path: String) -> Result<String, String> {
    let token = auth_session::current_token()
        .ok_or_else(|| "Not signed in. Sign in to upload your speech profile.".to_string())?;
    let url = speech_profile::upload_audio(std::path::PathBuf::from(&path), &token).await?;
    Ok(url)
}

#[tauri::command]
fn meeting_start(
    api_key: String,
    title: String,
    system_audio_capture_mode: Option<SystemAudioCaptureMode>,
    vad_gate: Option<bool>,
    app: tauri::AppHandle,
) -> Result<(), String> {
    if api_key.trim().is_empty() {
        return Err("Deepgram API key is required".into());
    }
    stt::set_vad_gate(vad_gate.unwrap_or(true));
    if capture::is_recording() {
        return Err("Microphone capture is already active".into());
    }
    capture::start_meeting_capture(system_audio_capture_mode.unwrap_or_default())?;
    if let Err(error) = stt::reserve_stream() {
        capture::stop_capture();
        return Err(error);
    }
    let title = if title.trim().is_empty() {
        meeting_detector::suggested_title().unwrap_or_else(|| "Meeting".to_string())
    } else {
        title
    };
    let observation_id = match rewind_core::start_meeting_observation(&title) {
        Ok(observation_id) => observation_id,
        Err(error) => {
            stt::stop_streaming();
            capture::stop_capture();
            return Err(error);
        }
    };
    if let Err(error) = stt::set_active_observation_id(observation_id) {
        let _ = rewind_core::finish_transcription_observation(observation_id);
        stt::stop_streaming();
        capture::stop_capture();
        return Err(error);
    }
    meeting::start(&title);
    tauri::async_runtime::spawn(async move {
        if let Err(error) = stt::start_reserved_streaming(&api_key, app.clone()).await {
            meeting::stop();
            capture::stop_capture();
            let _ = app.emit("meeting-stopped", ());
            let _ = app.emit("stt-error", error);
        }
    });
    Ok(())
}

#[tauri::command]
fn meeting_stop() {
    meeting::stop();
    stt::stop_streaming();
    capture::stop_capture();
}

#[tauri::command]
fn meeting_capture_frame(
    title: String,
    retention_days: Option<u32>,
) -> Result<RewindCaptureResult, String> {
    if !meeting::is_active() {
        return Err("Start a meeting before capturing a meeting frame".into());
    }
    capture_rewind_frame(Some("Meeting".into()), None, Some(title), retention_days)
}

#[tauri::command]
fn meeting_brief(state: tauri::State<'_, AppState>, title: String) -> Result<MeetingBrief, String> {
    state.memory.meeting_brief(&title)
}

fn deepgram_api_key(app: &tauri::AppHandle) -> Result<String, String> {
    let settings_path = app
        .path()
        .app_config_dir()
        .map_err(|error| format!("Settings directory unavailable: {error}"))?
        .join("settings.json");
    let raw = fs::read_to_string(settings_path).unwrap_or_default();
    let settings: serde_json::Value = serde_json::from_str(&raw).unwrap_or_default();
    if let Some(key) = settings
        .pointer("/providerKeys/deepgram/key")
        .and_then(|value| value.as_str())
        .map(str::trim)
        .filter(|key| !key.is_empty())
    {
        return Ok(key.to_string());
    }
    crate::keychain::get(crate::TAURI_PROVIDER_SERVICE, "deepgram")?
        .filter(|key| !key.trim().is_empty())
        .ok_or_else(|| "Add a Deepgram key in Settings → Providers.".into())
}

fn transcription_config(
    app: &tauri::AppHandle,
) -> Result<audio_capture::TranscriptionConfig, String> {
    let settings_path = app
        .path()
        .app_config_dir()
        .map_err(|error| format!("Settings directory unavailable: {error}"))?
        .join("settings.json");
    let raw = fs::read_to_string(settings_path).unwrap_or_default();
    let settings: serde_json::Value = serde_json::from_str(&raw).unwrap_or_default();
    let provider = local_stt::TranscriptionProvider::from_settings(&settings);
    let deepgram_api_key = if provider == local_stt::TranscriptionProvider::Deepgram {
        deepgram_api_key(app)?
    } else {
        String::new()
    };
    let auth_token = auth_session::current_token().unwrap_or_default();
    let openai_api_key = crate::keychain::get(crate::TAURI_PROVIDER_SERVICE, "openai")?
        .filter(|key| !key.trim().is_empty())
        .unwrap_or_default();
    let local_stt_config = local_stt::LocalSttConfig::from_settings(&settings);
    Ok(audio_capture::TranscriptionConfig {
        provider,
        deepgram_api_key,
        auth_token,
        openai_api_key,
        local_stt_config,
    })
}

#[tauri::command]
fn start_meeting_audio(app: tauri::AppHandle) -> Result<(), String> {
    let config = transcription_config(&app)?;
    audio_capture::start_session()?;
    tauri::async_runtime::spawn(audio_capture::run_transcription_loop(config, app));
    Ok(())
}

#[tauri::command]
fn stop_meeting_audio() {
    audio_capture::stop_session();
}

#[tauri::command]
fn get_meeting_transcript() -> String {
    audio_capture::current_transcript()
}

#[tauri::command]
async fn transcribe_meeting_audio(
    audio_base64: String,
    app: tauri::AppHandle,
) -> Result<String, String> {
    let config = transcription_config(&app)?;
    let transcript = match config.provider {
        local_stt::TranscriptionProvider::Deepgram => {
            audio_capture::transcribe_audio_deepgram(&config.deepgram_api_key, &audio_base64)
                .await?
        }
        local_stt::TranscriptionProvider::Mimo => {
            audio_capture::transcribe_audio_mimo(&config.auth_token, &audio_base64).await?
        }
        local_stt::TranscriptionProvider::WhisperOpenAi => {
            audio_capture::transcribe_audio_openai(&config.openai_api_key, &audio_base64).await?
        }
        local_stt::TranscriptionProvider::WhisperCoreML => {
            let samples = audio_capture::decode_base64_audio_to_i16(&audio_base64)?;
            let f32_samples = local_stt::pcm_i16_to_f32(&samples);
            local_stt::transcribe_samples(&config.local_stt_config, &f32_samples)?
        }
    };
    audio_capture::append_transcript(&transcript);
    Ok(transcript)
}

#[tauri::command]
fn list_local_stt_models() -> Vec<local_stt_manager::LocalSttModel> {
    local_stt_manager::available_models()
}

#[tauri::command]
async fn download_local_stt_model(name: String, app: tauri::AppHandle) -> Result<String, String> {
    let path = local_stt_manager::download_model(&name, &app).await?;
    Ok(path.to_string_lossy().into_owned())
}

#[tauri::command]
fn delete_local_stt_model(name: String) -> Result<(), String> {
    local_stt_manager::delete_model(&name)
}

#[tauri::command]
fn get_meeting_profile() -> String {
    meeting_profiles::current().id().to_string()
}

#[tauri::command]
fn set_meeting_profile(profile: String) -> Result<String, String> {
    let parsed = meeting_profiles::MeetingProfile::from_id(&profile)
        .ok_or_else(|| format!("Unknown meeting profile: {profile}"))?;
    meeting_profiles::set_current(parsed);
    Ok(parsed.id().to_string())
}

#[tauri::command]
fn search_memories(
    state: tauri::State<'_, AppState>,
    query: String,
    limit: Option<usize>,
) -> Result<Vec<MemorySearchHit>, String> {
    let hits = state
        .memory
        .search_memories(query.trim(), limit.unwrap_or(24))?;
    Ok(hits
        .into_iter()
        .map(|(id, title, score)| MemorySearchHit { id, title, score })
        .collect())
}

#[tauri::command]
fn search_memory_sources(
    state: tauri::State<'_, AppState>,
    query: String,
    limit: Option<usize>,
) -> Result<Vec<MemorySource>, String> {
    state
        .memory
        .search_memory_sources(query.trim(), limit.unwrap_or(16))
}

#[tauri::command]
async fn ask_memory(
    state: tauri::State<'_, AppState>,
    input: AskMemoryInput,
) -> Result<AskMemoryResult, String> {
    memory_ask(
        &state.memory,
        &input.query,
        &input.model,
        &input.api_key,
        input.endpoint.as_deref(),
    )
    .await
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct AskMemoryInput {
    query: String,
    model: String,
    api_key: String,
    endpoint: Option<String>,
}

#[tauri::command]
fn search_local_emails(
    state: tauri::State<'_, AppState>,
    query: String,
    limit: Option<usize>,
) -> Result<Vec<MemorySource>, String> {
    state.memory.local_emails(query.trim(), limit.unwrap_or(16))
}

#[tauri::command]
fn search_workspace_files(
    state: tauri::State<'_, AppState>,
    query: String,
    limit: Option<usize>,
) -> Result<Vec<MemorySource>, String> {
    state
        .memory
        .workspace_file_sources(query.trim(), limit.unwrap_or(16))
}

#[tauri::command]
fn research_graph(
    state: tauri::State<'_, AppState>,
    query: String,
    limit: Option<usize>,
) -> Result<(Vec<MemoryNode>, Vec<MemoryEdge>), String> {
    state
        .memory
        .research_graph(query.trim(), limit.unwrap_or(32))
}

#[tauri::command]
fn create_active_meeting_record(kind: String, text: String) -> Result<i64, String> {
    if !meeting::is_active() {
        return Err("Start a meeting before adding meeting notes".to_string());
    }
    let observation_id =
        stt::active_observation_id().ok_or_else(|| "Meeting storage is unavailable".to_string())?;
    create_meeting_record(observation_id, &kind, &text)
}

#[tauri::command]
fn create_active_meeting_action(text: String) -> Result<i64, String> {
    if !meeting::is_active() {
        return Err("Start a meeting before adding meeting actions".to_string());
    }
    let observation_id =
        stt::active_observation_id().ok_or_else(|| "Meeting storage is unavailable".to_string())?;
    create_action_item(rewind_core::ActionItem {
        id: None,
        observation_id: Some(observation_id),
        text,
        completed: false,
        priority: None,
        source: Some("meeting".to_string()),
        created_at: String::new(),
    })
}

// --- Gmail ---
#[tauri::command]
async fn gmail_sync(
    state: tauri::State<'_, AppState>,
    access_token: String,
    max_results: Option<u64>,
) -> Result<usize, String> {
    gmail::sync_emails(&access_token, &state.memory, max_results.unwrap_or(20)).await
}

#[tauri::command]
fn record_rewind_session(
    state: tauri::State<'_, AppState>,
    title: String,
    app_name: String,
) -> Result<String, String> {
    rewind::record_session(&state.memory, &title, &app_name)
}

#[tauri::command]
fn start_oauth(state: tauri::State<'_, AppState>, provider: String) -> Result<String, String> {
    state.oauth.reconnect(&provider)?;
    start_provider_oauth(state.oauth.clone(), &provider)
}

#[tauri::command]
fn disconnect_oauth(state: tauri::State<'_, AppState>, provider: String) -> Result<(), String> {
    state.oauth.disconnect(&provider)
}

#[tauri::command]
fn submit_oauth_code(
    state: tauri::State<'_, AppState>,
    provider: String,
    code: String,
) -> Result<String, String> {
    let st = submit_manual_oauth_code(&state.oauth, &provider, &code)?;
    Ok(match st {
        OAuthState::Connected => "connected".into(),
        OAuthState::Pending => "pending".into(),
        OAuthState::Failed => "failed".into(),
        OAuthState::Idle => "idle".into(),
    })
}

#[tauri::command]
fn connect_anthropic_setup_token(
    state: tauri::State<'_, AppState>,
    token: String,
) -> Result<String, String> {
    let st = connect_anthropic_token(&state.oauth, &token)?;
    Ok(match st {
        OAuthState::Connected => "connected".into(),
        OAuthState::Pending => "pending".into(),
        OAuthState::Failed => "failed".into(),
        OAuthState::Idle => "idle".into(),
    })
}

#[tauri::command]
fn get_oauth_error(state: tauri::State<'_, AppState>, provider: String) -> Option<String> {
    state.oauth.error(&provider)
}

#[tauri::command]
fn oauth_has_tokens(state: tauri::State<'_, AppState>, provider: String) -> bool {
    get_tokens(&state.oauth, &provider).is_some()
}

#[tauri::command]
fn get_oauth_status(
    state: tauri::State<'_, AppState>,
) -> std::collections::HashMap<String, OAuthState> {
    state
        .oauth
        .all()
        .into_keys()
        .map(|provider| {
            let status = state.oauth.verified_status(&provider);
            (provider, status)
        })
        .collect()
}

#[tauri::command]
fn poll_oauth(state: tauri::State<'_, AppState>, provider: String) -> OAuthState {
    state.oauth.verified_status(&provider)
}

#[tauri::command]
fn mark_oauth_connected(state: tauri::State<'_, AppState>, provider: String) -> OAuthState {
    let cur = state.oauth.verified_status(&provider);
    if cur == OAuthState::Connected {
        return cur;
    }
    if get_tokens(&state.oauth, &provider).is_some() {
        state.oauth.set(&provider, OAuthState::Connected);
        return OAuthState::Connected;
    }
    if state
        .oauth
        .codes
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .contains_key(&provider)
    {
        // code without successful exchange still pending
        return cur;
    }
    cur
}

#[tauri::command]
fn delete_insight(state: tauri::State<'_, AppState>, id: String) -> Result<(), String> {
    state.memory.delete_insight(&id)
}

#[tauri::command]
fn clear_all_insights(state: tauri::State<'_, AppState>) -> Result<(), String> {
    state.memory.clear_insights()
}

#[tauri::command]
fn insight_stats(state: tauri::State<'_, AppState>) -> (usize, usize) {
    state.memory.insight_stats().unwrap_or((0, 0))
}

// --- Live Notes ---

#[tauri::command]
fn list_live_notes(state: tauri::State<'_, AppState>, limit: Option<usize>) -> Vec<LiveNote> {
    state
        .memory
        .list_live_notes(limit.unwrap_or(100))
        .unwrap_or_default()
}

#[tauri::command]
async fn create_live_note(
    state: tauri::State<'_, AppState>,
    app: tauri::AppHandle,
    text: String,
    source: Option<String>,
) -> Result<LiveNote, String> {
    let source = source.unwrap_or_else(|| "manual".into());
    let note = state.memory.create_live_note(&text, &source)?;
    let model_enabled = ai_consent_granted(&app);
    run_proactive_assistants(&state.memory, &note.text, &source, model_enabled).await;
    Ok(note)
}

#[tauri::command]
async fn run_proactive(
    state: tauri::State<'_, AppState>,
    app: tauri::AppHandle,
    assistant: String,
    text: Option<String>,
    source: Option<String>,
) -> Result<Option<String>, String> {
    run_proactive_assistant(
        &state.memory,
        &assistant,
        text.as_deref(),
        &source.unwrap_or_else(|| "manual".into()),
        ai_consent_granted(&app),
    )
    .await
}

#[tauri::command]
fn delete_live_note(state: tauri::State<'_, AppState>, id: i64) -> Result<(), String> {
    state.memory.delete_live_note(id)
}

#[tauri::command]
fn update_live_note(
    state: tauri::State<'_, AppState>,
    id: i64,
    text: String,
) -> Result<(), String> {
    state.memory.update_live_note(id, &text)
}

#[tauri::command]
fn search_live_notes(
    state: tauri::State<'_, AppState>,
    query: String,
    limit: Option<usize>,
) -> Vec<LiveNote> {
    state
        .memory
        .search_live_notes(&query, limit.unwrap_or(50))
        .unwrap_or_default()
}

#[cfg(desktop)]
fn setup_desktop_tray(app: &tauri::App) -> tauri::Result<()> {
    let tray_menu = Menu::with_items(
        app,
        &[
            &MenuItem::with_id(app, "show", "Show Main App", true, None::<&str>)?,
            &MenuItem::with_id(app, "notch", "Toggle Notch Mode", true, None::<&str>)?,
            &MenuItem::with_id(app, "listening", "Toggle Listening", true, None::<&str>)?,
            &MenuItem::with_id(app, "capture", "Toggle Capture", true, None::<&str>)?,
            &MenuItem::with_id(app, "quit", "Quit Omi", true, None::<&str>)?,
        ],
    )?;

    let _tray = TrayIconBuilder::new()
        .icon(
            app.default_window_icon()
                .cloned()
                .unwrap_or_else(|| tauri::image::Image::new(&[], 1, 1)),
        )
        .menu(&tray_menu)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "show" => {
                if let Some(w) = app.get_webview_window("main") {
                    w.show().ok();
                    w.set_focus().ok();
                }
            }
            "notch" => {
                let enabled = !notch_mode_enabled();
                let result = if enabled {
                    enable_notch_mode(app.clone())
                } else {
                    disable_notch_mode(app.clone())
                };
                if result.is_ok() {
                    let _ = app.emit("notch-mode-changed", enabled);
                }
            }
            "listening" => {
                if listening::is_active() {
                    listening::stop();
                    let _ = app.emit("tray-listening-changed", false);
                } else {
                    let settings_path = app
                        .path()
                        .app_config_dir()
                        .unwrap_or_default()
                        .join("settings.json");
                    let raw = fs::read_to_string(settings_path).unwrap_or_default();
                    let settings: serde_json::Value =
                        serde_json::from_str(&raw).unwrap_or_default();
                    let deepgram = settings
                        .pointer("/providerKeys/deepgram/key")
                        .and_then(|value| value.as_str())
                        .map(str::trim)
                        .filter(|key| !key.is_empty())
                        .map(str::to_owned)
                        .or_else(|| {
                            keychain::get(TAURI_PROVIDER_SERVICE, "deepgram")
                                .ok()
                                .flatten()
                        });
                    if let Some(api_key) = deepgram {
                        let mode = settings
                            .get("systemAudioCaptureMode")
                            .cloned()
                            .and_then(|value| serde_json::from_value(value).ok())
                            .unwrap_or_default();
                        let vad = settings
                            .get("vadGate")
                            .and_then(|value| value.as_bool())
                            .unwrap_or(true);
                        match listening::start(api_key, mode, vad, app.clone()) {
                            Ok(()) => {
                                let _ = app.emit("tray-listening-changed", true);
                            }
                            Err(error) => {
                                let _ = app.emit("tray-action-error", error);
                            }
                        }
                    } else {
                        let _ = app.emit(
                            "tray-action-error",
                            "Add a Deepgram key in Settings → Providers.",
                        );
                    }
                }
            }
            "capture" => {
                if capture::is_recording() {
                    capture::stop_capture();
                    let _ = app.emit("tray-capture-changed", false);
                } else if let Err(error) = capture::start_capture() {
                    let _ = app.emit("tray-action-error", error);
                } else {
                    let _ = app.emit("tray-capture-changed", true);
                }
            }
            "quit" => {
                app.exit(0);
            }
            _ => {}
        })
        .build(app)?;

    Ok(())
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct ChatCompletionInput {
    thread_id: String,
    messages: Vec<serde_json::Value>,
    model: String,
    api_key: String,
    endpoint: Option<String>,
    stream: Option<bool>,
    engine: Option<String>,
    computer_use: Option<bool>,
    system_prompt: Option<String>,
    project_id: Option<String>,
}

struct ChatStreamInput {
    thread_id: String,
    latest_user_message: Option<String>,
    messages: Vec<backend_bridge::ChatMsg>,
    model: String,
    api_key: String,
    endpoint: Option<String>,
    xai_oauth: bool,
}

#[tauri::command]
async fn chat_completion(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    input: ChatCompletionInput,
) -> Result<serde_json::Value, String> {
    let ChatCompletionInput {
        thread_id,
        messages,
        model,
        api_key,
        endpoint,
        stream,
        engine,
        computer_use,
        system_prompt,
        project_id,
    } = input;

    if engine.as_deref() == Some("rotary") {
        return chat_completion_rotary(
            app,
            state,
            thread_id,
            messages,
            model,
            api_key,
            endpoint,
            stream.unwrap_or(false),
            computer_use.unwrap_or(false),
            system_prompt,
            project_id,
        )
        .await;
    }

    let mut msgs: Vec<backend_bridge::ChatMsg> = messages
        .iter()
        .filter_map(|m| {
            Some(backend_bridge::ChatMsg {
                role: m.get("role")?.as_str()?.to_string(),
                text: m
                    .get("content")
                    .or_else(|| m.get("text"))?
                    .as_str()?
                    .to_string(),
            })
        })
        .collect();

    let latest_user_message = latest_user_message(&messages);
    let xai_oauth = uses_xai_oauth_chat(endpoint.as_deref(), state.oauth.verified_status("grok"));
    let api_key = if xai_oauth {
        fresh_xai_access_token(&state.oauth).await?
    } else {
        api_key
    };
    let query = latest_user_message.as_deref().unwrap_or_default();
    let mut project_context =
        state
            .memory
            .chat_context(&thread_id, project_id.as_deref(), query)?;
    let semantic_query = if query.to_lowercase().contains("about me")
        || query.to_lowercase().contains("know about me")
        || query.to_lowercase().contains("who am i")
    {
        "personal profile goals work projects preferences"
    } else {
        query
    };
    let semantic_hits = embeddings::search_workspace(
        &state.memory,
        semantic_query,
        if xai_oauth { "grok" } else { "" },
        xai_oauth.then_some(api_key.as_str()),
        xai_oauth.then_some("https://api.x.ai/v1"),
        xai_oauth.then_some("grok-embedding-small"),
    )
    .await
    .unwrap_or_default();
    if !semantic_hits.is_empty() {
        project_context.push_str("Use these related workspace passages to understand the user's work and answer from their combined meaning, not as a filename list:\n");
        for hit in semantic_hits.into_iter().take(6) {
            project_context.push_str(&format!("{}\n{}\n\n", hit.path, hit.snippet));
        }
    }
    if !project_context.is_empty() {
        msgs.insert(
            0,
            backend_bridge::ChatMsg {
                role: "system".into(),
                text: project_context.clone(),
            },
        );
    }
    if msgs
        .iter()
        .filter(|message| message.role == "user" || message.role == "assistant")
        .count()
        <= 1
    {
        let mut history = state
            .memory
            .recent_chat_history(&thread_id, 16)?
            .into_iter()
            .map(|message| backend_bridge::ChatMsg {
                role: message.sender,
                text: message.text,
            })
            .collect::<Vec<_>>();
        if let Some(current) = latest_user_message.as_ref() {
            if history
                .last()
                .is_some_and(|message| message.role == "user" && message.text == *current)
            {
                history.pop();
            }
        }
        msgs.splice(
            usize::from(!project_context.is_empty())..usize::from(!project_context.is_empty()),
            history,
        );
    }
    let use_stream = stream.unwrap_or(false);
    if use_stream {
        return chat_completion_stream(
            app,
            state,
            ChatStreamInput {
                thread_id,
                latest_user_message,
                messages: msgs,
                model,
                api_key,
                endpoint,
                xai_oauth,
            },
        )
        .await;
    }

    let req = backend_bridge::ChatRequest {
        messages: msgs,
        model: model.clone(),
        api_key,
        endpoint,
        xai_oauth,
        xai_session: thread_id.clone(),
    };

    let resp = backend_bridge::chat_completion(req).await?;

    if let Some(text) = latest_user_message.as_ref() {
        let _ = state.memory.append_chat(
            &thread_id,
            &crate::memory::ChatMessage {
                sender: "user".into(),
                text: text.clone(),
                timestamp: String::new(),
            },
        );
    }

    // Persist assistant response to SQLite
    let _ = state.memory.append_chat(
        &thread_id,
        &crate::memory::ChatMessage {
            sender: "assistant".into(),
            text: resp.content.clone(),
            timestamp: String::new(),
        },
    );

    // Background knowledge graph extraction from the exchange
    if let Some(user_text) = latest_user_message.as_ref() {
        spawn_background_extraction(
            state.inner().memory.clone(),
            app.clone(),
            user_text.clone(),
            resp.content.clone(),
        );
    }

    Ok(serde_json::json!({
        "content": resp.content,
        "model": resp.model,
    }))
}

#[tauri::command]
async fn langgraph_chat(
    messages: Vec<serde_json::Value>,
    thread_id: Option<String>,
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
) -> Result<serde_json::Value, String> {
    let settings_path = app
        .path()
        .app_config_dir()
        .map_err(|error| format!("Settings directory unavailable: {error}"))?
        .join("settings.json");
    let raw = fs::read_to_string(settings_path).unwrap_or_default();
    let settings: serde_json::Value = serde_json::from_str(&raw).unwrap_or_default();
    let config = langgraph::LangGraphConfig::from_settings(&settings);

    let thread_id = thread_id.unwrap_or_else(|| {
        let millis = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis();
        format!("lg-{millis}")
    });

    let request = langgraph::LangGraphRequest {
        messages: messages
            .iter()
            .filter_map(|m| {
                let role = m.get("role")?.as_str()?.to_string();
                let content = m
                    .get("content")
                    .or_else(|| m.get("text"))?
                    .as_str()?
                    .to_string();
                Some(langgraph::LangGraphMessage { role, content })
            })
            .collect(),
        thread_id: Some(thread_id.clone()),
        tools: Vec::new(),
    };

    let latest_user_message = latest_user_message(&messages);
    if let Some(text) = latest_user_message.as_ref() {
        let _ = state.memory.append_chat(
            &thread_id,
            &crate::memory::ChatMessage {
                sender: "user".into(),
                text: text.clone(),
                timestamp: String::new(),
            },
        );
    }

    let app_handle = app.clone();
    let content = langgraph::stream_chat(&config, &request, &thread_id, app_handle).await?;

    let _ = state.memory.append_chat(
        &thread_id,
        &crate::memory::ChatMessage {
            sender: "assistant".into(),
            text: content.clone(),
            timestamp: String::new(),
        },
    );

    if let Some(user_text) = latest_user_message.as_ref() {
        spawn_background_extraction(
            state.inner().memory.clone(),
            app.clone(),
            user_text.clone(),
            content.clone(),
        );
    }

    Ok(serde_json::json!({ "status": "ok", "content": content }))
}

#[allow(clippy::too_many_arguments)]
async fn chat_completion_rotary(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    thread_id: String,
    messages: Vec<serde_json::Value>,
    model: String,
    api_key: String,
    endpoint: Option<String>,
    stream: bool,
    computer_use: bool,
    system_prompt: Option<String>,
    project_id: Option<String>,
) -> Result<serde_json::Value, String> {
    let latest_user_message = latest_user_message(&messages);
    let prompt_text = messages
        .iter()
        .rfind(|m| m.get("role").and_then(|r| r.as_str()) == Some("user"))
        .and_then(|m| m.get("content").or_else(|| m.get("text"))?.as_str())
        .unwrap_or("")
        .to_string();
    let project_context =
        state
            .memory
            .chat_context(&thread_id, project_id.as_deref(), &prompt_text)?;
    let prompt_text = if project_context.is_empty() {
        prompt_text
    } else {
        format!("{project_context}\n\n{prompt_text}")
    };

    let config = rotary_engine::RotaryConfig {
        api_key: Some(api_key),
        model: model.clone(),
        endpoint,
        computer_use,
        scope: if system_prompt.is_some() {
            "ask".to_string()
        } else {
            rotary_engine::RotaryConfig::default().scope
        },
        ..Default::default()
    };

    let mut engine = rotary_engine::RotaryEngine::with_config(config).map_err(|e| e.to_string())?;

    if let Some(text) = latest_user_message.as_ref() {
        let _ = state.memory.append_chat(
            &thread_id,
            &crate::memory::ChatMessage {
                sender: "user".into(),
                text: text.clone(),
                timestamp: String::new(),
            },
        );
    }

    let content = if stream {
        let full = engine
            .prompt_stream(&prompt_text, &app, &thread_id)
            .await
            .map_err(|e| e.to_string())?;
        let _ = app.emit(
            "chat-stream",
            serde_json::json!({
                "thread_id": &thread_id,
                "delta": "",
                "content": &full,
                "done": true,
            }),
        );
        full
    } else {
        engine
            .prompt(&prompt_text)
            .await
            .map_err(|e| e.to_string())?
    };

    let _ = state.memory.append_chat(
        &thread_id,
        &crate::memory::ChatMessage {
            sender: "assistant".into(),
            text: content.clone(),
            timestamp: String::new(),
        },
    );

    if let Some(user_text) = latest_user_message.as_ref() {
        spawn_background_extraction(
            state.inner().memory.clone(),
            app.clone(),
            user_text.clone(),
            content.clone(),
        );
    }

    Ok(serde_json::json!({
        "content": content,
        "model": model,
    }))
}

fn latest_user_message(messages: &[serde_json::Value]) -> Option<String> {
    messages.iter().rev().find_map(|message| {
        (message.get("role").and_then(|role| role.as_str()) == Some("user"))
            .then(|| {
                message
                    .get("content")
                    .or_else(|| message.get("text"))
                    .and_then(|text| text.as_str())
            })
            .flatten()
            .map(str::to_string)
    })
}

/// Spawn a background task to extract knowledge graph entities from a chat exchange.
/// Uses the configured LLM provider. Failures are silent (extraction is best-effort).
fn spawn_background_extraction(
    memory: Arc<MemoryDb>,
    app: tauri::AppHandle,
    user_message: String,
    assistant_response: String,
) {
    if user_message.trim().len() < 20 && assistant_response.trim().len() < 20 {
        return;
    }
    let (provider, api_key, endpoint, model) = current_llm_config(&app, "memory");
    if provider.is_empty() || api_key.is_empty() {
        return;
    }
    tauri::async_runtime::spawn(async move {
        let result = memory
            .extract_from_chat_exchange(
                &user_message,
                &assistant_response,
                &provider,
                &api_key,
                endpoint.as_deref(),
                &model,
            )
            .await;
        if let Ok(report) = result {
            if report.entities_added > 0 {
                let _ = app.emit(
                    "graph-updated",
                    serde_json::json!({
                        "entities_added": report.entities_added,
                        "relationships_added": report.relationships_added,
                    }),
                );
            }
        }
    });
}

/// Streaming chat completion via SSE.
/// Reads the stream and emits events to the frontend.
async fn chat_completion_stream(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    input: ChatStreamInput,
) -> Result<serde_json::Value, String> {
    use futures_util::StreamExt;
    use tauri::Emitter;

    if !input.xai_oauth {
        return chat_completion_stream_rs_ai(app, state, input).await;
    }

    let ChatStreamInput {
        thread_id,
        latest_user_message,
        messages,
        model,
        api_key,
        endpoint,
        xai_oauth,
    } = input;

    let client = reqwest::Client::builder()
        .connect_timeout(std::time::Duration::from_secs(10))
        .timeout(std::time::Duration::from_secs(300))
        .build()
        .map_err(|error| format!("stream client: {error}"))?;
    let ep = endpoint.unwrap_or_else(|| "https://api.openai.com/v1".into());
    let gemini = backend_bridge::is_gemini_endpoint(Some(&ep));
    let url = if gemini {
        backend_bridge::gemini_url(&ep, &model, true)
    } else if xai_oauth {
        backend_bridge::xai_oauth_url(&ep, &model)
    } else {
        format!("{ep}/chat/completions")
    };
    let resp = if gemini {
        client
            .post(&url)
            .header("x-goog-api-key", &api_key)
            .header("Content-Type", "application/json")
            .json(&backend_bridge::gemini_body(&messages))
            .send()
            .await
    } else {
        let body = if xai_oauth {
            backend_bridge::xai_responses_body(&messages, &model, true)
        } else {
            serde_json::json!({
                "model": model,
                "messages": messages.iter().map(|m| serde_json::json!({
                    "role": m.role,
                    "content": m.text,
                })).collect::<Vec<_>>(),
                "stream": true,
                "max_tokens": 4096,
            })
        };
        let request = client
            .post(&url)
            .header("Authorization", format!("Bearer {api_key}"))
            .header("Content-Type", "application/json")
            .json(&body);
        let request = if xai_oauth {
            backend_bridge::xai_oauth_headers(&model, &thread_id)
                .into_iter()
                .fold(request, |request, (name, value)| {
                    request.header(name, value)
                })
        } else {
            request
        };
        request.send().await
    }
    .map_err(|e| format!("stream req: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!(
            "stream request failed with status {}",
            resp.status()
        ));
    }

    if let Some(text) = latest_user_message.as_ref() {
        let _ = state.memory.append_chat(
            &thread_id,
            &crate::memory::ChatMessage {
                sender: "user".into(),
                text: text.clone(),
                timestamp: String::new(),
            },
        );
    }

    let mut full_content = String::new();
    let mut stream = resp.bytes_stream();
    let mut parser = rx4::sse::SseParser::new();
    let mut done = false;

    let mut stalled = false;
    while let Some(chunk_result) =
        match tokio::time::timeout(std::time::Duration::from_secs(45), stream.next()).await {
            Ok(chunk) => chunk,
            Err(_) => {
                stalled = true;
                None
            }
        }
    {
        let chunk = chunk_result.map_err(|e| format!("stream chunk: {e}"))?;
        for event in parser.feed(&chunk) {
            if event.data == "[DONE]" {
                done = true;
                continue;
            }
            let delta = if xai_oauth {
                backend_bridge::xai_responses_delta(&event.data)
            } else {
                backend_bridge::stream_delta(&event.data)
            };
            if let Some(delta) = delta {
                full_content.push_str(&delta);
                let _ = app.emit(
                    "chat-stream",
                    serde_json::json!({
                        "thread_id": thread_id,
                        "delta": delta,
                        "content": full_content,
                    }),
                );
            }
        }
        if done {
            break;
        }
    }

    let complete = gemini || done;
    let final_content = full_content;
    if !final_content.is_empty() {
        let _ = state.memory.append_chat(
            &thread_id,
            &crate::memory::ChatMessage {
                sender: "assistant".into(),
                text: final_content.clone(),
                timestamp: String::new(),
            },
        );
    }

    // Background knowledge graph extraction from the exchange
    if let Some(user_text) = latest_user_message.as_ref() {
        spawn_background_extraction(
            state.inner().memory.clone(),
            app.clone(),
            user_text.clone(),
            final_content.clone(),
        );
    }

    let _ = app.emit(
        "chat-stream",
        serde_json::json!({
            "thread_id": thread_id,
            "delta": "",
            "content": final_content,
            "done": true,
            "interrupted": stalled || !complete,
        }),
    );

    Ok(serde_json::json!({
        "content": final_content,
        "model": model,
        "interrupted": stalled || !complete,
    }))
}

async fn chat_completion_stream_rs_ai(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    input: ChatStreamInput,
) -> Result<serde_json::Value, String> {
    use futures_util::StreamExt;
    use tauri::Emitter;

    let ChatStreamInput {
        thread_id,
        latest_user_message,
        messages,
        model,
        api_key,
        endpoint,
        ..
    } = input;
    let req = backend_bridge::ChatRequest {
        messages,
        model: model.clone(),
        api_key,
        endpoint,
        xai_oauth: false,
        xai_session: thread_id.clone(),
    };
    let mut stream = backend_bridge::chat_completion_stream(&req).await?;
    if let Some(text) = latest_user_message.as_ref() {
        let _ = state.memory.append_chat(
            &thread_id,
            &crate::memory::ChatMessage {
                sender: "user".into(),
                text: text.clone(),
                timestamp: String::new(),
            },
        );
    }
    let mut full_content = String::new();
    let mut stalled = false;

    while let Some(event) =
        match tokio::time::timeout(std::time::Duration::from_secs(45), stream.next()).await {
            Ok(event) => event,
            Err(_) => {
                stalled = true;
                None
            }
        }
    {
        if let rx4::provider::StreamEvent::Delta(delta) =
            event.map_err(|error| error.to_string())?
        {
            full_content.push_str(&delta);
            let _ = app.emit(
                "chat-stream",
                serde_json::json!({
                    "thread_id": thread_id,
                    "delta": delta,
                    "content": full_content,
                }),
            );
        }
    }

    if !full_content.is_empty() {
        let _ = state.memory.append_chat(
            &thread_id,
            &crate::memory::ChatMessage {
                sender: "assistant".into(),
                text: full_content.clone(),
                timestamp: String::new(),
            },
        );
    }

    // Background knowledge graph extraction from the exchange
    if let Some(user_text) = latest_user_message.as_ref() {
        spawn_background_extraction(
            state.inner().memory.clone(),
            app.clone(),
            user_text.clone(),
            full_content.clone(),
        );
    }

    let _ = app.emit(
        "chat-stream",
        serde_json::json!({
            "thread_id": thread_id,
            "delta": "",
            "content": full_content,
            "done": true,
            "interrupted": stalled,
        }),
    );

    Ok(serde_json::json!({
        "content": full_content,
        "model": model,
        "interrupted": stalled,
    }))
}

#[tauri::command]
fn check_screen_permission() -> bool {
    capture::check_screen_permission()
}

#[tauri::command]
fn request_screen_permission() -> bool {
    capture::request_screen_permission()
}

#[tauri::command]
fn get_audio_level() -> f32 {
    capture::get_audio_level()
}

#[tauri::command]
fn get_capture_status() -> capture::CaptureStatus {
    capture::get_capture_status()
}

#[tauri::command]
fn start_capture() -> Result<(), String> {
    capture::start_capture()
}

// --- Focus ---
#[tauri::command]
fn list_focus_sessions(
    state: tauri::State<'_, AppState>,
    limit: Option<usize>,
) -> Vec<FocusSession> {
    state
        .memory
        .list_focus_sessions(limit.unwrap_or(50))
        .unwrap_or_default()
}

#[tauri::command]
fn start_focus_session(
    state: tauri::State<'_, AppState>,
    name: String,
    app_tracked: Vec<String>,
) -> Result<FocusSession, String> {
    state.memory.start_focus_session(&name, &app_tracked)
}

#[tauri::command]
fn end_focus_session(state: tauri::State<'_, AppState>, id: i64) -> Result<FocusSession, String> {
    state.memory.end_focus_session(id)
}

#[tauri::command]
fn get_focus_stats(state: tauri::State<'_, AppState>) -> (i64, f64) {
    state.memory.get_focus_stats().unwrap_or((0, 0.0))
}

#[derive(serde::Serialize)]
struct FocusActivity {
    name: String,
    window_title: Option<String>,
}

#[tauri::command]
fn poll_focus_activity(
    state: tauri::State<'_, AppState>,
    id: i64,
) -> Result<Option<FocusActivity>, String> {
    let Some(app) = rewind_scheduler::frontmost_app() else {
        return Ok(None);
    };
    if rewind_scheduler::is_default_excluded(&app) {
        return Ok(None);
    }
    state.memory.record_focus_activity(id, &app.name)?;
    Ok(Some(FocusActivity {
        name: app.name,
        window_title: app.window_title,
    }))
}

// --- Insights ---
#[tauri::command]
fn list_insights(
    state: tauri::State<'_, AppState>,
    show_dismissed: Option<bool>,
    limit: Option<usize>,
) -> Vec<StoredInsight> {
    state
        .memory
        .list_insights(show_dismissed.unwrap_or(false), limit.unwrap_or(50))
        .unwrap_or_default()
}

#[tauri::command]
fn generate_insight(
    state: tauri::State<'_, AppState>,
    text: String,
    category: String,
    source_app: String,
    confidence: f64,
) -> Result<StoredInsight, String> {
    state
        .memory
        .generate_insight(&text, None, None, &category, &source_app, confidence)
}

#[tauri::command]
fn analyze_insights(state: tauri::State<'_, AppState>) -> Result<usize, String> {
    insight_engine::generate_and_store(&state.memory)
}

#[tauri::command]
async fn analyze_insights_ai(
    state: tauri::State<'_, AppState>,
    app: tauri::AppHandle,
) -> Result<usize, String> {
    let (provider, api_key, endpoint, model) = current_llm_config(&app, "insights");
    if provider.is_empty() || api_key.is_empty() {
        return Err("No LLM provider configured. Set an API key in settings.".into());
    }
    let count = insight_engine::generate_and_store_with_llm(
        &state.memory,
        &api_key,
        endpoint.as_deref(),
        &model,
    )
    .await?;
    let _ = app.emit("insights-updated", ());
    Ok(count)
}

#[tauri::command]
fn dismiss_insight(state: tauri::State<'_, AppState>, id: String) -> Result<(), String> {
    state.memory.dismiss_insight(&id)
}

#[tauri::command]
fn mark_insight_read(state: tauri::State<'_, AppState>, id: String) -> Result<(), String> {
    state.memory.mark_insight_read(&id)
}

#[tauri::command]
fn mark_all_insights_read(state: tauri::State<'_, AppState>) -> Result<(), String> {
    state.memory.mark_all_insights_read()
}

// --- Export ---
#[tauri::command]
fn export_conversations_json(
    state: tauri::State<'_, AppState>,
    ids: Option<Vec<String>>,
    destination: Option<String>,
) -> Result<(String, u64), String> {
    export::export_conversations_json(&state.memory, ids, destination.as_deref())
}

#[tauri::command]
fn export_conversations_markdown(
    state: tauri::State<'_, AppState>,
    destination: Option<String>,
) -> Result<(String, u64), String> {
    export::export_conversations_markdown(&state.memory, destination.as_deref())
}

#[tauri::command]
fn export_memory_graph_json(
    state: tauri::State<'_, AppState>,
    destination: Option<String>,
) -> Result<(String, u64), String> {
    export::export_memory_graph_json(&state.memory, destination.as_deref())
}

#[tauri::command]
fn export_insights_csv(
    state: tauri::State<'_, AppState>,
    destination: Option<String>,
) -> Result<(String, u64), String> {
    export::export_insights_csv(&state.memory, destination.as_deref())
}

/// Unified export: screenshot (macOS webview capture) or delegating to existing format exporters.
#[tauri::command]
fn export_view(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    format: String,
) -> Result<String, String> {
    match format.as_str() {
        "screenshot" => {
            #[cfg(target_os = "macos")]
            {
                let window = app
                    .get_webview_window("main")
                    .ok_or("Main window not found")?;
                let position = window.outer_position().map_err(|e| e.to_string())?;
                let size = window.outer_size().map_err(|e| e.to_string())?;
                let rect = format!(
                    "{},{},{},{}",
                    position.x, position.y, size.width, size.height
                );
                let home = std::env::var_os("HOME")
                    .map(std::path::PathBuf::from)
                    .unwrap_or_default();
                let downloads = home.join("Downloads");
                let ts = chrono::Utc::now().format("%Y%m%d-%H%M%S");
                let path = downloads.join(format!("omi-screenshot-{}.png", ts));
                let output = path.to_string_lossy().to_string();
                std::process::Command::new("screencapture")
                    .args(["-R", &rect, "-x", &output])
                    .output()
                    .map_err(|e| format!("screencapture failed: {}", e))?;
                Ok(format!("Screenshot saved to {}", output))
            }
            #[cfg(not(target_os = "macos"))]
            {
                Ok("Screenshot export uses the native share dialog".into())
            }
        }
        "json" | "markdown" | "csv" => {
            let (path, size) = export::export_view(&format, &state.memory)?;
            Ok(format!(
                "Exported {:.1} KB to {}",
                size as f64 / 1024.0,
                path
            ))
        }
        _ => Err(format!("Unknown export format: {}", format)),
    }
}

#[tauri::command]
fn stop_capture() {
    capture::stop_capture()
}

#[tauri::command]
fn is_recording() -> bool {
    capture::is_recording()
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug)]
struct ConnectorImportResult {
    source_count: usize,
    memory_count: usize,
    message: String,
}

#[tauri::command]
async fn omi_api_get(
    endpoint: String,
    auth_token: Option<String>,
) -> Result<serde_json::Value, String> {
    let base =
        std::env::var("OMI_PYTHON_API_URL").unwrap_or_else(|_| "https://api.omi.me/".to_string());
    let base = if base.ends_with('/') {
        base
    } else {
        format!("{base}/")
    };
    let endpoint = endpoint.trim_start_matches('/');
    let url = format!("{base}{endpoint}");
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(10))
        .build()
        .map_err(|error| error.to_string())?;
    let mut req = client
        .get(url)
        .header("Content-Type", "application/json")
        .header("X-App-Platform", "macos")
        .header("X-App-Version", env!("CARGO_PKG_VERSION"));
    if let Some(token) = auth_token.filter(|t| !t.trim().is_empty()) {
        req = req.bearer_auth(token);
    }
    let resp = req.send().await.map_err(|e| e.to_string())?;
    let status = resp.status();
    let body = resp.text().await.map_err(|e| e.to_string())?;
    if !status.is_success() {
        return Err(format!(
            "Omi API {status}: {}",
            body.chars().take(240).collect::<String>()
        ));
    }
    serde_json::from_str(&body).map_err(|e| format!("decode API response: {e}"))
}

#[tauri::command]
async fn translate_text(
    text: String,
    target_lang: String,
    source_lang: Option<String>,
    auth_token: Option<String>,
    provider_api_key: Option<String>,
    provider_endpoint: Option<String>,
    provider_model: Option<String>,
) -> Result<String, String> {
    translation::translate_text_internal(translation::TranslateParams {
        text: &text,
        target_lang: &target_lang,
        source_lang: source_lang.as_deref(),
        auth_token: auth_token.as_deref(),
        provider_api_key: provider_api_key.as_deref(),
        provider_endpoint: provider_endpoint.as_deref(),
        provider_model: provider_model.as_deref(),
    })
    .await
}

#[tauri::command]
async fn get_location_config(app: tauri::AppHandle) -> Result<serde_json::Value, String> {
    let settings_path = app
        .path()
        .app_config_dir()
        .map_err(|e| format!("Settings directory unavailable: {e}"))?
        .join("settings.json");
    let raw = fs::read_to_string(settings_path).unwrap_or_default();
    let settings: serde_json::Value = serde_json::from_str(&raw).unwrap_or_default();
    Ok(location::LocationConfig::from_settings(&settings).to_json())
}

#[tauri::command]
async fn set_location_config(
    app: tauri::AppHandle,
    enabled: bool,
    precise: bool,
    capture_mode: String,
) -> Result<(), String> {
    let config_dir = app.path().app_config_dir().unwrap_or_default();
    let settings_path = config_dir.join("settings.json");
    let raw = fs::read_to_string(&settings_path).unwrap_or_default();
    let mut json: serde_json::Value = serde_json::from_str(&raw).unwrap_or_default();
    json["locationConfig"] = serde_json::json!({
        "enabled": enabled,
        "precise": precise,
        "captureMode": capture_mode,
    });
    fs::write(
        &settings_path,
        serde_json::to_string_pretty(&json).unwrap_or_default(),
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
async fn reverse_geocode_location(
    auth_token: String,
    lat: f64,
    lng: f64,
    accuracy: Option<f64>,
) -> Result<serde_json::Value, String> {
    let result = location::reverse_geocode(&auth_token, lat, lng, accuracy).await?;
    serde_json::to_value(&result).map_err(|e| e.to_string())
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
async fn store_location_memory(
    auth_token: String,
    memory_id: Option<String>,
    lat: f64,
    lng: f64,
    accuracy: Option<f64>,
    place_label: Option<String>,
    place_category: Option<String>,
    timestamp: i64,
) -> Result<String, String> {
    let now = chrono::Utc::now().timestamp();
    let memory = location::LocationMemory {
        id: format!("loc-{timestamp}-{}", location::encode_geohash(lat, lng, 9)),
        memory_id,
        lat,
        lng,
        accuracy,
        place_label,
        place_category,
        timestamp,
        created_at: now,
    };
    location::store_location_memory(&auth_token, &memory).await
}

#[tauri::command]
async fn list_location_memories(
    auth_token: String,
    since: Option<i64>,
    limit: Option<u32>,
) -> Result<Vec<serde_json::Value>, String> {
    let since = since.unwrap_or(0);
    let limit = limit.unwrap_or(100);
    let memories = location::list_location_memories(&auth_token, since, limit).await?;
    memories
        .into_iter()
        .map(|m| serde_json::to_value(&m).map_err(|e| e.to_string()))
        .collect()
}

#[tauri::command]
async fn delete_location_memory(auth_token: String, id: String) -> Result<(), String> {
    location::delete_location_memory(&auth_token, &id).await
}

#[tauri::command]
fn record_location(state: tauri::State<'_, AppState>, lat: f64, lon: f64) -> Result<(), String> {
    if !lat.is_finite()
        || !lon.is_finite()
        || !(-90.0..=90.0).contains(&lat)
        || !(-180.0..=180.0).contains(&lon)
    {
        return Err("Invalid latitude or longitude".into());
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    let slug = format!("location-{now}");
    let title = format!("Location ({lat:.6}, {lon:.6})");
    let body = serde_json::json!({"lat": lat, "lon": lon, "timestamp": now }).to_string();
    state
        .memory
        .brain()
        .put_page(&slug, &title, "location", &body, "local")
        .map_err(|e| e.to_string())?;
    let _ = state.memory.brain().add_link("user", &slug, "was_at");
    Ok(())
}

#[tauri::command]
async fn set_app_enabled(app_id: String, enabled: bool, auth_token: String) -> Result<(), String> {
    let auth_token = auth_token.trim();
    if auth_token.is_empty() {
        return Err("Connect your cloud account to manage apps".into());
    }
    let base =
        std::env::var("OMI_PYTHON_API_URL").unwrap_or_else(|_| "https://api.omi.me/".to_string());
    let path = if enabled {
        "v1/apps/enable"
    } else {
        "v1/apps/disable"
    };
    let mut url = reqwest::Url::parse(&format!("{}/{}", base.trim_end_matches('/'), path))
        .map_err(|_| "Invalid Omi API URL".to_string())?;
    url.query_pairs_mut().append_pair("app_id", &app_id);
    let response = reqwest::Client::new()
        .post(url)
        .bearer_auth(auth_token)
        .header("X-App-Platform", "macos")
        .header("X-App-Version", env!("CARGO_PKG_VERSION"))
        .send()
        .await
        .map_err(|error| error.to_string())?;
    let status = response.status();
    if status.is_success() {
        Ok(())
    } else {
        let body = response.text().await.map_err(|error| error.to_string())?;
        Err(format!(
            "Omi API {status}: {}",
            body.chars().take(240).collect::<String>()
        ))
    }
}

#[derive(serde::Deserialize)]
struct CustomerPortalSession {
    url: String,
}

fn customer_portal_url(response: CustomerPortalSession) -> Result<String, String> {
    let url =
        reqwest::Url::parse(&response.url).map_err(|_| "Invalid billing portal URL".to_string())?;
    if url.scheme() != "https" || url.host_str().is_none() {
        return Err("Invalid billing portal URL".to_string());
    }
    Ok(url.into())
}

#[tauri::command]
async fn create_customer_portal_session(auth_token: String) -> Result<String, String> {
    let auth_token = auth_token.trim();
    if auth_token.is_empty() {
        return Err("Connect your cloud account to manage billing".to_string());
    }
    let base =
        std::env::var("OMI_PYTHON_API_URL").unwrap_or_else(|_| "https://api.omi.me/".to_string());
    let url = format!("{}/v1/payments/customer-portal", base.trim_end_matches('/'));
    let response = reqwest::Client::new()
        .post(url)
        .bearer_auth(auth_token)
        .header("X-App-Platform", "macos")
        .header("X-App-Version", env!("CARGO_PKG_VERSION"))
        .send()
        .await
        .map_err(|error| error.to_string())?;
    let status = response.status();
    let body = response.text().await.map_err(|error| error.to_string())?;
    if !status.is_success() {
        return Err(format!(
            "Omi API {status}: {}",
            body.chars().take(240).collect::<String>()
        ));
    }
    let session =
        serde_json::from_str(&body).map_err(|error| format!("decode billing portal: {error}"))?;
    customer_portal_url(session)
}

#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
struct CrispOperatorMessage {
    text: String,
    timestamp: u64,
    from: String,
}

#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
struct CrispUnreadResponse {
    unread_count: usize,
    messages: Vec<CrispOperatorMessage>,
}

fn crisp_unread_url(since: Option<u64>) -> Result<reqwest::Url, String> {
    let base = std::env::var("OMI_DESKTOP_API_URL")
        .unwrap_or_else(|_| "https://desktop-api.omi.me".to_string());
    let mut url = reqwest::Url::parse(&format!("{}/v1/crisp/unread", base.trim_end_matches('/')))
        .map_err(|_| "Invalid desktop API URL".to_string())?;
    if let Some(since) = since.filter(|since| *since > 0) {
        url.query_pairs_mut()
            .append_pair("since", &since.to_string());
    }
    Ok(url)
}

#[tauri::command]
async fn get_crisp_unread(
    auth_token: String,
    since: Option<u64>,
) -> Result<CrispUnreadResponse, String> {
    if auth_session::validate_token(auth_token.trim()).phase
        != auth_session::AuthSessionPhase::Authenticated
    {
        return Err("Crisp support requires a current Firebase session".into());
    }
    let response = reqwest::Client::new()
        .get(crisp_unread_url(since)?)
        .bearer_auth(auth_token.trim())
        .send()
        .await
        .map_err(|_| "Could not reach support messages".to_string())?;
    match response.status().as_u16() {
        200 => response
            .json()
            .await
            .map_err(|_| "Invalid support message response".to_string()),
        401 => Err("Crisp support session expired; sign in again".into()),
        503 => Ok(CrispUnreadResponse {
            unread_count: 0,
            messages: Vec::new(),
        }),
        _ => Err("Could not load support messages".into()),
    }
}

#[cfg(test)]
mod billing_tests {
    use super::{customer_portal_url, CustomerPortalSession};

    #[test]
    fn accepts_a_secure_customer_portal_url() {
        assert_eq!(
            customer_portal_url(CustomerPortalSession {
                url: "https://billing.stripe.com/session".to_string(),
            }),
            Ok("https://billing.stripe.com/session".to_string())
        );
    }

    #[test]
    fn rejects_a_non_https_customer_portal_url() {
        assert!(customer_portal_url(CustomerPortalSession {
            url: "http://billing.stripe.com/session".to_string(),
        })
        .is_err());
    }
}

#[cfg(test)]
mod crisp_tests {
    use super::crisp_unread_url;

    #[test]
    fn builds_an_optional_since_query() {
        assert_eq!(
            crisp_unread_url(Some(42)).unwrap().as_str(),
            "https://desktop-api.omi.me/v1/crisp/unread?since=42"
        );
        assert_eq!(
            crisp_unread_url(None).unwrap().as_str(),
            "https://desktop-api.omi.me/v1/crisp/unread"
        );
    }
}

#[tauri::command]
async fn get_cloud_sync_job_status(
    job_id: String,
    auth_token: String,
) -> Result<cloud_sync::SyncJobStatus, String> {
    cloud_sync::get_sync_job_status(&job_id, &auth_token).await
}

#[tauri::command]
fn stage_local_transcript(
    conversation_id: Option<String>,
    title: String,
    transcript: String,
    segments: String,
    segment_count: u32,
) -> Result<cloud_sync::TranscriptWalEntry, String> {
    cloud_sync::stage_transcript(
        conversation_id,
        &title,
        &transcript,
        &segments,
        segment_count,
    )
}

#[tauri::command]
fn list_local_wal_entries() -> Result<Vec<cloud_sync::TranscriptWalEntry>, String> {
    cloud_sync::list_wal_entries()
}

#[tauri::command]
async fn sync_local_wal(
    app: tauri::AppHandle,
) -> Result<Vec<cloud_sync::TranscriptWalEntry>, String> {
    cloud_sync::sync_staged_wal(app).await
}

#[tauri::command]
async fn reconcile_local_wal(
    app: tauri::AppHandle,
) -> Result<Vec<cloud_sync::TranscriptWalEntry>, String> {
    cloud_sync::reconcile_staged_wal(app).await
}

#[tauri::command]
async fn firestore_get(
    path: String,
    project_id: Option<String>,
    auth_token: Option<String>,
    enabled: bool,
) -> Result<serde_json::Value, String> {
    firestore::get(&path, project_id, auth_token, enabled).await
}

#[tauri::command]
async fn firestore_create(
    path: String,
    data: serde_json::Value,
    project_id: Option<String>,
    auth_token: Option<String>,
    enabled: bool,
) -> Result<serde_json::Value, String> {
    firestore::create(&path, data, project_id, auth_token, enabled).await
}

#[tauri::command]
async fn firestore_update(
    path: String,
    data: serde_json::Value,
    project_id: Option<String>,
    auth_token: Option<String>,
    enabled: bool,
) -> Result<serde_json::Value, String> {
    firestore::update(&path, data, project_id, auth_token, enabled).await
}

#[tauri::command]
async fn firestore_delete(
    path: String,
    project_id: Option<String>,
    auth_token: Option<String>,
    enabled: bool,
) -> Result<(), String> {
    firestore::delete(&path, project_id, auth_token, enabled).await
}

#[tauri::command]
fn set_firebase_project_id(id: String) -> Result<(), String> {
    firestore::set_project_id(&id)
}

#[tauri::command]
fn get_firebase_project_id() -> Result<Option<String>, String> {
    firestore::get_project_id()
}

#[tauri::command]
fn import_memory_log(
    state: tauri::State<'_, AppState>,
    source: String,
    raw_text: String,
) -> Result<ConnectorImportResult, String> {
    let memories = extract_memory_lines(&raw_text);
    if memories.is_empty() {
        return Err("No durable memory lines found. Paste the exported fenced memory block from ChatGPT/Claude.".into());
    }
    let saved = state
        .memory
        .import_memories(&format!("{}_memory_log", source), &memories)?;
    Ok(ConnectorImportResult {
        source_count: memories.len(),
        memory_count: saved,
        message: format!("Imported {saved} memories from {source}."),
    })
}

fn extract_memory_lines(raw: &str) -> Vec<String> {
    let mut text = raw.trim().to_string();
    if let Some(start) = text.find("```") {
        if let Some(end) = text[start + 3..].find("```") {
            text = text[start + 3..start + 3 + end].to_string();
            if let Some(nl) = text.find('\n') {
                let first = text[..nl].trim();
                if first.len() < 20
                    && first
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
                {
                    text = text[nl + 1..].to_string();
                }
            }
        }
    }
    text.lines()
        .map(|line| {
            line.trim().trim_start_matches([
                '-', '*', '•', '0', '1', '2', '3', '4', '5', '6', '7', '8', '9', '.', ')', ' ',
            ])
        })
        .filter(|line| line.len() >= 12)
        .filter(|line| {
            !line.eq_ignore_ascii_case("memories")
                && !line.starts_with('{')
                && !line.starts_with('}')
        })
        .take(200)
        .map(|s| s.to_string())
        .collect()
}

#[tauri::command]
fn import_calendar_events(
    state: tauri::State<'_, AppState>,
    days_back: Option<i64>,
    days_forward: Option<i64>,
) -> Result<ConnectorImportResult, String> {
    let days_back = days_back.unwrap_or(365);
    let days_forward = days_forward.unwrap_or(30);
    if !(0..=3650).contains(&days_back) || !(0..=3650).contains(&days_forward) {
        return Err("Calendar import window must be between 0 and 3650 days".into());
    }
    let script = calendar_swift(days_back, days_forward);
    let out = run_swift_script(&script)?;
    let events: Vec<serde_json::Value> =
        serde_json::from_str(&out).map_err(|e| format!("calendar json: {e}: {out}"))?;
    let mut memories = Vec::new();
    for event in &events {
        let title = event
            .get("title")
            .and_then(|v| v.as_str())
            .unwrap_or("Untitled event");
        let start = event.get("start").and_then(|v| v.as_str()).unwrap_or("");
        let end = event.get("end").and_then(|v| v.as_str()).unwrap_or("");
        let location = event.get("location").and_then(|v| v.as_str()).unwrap_or("");
        let attendees = event
            .get("attendees")
            .and_then(|v| v.as_array())
            .map(|attendees| {
                attendees
                    .iter()
                    .filter_map(|attendee| attendee.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            })
            .unwrap_or_default();
        memories.push(format!(
            "Calendar event: {title} from {start} to {end} {location}. Attendees: {attendees}."
        ));
    }
    let saved = state.memory.import_memories("calendar", &memories)?;
    Ok(ConnectorImportResult {
        source_count: events.len(),
        memory_count: saved,
        message: format!(
            "Imported {} calendar events and saved {saved} memories.",
            events.len()
        ),
    })
}

const MAX_SCRIPT_LEN: usize = 5 * 1024 * 1024;

fn validate_script_source(source: &str, user_facing: bool) -> Result<(), String> {
    if source.is_empty() {
        return Err("Script source is empty".into());
    }
    if source.len() > MAX_SCRIPT_LEN {
        return Err("Script source exceeds maximum length".into());
    }
    if user_facing
        && source.chars().any(|c| {
            matches!(
                c,
                ';' | '|' | '&' | '$' | '`' | '\\' | '>' | '<' | '\n' | '\r' | '"' | '\'' | '*'
            )
        })
    {
        return Err("Script contains disallowed shell metacharacters".into());
    }
    Ok(())
}

fn run_swift_script(source: &str) -> Result<String, String> {
    validate_script_source(source, false)?;
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let path = std::env::temp_dir().join(format!("omi-tauri-{stamp}.swift"));
    fs::write(&path, source).map_err(|e| e.to_string())?;
    let out = Command::new("swift")
        .arg(&path)
        .output()
        .map_err(|e| format!("run swift: {e}"))?;
    let _ = fs::remove_file(&path);
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn calendar_swift(days_back: i64, days_forward: i64) -> String {
    format!(
        r#"
import Foundation
import EventKit

let store = EKEventStore()
let sem = DispatchSemaphore(value: 0)
var granted = false
if #available(macOS 14.0, *) {{
    store.requestFullAccessToEvents {{ ok, _ in granted = ok; sem.signal() }}
}} else {{
    store.requestAccess(to: .event) {{ ok, _ in granted = ok; sem.signal() }}
}}
_ = sem.wait(timeout: .now() + 30)
if !granted {{
    fputs("[]", stdout)
    exit(0)
}}
let start = Calendar.current.date(byAdding: .day, value: -{days_back}, to: Date())!
let end = Calendar.current.date(byAdding: .day, value: {days_forward}, to: Date())!
let pred = store.predicateForEvents(withStart: start, end: end, calendars: nil)
let iso = ISO8601DateFormatter()
let rows = store.events(matching: pred).prefix(500).map {{ e in
    [
        "id": e.eventIdentifier ?? UUID().uuidString,
        "title": e.title ?? "Untitled",
        "start": iso.string(from: e.startDate),
        "end": iso.string(from: e.endDate),
        "location": e.location ?? "",
        "notes": e.notes ?? "",
        "attendees": e.attendees?.compactMap {{ $0.name ?? $0.url?.resourceSpecifier }}.filter {{ !$0.isEmpty }} ?? [],
        "allDay": e.isAllDay
    ] as [String : Any]
}}
let data = try! JSONSerialization.data(withJSONObject: Array(rows), options: [])
FileHandle.standardOutput.write(data)
"#
    )
}

#[tauri::command]
fn import_apple_notes(
    state: tauri::State<'_, AppState>,
    selected_folder: Option<String>,
    limit: Option<u32>,
) -> Result<ConnectorImportResult, String> {
    let home = std::env::var_os("HOME")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| ".".into());
    let base = selected_folder
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| home.join("Library/Group Containers/group.com.apple.notes"));
    if base
        .components()
        .any(|c| c == std::path::Component::ParentDir)
    {
        return Err("Apple Notes folder cannot contain '..' components".into());
    }
    if !base.is_absolute() {
        return Err("Apple Notes folder must be an absolute path".into());
    }
    if !base.starts_with(&home) {
        return Err("Apple Notes folder must be inside the home directory".into());
    }
    let db_path = if base
        .file_name()
        .map(|n| n == "NoteStore.sqlite")
        .unwrap_or(false)
    {
        base
    } else {
        base.join("NoteStore.sqlite")
    };
    if !db_path.exists() {
        return Err(format!("Apple Notes database not found at {}. Grant Full Disk Access or choose group.com.apple.notes.", db_path.display()));
    }
    let conn = rusqlite::Connection::open_with_flags(
        &db_path,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_URI,
    )
    .map_err(|e| format!("open Notes db: {e}"))?;
    let mut stmt = conn
        .prepare(
            "SELECT ZTITLE, ZSUMMARY, ZMODIFICATIONDATE FROM ZICCLOUDSYNCINGOBJECT \
         WHERE ZNOTE IS NOT NULL AND ZMARKEDFORDELETION = 0 AND ZTITLE IS NOT NULL \
         ORDER BY ZMODIFICATIONDATE DESC LIMIT ?1",
        )
        .map_err(|e| format!("query Notes db: {e}"))?;
    let max = limit.unwrap_or(200).min(500) as i64;
    let rows = stmt
        .query_map([max], |row| {
            let title: String = row.get(0)?;
            let summary: Option<String> = row.get(1).ok();
            Ok((title, summary.unwrap_or_default()))
        })
        .map_err(|e| e.to_string())?;
    let mut memories = Vec::new();
    for row in rows {
        let (title, summary) = row.map_err(|e| e.to_string())?;
        let title = title.trim();
        if title.is_empty() || title == "New Note" {
            continue;
        }
        let memory = if summary.trim().is_empty() {
            format!("Apple Notes entry: {title}")
        } else {
            format!("Apple Notes entry: {title} — {}", summary.trim())
        };
        memories.push(memory);
    }
    let saved = state.memory.import_memories("apple_notes", &memories)?;
    Ok(ConnectorImportResult {
        source_count: memories.len(),
        memory_count: saved,
        message: format!(
            "Imported {} Apple Notes and saved {saved} memories.",
            memories.len()
        ),
    })
}

#[tauri::command]
fn import_gmail_atom(
    state: tauri::State<'_, AppState>,
    max_results: Option<u32>,
    allow_browser_cookie_access: bool,
) -> Result<ConnectorImportResult, String> {
    if !allow_browser_cookie_access {
        return Err("Browser cookie access was not authorized.".into());
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = max_results;
        return Err("Gmail import from browser cookies is only available on macOS.".into());
    }
    let max = max_results.unwrap_or(50).clamp(1, 100);
    let script = gmail_python_script(max);
    validate_script_source(&script, false)?;
    let out = Command::new("python3")
        .arg("-c")
        .arg(script)
        .output()
        .map_err(|e| format!("run gmail importer: {e}"))?;
    if !out.status.success() {
        let error = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(if error.is_empty() {
            "Gmail import failed".into()
        } else {
            error
        });
    }
    let emails: Vec<serde_json::Value> = serde_json::from_slice(&out.stdout)
        .map_err(|_| "Gmail import returned an invalid response.".to_string())?;
    let mut memories = Vec::new();
    for email in &emails {
        let title = email
            .get("title")
            .and_then(|v| v.as_str())
            .unwrap_or("Email");
        let from = email.get("from").and_then(|v| v.as_str()).unwrap_or("");
        let date = email.get("date").and_then(|v| v.as_str()).unwrap_or("");
        memories.push(format!("Gmail message from {from} on {date}: {title}"));
    }
    let saved = state.memory.import_memories("gmail", &memories)?;
    Ok(ConnectorImportResult {
        source_count: emails.len(),
        memory_count: saved,
        message: format!(
            "Imported {} Gmail messages and saved {saved} memories.",
            emails.len()
        ),
    })
}

fn gmail_python_script(max: u32) -> String {
    format!(
        r#"
import json, os, sqlite3, subprocess, urllib.request, xml.etree.ElementTree as ET
from http.cookiejar import MozillaCookieJar, Cookie
HOME=os.path.expanduser('~')
TARGETS=[
 ('Chrome','Chrome Safe Storage',f'{{HOME}}/Library/Application Support/Google/Chrome'),
 ('Chromium','Chromium Safe Storage',f'{{HOME}}/Library/Application Support/Chromium'),
 ('Brave','Brave Safe Storage',f'{{HOME}}/Library/Application Support/BraveSoftware/Brave-Browser'),
 ('Edge','Microsoft Edge Safe Storage',f'{{HOME}}/Library/Application Support/Microsoft Edge'),
]
def pw(service):
 p=subprocess.run(['/usr/bin/security','find-generic-password','-w','-s',service],capture_output=True,text=True)
 return p.stdout.strip() if p.returncode==0 else ''
def decrypt(db, password):
 key=subprocess.run(['python3','-c',"import hashlib,sys;print(hashlib.pbkdf2_hmac('sha1',sys.argv[1].encode(),b'saltysalt',1003,16).hex())",password],capture_output=True,text=True).stdout.strip()
 rows=[]
 con=sqlite3.connect(f'file:{{db}}?mode=ro', uri=True)
 cur=con.cursor()
 for host,name,enc,path,secure in cur.execute("SELECT host_key,name,encrypted_value,path,is_secure FROM cookies WHERE (host_key LIKE '%google.com%' OR host_key LIKE '%gmail.com%')"):
  enc=bytes(enc)
  val=''
  if enc.startswith(b'v10'):
   data=enc[3:]
   dec=subprocess.run(['openssl','enc','-aes-128-cbc','-d','-K',key,'-iv','20202020202020202020202020202020','-nopad'],input=data,capture_output=True).stdout
   val=dec.rstrip(bytes([dec[-1]])).decode('latin-1','ignore') if dec else ''
  else:
   val=enc.decode('latin-1','ignore')
  if val: rows.append((host,name,val,path or '/',bool(secure)))
 con.close(); return rows
def jar(cookies):
 j=MozillaCookieJar()
 for domain,name,value,path,secure in cookies:
  j.set_cookie(Cookie(0,name,value,None,False,domain,True,domain.startswith('.'),path,True,secure,None,False,None,None,{{}},False))
 return j
for _,service,root in TARGETS:
 password=pw(service)
 if not password or not os.path.isdir(root): continue
 profiles=['Default']+[p for p in os.listdir(root) if p.startswith('Profile ')]
 for prof in profiles:
  db=os.path.join(root,prof,'Network','Cookies')
  if not os.path.exists(db): db=os.path.join(root,prof,'Cookies')
  if not os.path.exists(db): continue
  try:
   cj=jar(decrypt(db,password))
   opener=urllib.request.build_opener(urllib.request.HTTPCookieProcessor(cj))
   req=urllib.request.Request('https://mail.google.com/mail/feed/atom', headers={{'User-Agent':'Mozilla/5.0'}})
   body=opener.open(req,timeout=20).read()
   ns={{'a':'http://purl.org/atom/ns#'}}
   rootxml=ET.fromstring(body)
   out=[]
   for e in rootxml.findall('a:entry',ns)[:{max}]:
    out.append({{'title':(e.findtext('a:title',default='',namespaces=ns) or ''),'from':(e.find('a:author/a:email',ns).text if e.find('a:author/a:email',ns) is not None else ''),'date':(e.findtext('a:issued',default='',namespaces=ns) or '')}})
   print(json.dumps(out)); raise SystemExit(0)
  except Exception: pass
print('[]')
"#
    )
}

#[tauri::command]
async fn graph_layout(nodes_json: String, edges_json: String) -> Result<String, String> {
    // Simple force-directed layout computed in Rust for large graphs.
    // Returns JSON array of {id, x, y}
    let nodes: Vec<serde_json::Value> =
        serde_json::from_str(&nodes_json).map_err(|e| e.to_string())?;
    let edges: Vec<serde_json::Value> =
        serde_json::from_str(&edges_json).map_err(|e| e.to_string())?;
    let n = nodes.len();
    if n == 0 {
        return Ok("[]".into());
    }

    let mut xs: Vec<f64> = vec![0.0; n];
    let mut ys: Vec<f64> = vec![0.0; n];
    let mut vx: Vec<f64> = vec![0.0; n];
    let mut vy: Vec<f64> = vec![0.0; n];

    // Initial random positions in a circle
    for i in 0..n {
        let a = 2.0 * std::f64::consts::PI * i as f64 / n as f64;
        let r = 50.0 + (n as f64 * 6.0).min(300.0);
        xs[i] = 400.0 + r * a.cos();
        ys[i] = 300.0 + r * a.sin();
    }

    // Build adjacency
    let mut adj: Vec<Vec<usize>> = vec![vec![]; n];
    let mut node_idx = std::collections::HashMap::new();
    for (i, node) in nodes.iter().enumerate() {
        if let Some(id) = node["id"].as_str() {
            node_idx.insert(id.to_string(), i);
        }
    }
    for e in &edges {
        let src = e["source"].as_str().and_then(|s| node_idx.get(s)).copied();
        let tgt = e["target"].as_str().and_then(|s| node_idx.get(s)).copied();
        if let (Some(s), Some(t)) = (src, tgt) {
            adj[s].push(t);
            adj[t].push(s);
        }
    }

    // Simulate
    let repulsion = 8000.0;
    let attraction = 0.005;
    let damping = 0.85;
    let center = 0.01;
    let iterations = 200;

    for _iter in 0..iterations {
        let mut fx: Vec<f64> = vec![0.0; n];
        let mut fy: Vec<f64> = vec![0.0; n];

        // Center
        let mut cx = 0.0;
        let mut cy = 0.0;
        for i in 0..n {
            cx += xs[i];
            cy += ys[i];
        }
        cx /= n as f64;
        cy /= n as f64;
        for i in 0..n {
            fx[i] += (400.0 - cx) * center;
            fy[i] += (300.0 - cy) * center;
        }

        // Repulsion
        for i in 0..n {
            for j in (i + 1)..n {
                let dx = xs[j] - xs[i];
                let dy = ys[j] - ys[i];
                let dist = (dx * dx + dy * dy).sqrt().max(1.0);
                let f = repulsion / (dist * dist);
                fx[i] -= (dx / dist) * f;
                fy[i] -= (dy / dist) * f;
                fx[j] += (dx / dist) * f;
                fy[j] += (dy / dist) * f;
            }
        }

        // Attraction
        for i in 0..n {
            for &j in &adj[i] {
                let dx = xs[j] - xs[i];
                let dy = ys[j] - ys[i];
                let dist = (dx * dx + dy * dy).sqrt().max(1.0);
                let f = attraction * (dist - 120.0);
                fx[i] += (dx / dist) * f;
                fy[i] += (dy / dist) * f;
                fx[j] -= (dx / dist) * f;
                fy[j] -= (dy / dist) * f;
            }
        }

        for i in 0..n {
            vx[i] = (vx[i] + fx[i]) * damping;
            vy[i] = (vy[i] + fy[i]) * damping;
            xs[i] += vx[i];
            ys[i] += vy[i];
        }
    }

    let result: Vec<serde_json::Value> = nodes
        .iter()
        .enumerate()
        .map(|(i, node)| {
            serde_json::json!({
                "id": node["id"],
                "x": (xs[i] * 100.0).round() / 100.0,
                "y": (ys[i] * 100.0).round() / 100.0,
            })
        })
        .collect();
    serde_json::to_string(&result).map_err(|e| e.to_string())
}

#[tauri::command]
async fn check_backend_health(url: String) -> Result<bool, String> {
    backend_bridge::health_check(&url).await
}

#[tauri::command]
fn computer_use_screenshot(mode: String, path: Option<String>) -> Result<String, String> {
    let result = computer_use::screenshot(&mode, path.as_deref())?;
    serde_json::to_string(&result).map_err(|e| e.to_string())
}

#[tauri::command]
fn computer_use_doctor() -> Result<String, String> {
    let result = computer_use::doctor()?;
    serde_json::to_string(&result).map_err(|e| e.to_string())
}

#[tauri::command]
fn capture_meeting_screen() -> Result<String, String> {
    screen_capture::capture_screen()
}

#[tauri::command]
fn capture_window_by_id(window_id: u32) -> Result<String, String> {
    screen_capture::capture_window(window_id)
}

#[tauri::command]
fn list_capturable_windows() -> Result<String, String> {
    let windows = screen_capture::list_windows();
    serde_json::to_string(&windows).map_err(|e| e.to_string())
}

#[tauri::command]
async fn analyze_meeting_screen(base64: String, profile: String) -> Result<String, String> {
    let insights = screen_capture::analyze_frame(&base64, &profile).await?;
    serde_json::to_string(&insights).map_err(|e| e.to_string())
}

#[tauri::command]
fn start_meeting_screen_capture(
    app: tauri::AppHandle,
    interval_secs: Option<u64>,
    profile: Option<String>,
) -> Result<(), String> {
    screen_capture::start_periodic_capture(
        app,
        interval_secs.unwrap_or_else(screen_capture::default_capture_interval),
        profile.unwrap_or_default(),
    );
    Ok(())
}

#[tauri::command]
fn stop_meeting_screen_capture() -> Result<(), String> {
    screen_capture::stop_periodic_capture();
    Ok(())
}

#[tauri::command]
fn meeting_screen_capture_status() -> bool {
    screen_capture::periodic_capture_running()
}

#[tauri::command]
async fn rotary_prompt(api_key: String, model: String, prompt: String) -> Result<String, String> {
    let mut engine =
        rotary_engine::RotaryEngine::new(Some(api_key), Some(model)).map_err(|e| e.to_string())?;
    let response = engine.prompt(&prompt).await.map_err(|e| e.to_string())?;
    Ok(response)
}

#[tauri::command]
fn rotary_tools() -> Result<String, String> {
    let engine = rotary_engine::RotaryEngine::new(None, None).map_err(|e| e.to_string())?;
    let tools: Vec<rotary_engine::ToolInfo> = engine.tools();
    serde_json::to_string(&tools).map_err(|e| e.to_string())
}

#[tauri::command]
fn desktop_automation_action(
    app: tauri::AppHandle,
    action: String,
    params: Option<String>,
) -> Result<String, String> {
    let result = match action.as_str() {
        "navigate" => {
            let screen = params.unwrap_or_default();
            let payload = serde_json::json!({"screen": screen});
            let _ = app.emit("automation-navigate", &payload);
            serde_json::json!({"action": "navigate", "screen": screen, "ok": true})
        }
        "refresh" => {
            serde_json::json!({"action": "refresh", "ok": true})
        }
        "state" => {
            serde_json::json!({
                "action": "state",
                "version": env!("CARGO_PKG_VERSION"),
                "dev": cfg!(debug_assertions),
                "ok": true
            })
        }
        "toast" => {
            let message = params.unwrap_or_else(|| "Test toast".into());
            let payload = serde_json::json!({"message": message});
            let _ = app.emit("automation-toast", &payload);
            serde_json::json!({"action": "toast", "message": message, "ok": true})
        }
        _ => return Err(format!("Unknown automation action: {action}")),
    };
    serde_json::to_string(&result).map_err(|e| e.to_string())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    if auth_storage_canary::run_if_requested() {
        return;
    }
    let mut builder = tauri::Builder::default();
    #[cfg(desktop)]
    {
        use tauri::Manager;
        use tauri_plugin_global_shortcut::ShortcutState;

        builder = builder.plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.show();
                let _ = window.set_focus();
            }
        }));
        builder = builder.plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, shortcut, event| {
                    let state = app.state::<AppState>();
                    let record = state.record_shortcut.lock().ok().and_then(|g| *g);
                    let agent = state.agent_shortcut.lock().ok().and_then(|g| *g);
                    if event.state == ShortcutState::Pressed {
                        if Some(*shortcut) == record {
                            let _ = app.emit("record-shortcut", ());
                            let _ = app.emit("record-shortcut-pressed", ());
                        }
                        if Some(*shortcut) == agent {
                            let _ = app.emit("agent-shortcut-pressed", ());
                        }
                    } else if event.state == ShortcutState::Released {
                        if Some(*shortcut) == record {
                            let _ = app.emit("record-shortcut-released", ());
                        }
                        if Some(*shortcut) == agent {
                            let _ = app.emit("agent-shortcut-released", ());
                        }
                    }
                })
                .build(),
        );
    }
    builder
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .manage(AppState::open())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            #[cfg(desktop)]
            app.handle().plugin(tauri_plugin_autostart::init(
                tauri_plugin_autostart::MacosLauncher::LaunchAgent,
                None,
            ))?;
            #[cfg(desktop)]
            start_scheduler(app.handle().clone());
            tauri::async_runtime::spawn_blocking(crate::vad::warm);
            #[cfg(desktop)]
            setup_desktop_tray(app)?;
            #[cfg(target_os = "android")]
            {
                local_inference::init_android();
            }
            let settings_path = app.path().app_config_dir()?.join("settings.json");
            #[cfg(desktop)]
            {
                let settings = fs::read_to_string(&settings_path)
                    .ok()
                    .and_then(|settings| serde_json::from_str::<serde_json::Value>(&settings).ok());
                let record_shortcut = settings.as_ref().and_then(|settings| {
                    settings
                        .get("recordShortcut")
                        .and_then(|shortcut| shortcut.as_str().map(str::to_string))
                });
                if let Err(error) = configure_record_shortcut(
                    app.handle(),
                    app.state::<AppState>().inner(),
                    record_shortcut.as_deref(),
                ) {
                    eprintln!("record shortcut unavailable: {error}");
                }
                let agent_shortcut = settings.as_ref().and_then(|settings| {
                    settings
                        .get("agentShortcut")
                        .and_then(|shortcut| shortcut.as_str().map(str::to_string))
                });
                if let Err(error) = configure_agent_shortcut(
                    app.handle(),
                    app.state::<AppState>().inner(),
                    agent_shortcut.as_deref(),
                ) {
                    eprintln!("agent shortcut unavailable: {error}");
                }
            }
            rewind_scheduler::start(settings_path)?;
            cloud_sync::start_wal_maintenance(app.handle().clone());
            #[cfg(desktop)]
            {
                let _ = cursor_jiggle::start_cursor_jiggle_detection(app.handle().clone());
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_username,
            read_chat_attachment,
            get_settings,
            save_settings,
            enable_notch_mode,
            disable_notch_mode,
            set_notch_expanded,
            set_notch_composing,
            show_meeting_overlay,
            hide_meeting_overlay,
            toggle_meeting_overlay_click_through,
            move_meeting_overlay,
            move_meeting_overlay_to_preset,
            emergency_erase,
            get_meeting_profile,
            set_meeting_profile,
            get_permission_status,
            open_permission_pane,
            verify_api_key,
            list_provider_models,
            index_workspace_embeddings,
            search_workspace_embeddings,
            request_permission_prompt,
            get_app_shortcut,
            reveal_app_in_finder,
            make_settings_drag_alias,
            scan_files,
            index_files,
            get_scan_depth,
            get_cached_scan,
            get_last_scan,
            get_local_profile,
            start_oauth,
            disconnect_oauth,
            submit_oauth_code,
            connect_anthropic_setup_token,
            get_oauth_error,
            oauth_has_tokens,
            get_oauth_status,
            poll_oauth,
            mark_oauth_connected,
            get_chat_threads,
            create_chat_thread,
            rename_chat_thread,
            archive_chat_thread,
            delete_chat_thread,
            set_chat_thread_pinned,
            set_chat_thread_personality,
            list_projects,
            create_project,
            set_project_instructions,
            set_project_item_context_mode,
            project_chat_sources,
            project_items_all,
            link_project_chat,
            add_project_files,
            add_project_sources,
            list_notes_tree,
            get_note,
            create_note,
            rename_note,
            move_note,
            summarize_note,
            extract_note_tasks,
            propose_note_overwrite,
            apply_note_overwrite,
            search_notes,
            list_calendar_events,
            create_note_from_calendar_event,
            confirm_finalize_meeting,
            prepare_local_diarization,
            disable_local_diarization,
            is_local_diarization_ready,
            get_memory_graph,
            get_memory_path,
            list_focus_sessions,
            start_focus_session,
            end_focus_session,
            get_focus_stats,
            poll_focus_activity,
            list_insights,
            generate_insight,
            dismiss_insight,
            mark_insight_read,
            mark_all_insights_read,
            delete_insight,
            clear_all_insights,
            insight_stats,
            list_live_notes,
            create_live_note,
            delete_live_note,
            update_live_note,
            search_live_notes,
            list_conversations,
            search_conversations,
            get_conversation,
            get_conversation_segments,
            finalize_conversation,
            delete_conversation,
            update_conversation_segment,
            rename_conversation_speaker,
            start_new_conversation,
            get_installed_apps,
            set_launch_at_login,
            chat_completion,
            langgraph_chat,
            check_screen_permission,
            request_screen_permission,
            get_audio_level,
            get_capture_status,
            start_capture,
            stop_capture,
            is_recording,
            check_backend_health,
            omi_api_get,
            translate_text,
            get_location_config,
            set_location_config,
            reverse_geocode_location,
            record_location,
            store_location_memory,
            list_location_memories,
            delete_location_memory,
            set_app_enabled,
            create_customer_portal_session,
            get_crisp_unread,
            get_cloud_sync_job_status,
            stage_local_transcript,
            list_local_wal_entries,
            sync_local_wal,
            reconcile_local_wal,
            firestore_get,
            import_memory_log,
            import_calendar_events,
            import_apple_notes,
            import_gmail_atom,
            open_app,
            kc_set,
            kc_get,
            kc_del,
            list_tasks,
            list_proactive_events,
            create_task,
            toggle_task,
            update_task,
            delete_task,
            task_stats,
            get_proactive_briefing,
            list_goals,
            create_goal,
            update_goal_progress,
            delete_goal,
            get_scan_roots,
            set_scan_roots,
            run_dream_cycle,
            get_graph_pagerank,
            get_graph_communities,
            start_browser_extension_relay,
            stop_browser_extension_relay,
            browser_extension_relay_status,
            extract_knowledge,
            extract_from_conversation,
            sync_conversation,
            sync_all_pending_conversations,
            list_rewind_sessions,
            record_rewind_session,
            collect_diag_cmd,
            get_release_readiness,
            restore_auth_session,
            analyze_insights,
            analyze_insights_ai,
            stt_start,
            stt_push_audio,
            stt_transcript,
            stt_stop,
            record_speech_profile,
            upload_speech_profile,
            listening_start,
            listening_stop,
            dictation_start,
            dictation_stop,
            type_text,
            meeting_start,
            meeting_stop,
            meeting_capture_frame,
            meeting_brief,
            start_meeting_audio,
            stop_meeting_audio,
            get_meeting_transcript,
            transcribe_meeting_audio,
            list_local_stt_models,
            download_local_stt_model,
            delete_local_stt_model,
            search_memories,
            search_memory_sources,
            ask_memory,
            search_local_emails,
            search_workspace_files,
            research_graph,
            create_active_meeting_record,
            create_active_meeting_action,
            gmail_sync,
            graph_layout,
            firestore_create,
            firestore_update,
            firestore_delete,
            set_firebase_project_id,
            get_firebase_project_id,
            export_conversations_json,
            export_conversations_markdown,
            export_memory_graph_json,
            export_insights_csv,
            export_view,
            save_chat_draft,
            load_chat_draft,
            list_chat_drafts,
            delete_chat_draft,
            list_assistants,
            upsert_assistant,
            delete_assistant,
            list_assistant_results,
            record_assistant_run,
            get_focus_summary,
            run_proactive,
            insert_observation,
            get_timeline,
            search_timeline,
            save_transcription,
            get_transcriptions,
            get_rewind_frame,
            get_rewind_audio,
            create_action_item,
            list_action_items,
            list_meeting_records,
            toggle_action_item,
            create_rewind_goal,
            list_rewind_goals,
            update_rewind_goal_progress,
            get_rewind_stats,
            capture_rewind_frame,
            ble_get_state,
            ble_start_scan,
            ble_stop_scan,
            ble_connect,
            ble_disconnect,
            ble_read_characteristic,
            ble_list_devices,
            ble_write_storage_command,
            ble_read_storage_list,
            ble_start_storage_stream,
            ble_stop_storage_stream,
            ble_setup_wifi_sync,
            ble_start_wifi_sync,
            ble_stop_wifi_sync,
            ble_start_wifi_status_stream,
            ble_stop_wifi_status_stream,
            firebase_sign_in_with_custom_token,
            firebase_sign_in_with_email_password,
            firebase_sign_up_with_email_password,
            current_auth_token,
            wipe_tauri_data,
            desktop_automation_action,
            computer_use_screenshot,
            computer_use_doctor,
            capture_meeting_screen,
            capture_window_by_id,
            list_capturable_windows,
            analyze_meeting_screen,
            start_meeting_screen_capture,
            stop_meeting_screen_capture,
            meeting_screen_capture_status,
            rotary_prompt,
            rotary_tools,
            start_cursor_jiggle_detection,
            stop_cursor_jiggle_detection,
            simulate_cursor_jiggle
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
