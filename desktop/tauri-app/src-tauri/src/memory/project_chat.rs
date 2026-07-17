use std::collections::HashSet;

use super::MemoryDb;
use rusqlite::params;
use serde::Serialize;

const MAX_ITEM_CHARS: usize = 1_600;

#[derive(Serialize, Clone, Debug)]
pub struct ProjectChatSource {
    pub id: String,
    pub title: String,
    pub source_type: String,
    pub content: String,
    pub context_mode: String,
    pub used: bool,
}

impl MemoryDb {
    pub fn project_chat_sources(
        &self,
        project_id: &str,
        query: &str,
        limit: usize,
    ) -> Result<Vec<ProjectChatSource>, String> {
        if limit == 0 {
            return Ok(Vec::new());
        }

        let retrieved: HashSet<String> = if query.trim().is_empty() {
            HashSet::new()
        } else {
            self.search_memories(query, 16)?
                .into_iter()
                .filter_map(|(slug, _, _)| slug.strip_prefix("project-item-").map(str::to_owned))
                .collect()
        };

        let terms: Vec<String> = query
            .to_lowercase()
            .split_whitespace()
            .filter(|term| term.len() > 2)
            .map(str::to_owned)
            .collect();

        let conn = self.conn.lock().map_err(|e| e.to_string())?;

        let (project_title, instructions) = match conn.query_row(
            "SELECT id, title, instructions FROM projects WHERE id = ?1",
            params![project_id],
            |row| Ok((row.get::<_, String>(1)?, row.get::<_, String>(2)?)),
        ) {
            Ok(t) => t,
            Err(rusqlite::Error::QueryReturnedNoRows) => return Ok(Vec::new()),
            Err(e) => return Err(e.to_string()),
        };

        let mut stmt = conn
            .prepare(
                "SELECT id, title, content, source_type, context_mode FROM project_items WHERE project_id = ?1",
            )
            .map_err(|e| e.to_string())?;
        let mut sources: Vec<ProjectChatSource> = stmt
            .query_map(params![project_id], |row| {
                Ok(ProjectChatSource {
                    id: row.get(0)?,
                    title: row.get(1)?,
                    content: row.get(2)?,
                    source_type: row.get(3)?,
                    context_mode: row.get(4)?,
                    used: false,
                })
            })
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        drop(stmt);

        for source in &mut sources {
            source.used = match source.context_mode.as_str() {
                "always" => true,
                "exclude" => false,
                _ => {
                    source.content.chars().count() <= MAX_ITEM_CHARS
                        || retrieved.contains(&source.id)
                        || terms.iter().any(|term| {
                            source.title.to_lowercase().contains(term)
                                || source.content.to_lowercase().contains(term)
                        })
                }
            };
        }

        let instructions = instructions.trim().to_string();
        if !instructions.is_empty() {
            sources.push(ProjectChatSource {
                id: project_id.to_string(),
                title: project_title,
                source_type: "project".to_string(),
                content: instructions,
                context_mode: "always".to_string(),
                used: true,
            });
        }

        sources.sort_by(|a, b| {
            let used_order = b.used.cmp(&a.used);
            used_order.then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
        });
        sources.truncate(limit);

        Ok(sources)
    }

    pub fn project_items_all(&self, project_id: &str) -> Result<Vec<ProjectChatSource>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare(
                "SELECT id, title, content, source_type, context_mode FROM project_items WHERE project_id = ?1 ORDER BY title",
            )
            .map_err(|e| e.to_string())?;
        let mut sources: Vec<ProjectChatSource> = stmt
            .query_map(params![project_id], |row| {
                Ok(ProjectChatSource {
                    id: row.get(0)?,
                    title: row.get(1)?,
                    content: row.get(2)?,
                    source_type: row.get(3)?,
                    context_mode: row.get(4)?,
                    used: false,
                })
            })
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        drop(stmt);

        sources.sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase()));
        Ok(sources)
    }
}

#[tauri::command]
pub fn project_chat_sources(
    state: tauri::State<'_, crate::AppState>,
    project_id: String,
    query: Option<String>,
    limit: Option<usize>,
) -> Result<Vec<ProjectChatSource>, String> {
    state.memory.project_chat_sources(
        &project_id,
        query.as_deref().unwrap_or(""),
        limit.unwrap_or(24),
    )
}

#[tauri::command]
pub fn project_items_all(
    state: tauri::State<'_, crate::AppState>,
    project_id: String,
) -> Result<Vec<ProjectChatSource>, String> {
    state.memory.project_items_all(&project_id)
}
