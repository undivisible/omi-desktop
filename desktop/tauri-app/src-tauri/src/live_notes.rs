//! Live Notes — real-time notes stored in live_notes table.
//! CRUD with FTS-like search. Each note has text + source tag.

use crate::memory::{LiveNote, MemoryDb};

pub fn list_notes(memory: &MemoryDb, limit: usize) -> Vec<LiveNote> {
    memory.list_live_notes(limit).unwrap_or_default()
}

pub fn create_note(memory: &MemoryDb, text: &str, source: &str) -> Result<LiveNote, String> {
    memory.create_live_note(text, source)
}

pub fn delete_note(memory: &MemoryDb, id: i64) -> Result<(), String> {
    memory.delete_live_note(id)
}

pub fn update_note(memory: &MemoryDb, id: i64, text: &str) -> Result<(), String> {
    memory.update_live_note(id, text)
}

pub fn search_notes(memory: &MemoryDb, query: &str, limit: usize) -> Vec<LiveNote> {
    memory.search_live_notes(query, limit).unwrap_or_default()
}
