//! gbrain-backed memory store at ~/.omi/memory.db
//! Graph nodes/edges → BrainEngine pages/links + FTS.
//! Chat history → custom SQLite table (same DB).

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use gbrain::BrainEngine;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Task {
    pub id: String,
    pub title: String,
    pub description: String,
    pub category: String,
    pub status: String,
    pub priority: String,
    pub due_date: Option<String>,
    pub tags: Vec<String>,
    pub created_at: String,
    pub updated_at: String,
}

pub struct TaskUpdate {
    pub title: Option<String>,
    pub description: Option<String>,
    pub category: Option<String>,
    pub priority: Option<String>,
    pub due_date: Option<String>,
    pub tags: Option<Vec<String>>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Goal {
    pub id: String,
    pub title: String,
    pub description: String,
    pub goal_type: String,
    pub target: f64,
    pub min_val: Option<f64>,
    pub max_val: Option<f64>,
    pub progress: f64,
    pub status: String,
    pub linked_task_ids: Vec<String>,
    pub reasoning: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct FocusSession {
    pub id: i64,
    pub name: String,
    pub started_at: String,
    pub ended_at: Option<String>,
    pub duration_secs: Option<i64>,
    pub app_tracked: Vec<String>,
    pub note: String,
}

fn default_confidence() -> f64 {
    1.0
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct MemoryNode {
    pub id: String,
    pub label: String,
    pub node_type: String,
    #[serde(default)]
    pub created_at: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct MemoryEdge {
    pub source: String,
    pub target: String,
    pub label: String,
    #[serde(default = "default_confidence")]
    pub confidence: f64,
    #[serde(default)]
    pub created_at: String,
    #[serde(default)]
    pub origin: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct ChatMessage {
    pub sender: String,
    pub text: String,
    pub timestamp: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct ChatThread {
    pub id: String,
    pub title: String,
    pub updated_at: String,
    pub archived: bool,
    pub pinned: bool,
    pub personality: String,
    #[serde(default)]
    pub is_companion: bool,
    pub messages: Vec<ChatMessage>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Project {
    pub id: String,
    pub name: String,
    pub instructions: String,
    pub created_at: String,
    pub updated_at: String,
    pub files: Vec<ProjectItem>,
    pub sources: Vec<ProjectItem>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct ProjectItem {
    pub id: String,
    pub project_id: String,
    pub title: String,
    pub content: String,
    pub source_type: String,
    pub context_mode: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Conversation {
    pub id: String,
    pub title: String,
    pub started_at: String,
    pub ended_at: Option<String>,
    pub duration_secs: u64,
    pub speaker_count: usize,
    pub status: String,
    pub source: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub snippet: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub score: Option<f32>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct ConversationSegment {
    pub id: u64,
    pub speaker_index: usize,
    pub speaker_label: Option<String>,
    pub text: String,
    pub start_secs: f64,
    pub end_secs: Option<f64>,
    pub is_user: bool,
    pub person_id: Option<String>,
}

pub struct MemoryDb {
    pub(crate) brain: BrainEngine,
    pub(crate) conn: Mutex<Connection>,
}

pub(crate) fn omi_dir() -> PathBuf {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    home.join(".omi-tauri")
}

/// Verify that a directory resolved from `~/.omi-tauri` has not been replaced
/// by a symlink pointing outside the home directory. Call after `create_dir_all`.
pub(crate) fn verify_omi_dir_within_home(dir: &Path) -> Result<(), String> {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    let canonical_home = std::fs::canonicalize(&home).unwrap_or(home);
    let canonical_dir =
        std::fs::canonicalize(dir).map_err(|e| format!("omi dir canonicalize: {e}"))?;
    if !canonical_dir.starts_with(&canonical_home) {
        return Err(format!(
            "omi data directory resolved outside home: {}",
            canonical_dir.display()
        ));
    }
    Ok(())
}

pub(crate) fn db_path() -> PathBuf {
    omi_dir().join("memory.db")
}

pub(crate) fn slugify(s: &str) -> String {
    s.chars()
        .map(|c| {
            if c.is_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect::<String>()
        .trim_matches('-')
        .chars()
        .take(48)
        .collect()
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct LiveNote {
    pub id: i64,
    pub text: String,
    pub source: String,
    pub created_at: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Note {
    pub path: String,
    pub title: String,
    pub body: String,
    pub summary: String,
    pub source: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct NoteTreeNode {
    pub path: String,
    pub title: String,
    pub summary: String,
    pub source: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct NoteNotebook {
    pub name: String,
    pub color: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct NoteSearchHit {
    pub note: NoteTreeNode,
    pub score: f32,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct NoteOverwriteProposal {
    pub path: String,
    pub title: String,
    pub expected_old_body: String,
    pub proposed_body: String,
    pub summary: String,
    pub diff: String,
}

#[derive(Serialize, Clone, Debug)]
pub struct CalendarEvent {
    pub slug: String,
    pub title: String,
    pub start: String,
    pub end: String,
    pub body: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct StoredInsight {
    pub id: String,
    pub insight_text: String,
    pub headline: Option<String>,
    pub reasoning: Option<String>,
    pub category: String,
    pub source_app: String,
    pub confidence: f64,
    pub context_summary: String,
    pub current_activity: String,
    pub created_at: String,
    pub is_read: bool,
    pub is_dismissed: bool,
}

#[derive(Serialize, Clone, Debug)]
pub struct MeetingBrief {
    pub title: String,
    pub context: Vec<String>,
    pub people: Vec<String>,
    #[serde(default)]
    pub research: Vec<String>,
    #[serde(default)]
    pub summary: Option<String>,
}

#[derive(Serialize, Clone, Debug)]
pub struct MemorySearchHit {
    pub id: String,
    pub title: String,
    pub score: f32,
}
