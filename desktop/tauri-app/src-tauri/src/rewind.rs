//! Rewind session replay — screen recording timeline stored in memory graph.
//! Each rewind session is a page with timeline entries for frames/segments.

use serde::{Deserialize, Serialize};
use std::sync::{LazyLock, Mutex};

use crate::memory::MemoryDb;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RewindSession {
    pub id: String,
    pub title: String,
    pub started_at: String,
    pub duration_secs: f64,
    pub frame_count: usize,
    pub app_name: String,
}

static SESSIONS: LazyLock<Mutex<Vec<RewindSession>>> = LazyLock::new(|| Mutex::new(Vec::new()));

/// List rewind sessions from memory graph.
pub fn list_sessions(memory: &MemoryDb) -> Vec<RewindSession> {
    // Try graph-based sessions first
    if let Ok(pages) = memory.brain().list_pages(Some("rewind-"), 50) {
        let sessions: Vec<RewindSession> = pages
            .iter()
            .filter_map(|p| {
                let parts: Vec<&str> = p.slug.splitn(3, '-').collect();
                if parts.len() < 3 {
                    return None;
                }
                Some(RewindSession {
                    id: p.slug.clone(),
                    title: p.title.clone(),
                    started_at: p.updated_at.clone(),
                    duration_secs: 0.0,
                    frame_count: 0,
                    app_name: String::new(),
                })
            })
            .collect();
        if !sessions.is_empty() {
            return sessions;
        }
    }
    // Fallback: in-memory sessions
    SESSIONS.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// Record a new rewind session.
pub fn record_session(memory: &MemoryDb, title: &str, app_name: &str) -> Result<String, String> {
    let id = format!("rewind-{}", chrono::Utc::now().timestamp());
    let now = chrono::Utc::now().to_rfc3339();
    memory
        .brain()
        .put_page(&id, title, "rewind_session", "", "rewind")
        .map_err(|e| e.to_string())?;
    memory
        .brain()
        .add_tag(&id, "rewind")
        .map_err(|e| e.to_string())?;
    if !app_name.is_empty() {
        memory
            .brain()
            .add_link(&id, &format!("app-rewind-{app_name}"), "recorded_on")
            .ok();
    }
    let mut sessions = SESSIONS.lock().unwrap_or_else(|e| e.into_inner());
    sessions.push(RewindSession {
        id: id.clone(),
        title: title.into(),
        started_at: now,
        duration_secs: 0.0,
        frame_count: 0,
        app_name: app_name.into(),
    });
    Ok(id)
}
