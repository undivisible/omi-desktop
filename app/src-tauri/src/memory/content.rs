use super::*;
use crate::backend_bridge::{ChatMsg, ChatRequest};
use crate::memory::structs::{slugify, MeetingBrief};
use chrono::Utc;
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

fn conversation_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Conversation> {
    Ok(Conversation {
        id: row.get(0)?,
        title: row.get(1)?,
        started_at: row.get(2)?,
        ended_at: row.get(3)?,
        duration_secs: row.get::<_, i64>(4)? as u64,
        speaker_count: row.get::<_, i64>(5)? as usize,
        status: row.get(6)?,
        source: row.get(7)?,
        snippet: None,
        score: None,
    })
}

impl MemoryDb {
    pub fn meeting_brief(&self, title: &str) -> Result<MeetingBrief, String> {
        let title = title.trim();
        let terms: Vec<String> = title
            .split(|c: char| !c.is_alphanumeric())
            .map(str::to_lowercase)
            .filter(|term| term.len() >= 3 && !matches!(term.as_str(), "meeting" | "call" | "sync"))
            .collect();
        if terms.is_empty() {
            let mut brief = MeetingBrief {
                title: title.to_string(),
                context: Vec::new(),
                people: Vec::new(),
                research: Vec::new(),
                summary: None,
            };
            enrich_meeting_brief_with_research(&mut brief);
            return Ok(brief);
        }
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut statement = conn.prepare("SELECT title, body FROM pages WHERE tenant_id = 'default' AND deleted = 0 AND source IN ('calendar', 'local', 'capture') ORDER BY updated_at DESC LIMIT 200").map_err(|e| e.to_string())?;
        let rows = statement
            .query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })
            .map_err(|e| e.to_string())?;
        let mut brief =
            meeting_brief_from_pages(title, &terms, rows.filter_map(Result::ok).collect());
        enrich_meeting_brief_with_research(&mut brief);
        Ok(brief)
    }

    pub fn list_calendar_events(
        &self,
        days_back: i64,
        days_forward: i64,
    ) -> Result<Vec<CalendarEvent>, String> {
        let items = self
            .brain()
            .list_pages(Some("mem-calendar-"), 500)
            .map_err(|e| e.to_string())?;
        let now = Utc::now();
        let start_window = now - chrono::Duration::days(days_back);
        let end_window = now + chrono::Duration::days(days_forward);
        let mut events = Vec::new();
        for item in items {
            let Some(page) = self
                .brain()
                .get_page(&item.slug)
                .map_err(|e| e.to_string())?
            else {
                continue;
            };
            let Some((title, start, end)) = crate::proactive::parse_calendar_event(&page.title)
            else {
                continue;
            };
            if end < start_window || start > end_window {
                continue;
            }
            events.push(CalendarEvent {
                slug: page.slug,
                title: title.to_string(),
                start: start.to_rfc3339(),
                end: end.to_rfc3339(),
                body: page.body,
            });
        }
        events.sort_by(|a, b| a.start.cmp(&b.start));
        Ok(events)
    }

    pub fn create_note_from_calendar_event(&self, slug: &str) -> Result<Note, String> {
        let page = self
            .brain()
            .get_page(slug)
            .map_err(|e| e.to_string())?
            .ok_or_else(|| "calendar event not found".to_string())?;
        let (title, start, end) = crate::proactive::parse_calendar_event(&page.title)
            .ok_or_else(|| "calendar event title is not in the expected format".to_string())?;
        let path = format!("calendar/{}.md", crate::memory::structs::slugify(title));
        let body = format!(
            "# {}\n\n- **Start:** {}\n- **End:** {}\n\n{}",
            title,
            start.to_rfc3339(),
            end.to_rfc3339(),
            page.body
        );
        let summary = format!(
            "Calendar event from {} to {}",
            start.format("%Y-%m-%d %H:%M"),
            end.format("%Y-%m-%d %H:%M")
        );
        self.create_note(&path, title, &body, Some(&summary), "calendar")
    }

    pub fn recent_node_labels(&self, limit: usize) -> Result<Vec<String>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare(
                "SELECT title FROM pages
                 WHERE tenant_id = 'default' AND deleted = 0 AND slug NOT IN ('user', 'omi')
                 ORDER BY updated_at DESC LIMIT ?1",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([limit as i64], |row| row.get::<_, String>(0))
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())
    }

    pub fn list_nodes(
        &self,
        limit: Option<usize>,
        offset: Option<usize>,
    ) -> Result<Vec<MemoryNode>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let limit = limit.unwrap_or(9999);
        let offset = offset.unwrap_or(0);
        let mut stmt = conn
            .prepare(
                "SELECT slug, title, page_type, updated_at FROM pages
                 WHERE tenant_id = 'default' AND deleted = 0
                 ORDER BY updated_at DESC LIMIT ?1 OFFSET ?2",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![limit as i64, offset as i64], |row| {
                Ok(MemoryNode {
                    id: row.get(0)?,
                    label: row.get(1)?,
                    node_type: row.get(2)?,
                    created_at: row.get(3)?,
                })
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())
    }

    pub fn list_edges(&self) -> Result<Vec<MemoryEdge>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare("SELECT from_slug, to_slug, rel FROM links WHERE tenant_id='default'")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| {
                Ok(MemoryEdge {
                    source: r.get(0)?,
                    target: r.get(1)?,
                    label: r.get(2)?,
                    confidence: 1.0,
                    created_at: String::new(),
                    origin: String::new(),
                })
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())
    }

    pub fn list_edges_for_nodes(&self, ids: &[&str]) -> Result<Vec<MemoryEdge>, String> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let placeholders: String = ids.iter().map(|_| "?").collect::<Vec<_>>().join(",");
        let sql = format!(
            "SELECT from_slug, to_slug, rel FROM links
             WHERE tenant_id = 'default'
               AND (from_slug IN ({placeholders}) OR to_slug IN ({placeholders}))"
        );
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn.prepare(&sql).map_err(|e| e.to_string())?;
        let params: Vec<&dyn rusqlite::ToSql> = ids
            .iter()
            .chain(ids.iter())
            .map(|id| id as &dyn rusqlite::ToSql)
            .collect();
        let rows = stmt
            .query_map(&params[..], |r| {
                Ok(MemoryEdge {
                    source: r.get(0)?,
                    target: r.get(1)?,
                    label: r.get(2)?,
                    confidence: 1.0,
                    created_at: String::new(),
                    origin: String::new(),
                })
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())
    }

    pub fn upsert_node(&self, n: &MemoryNode) -> Result<(), String> {
        self.brain
            .put_page(&n.id, &n.label, &n.node_type, "", "local")
            .map_err(|e| e.to_string())
    }

    pub fn upsert_edge(&self, e: &MemoryEdge) -> Result<(), String> {
        self.brain
            .add_link(&e.source, &e.target, &e.label)
            .map_err(|e| e.to_string())
    }

    pub fn ensure_linked_node(
        &self,
        id: &str,
        label: &str,
        node_type: &str,
        edge_from: &str,
        edge_label: &str,
    ) -> Result<(), String> {
        self.upsert_node(&MemoryNode {
            id: id.into(),
            label: label.into(),
            node_type: node_type.into(),
            created_at: String::new(),
        })?;
        self.upsert_edge(&MemoryEdge {
            source: edge_from.into(),
            target: id.into(),
            label: edge_label.into(),
            confidence: 1.0,
            created_at: String::new(),
            origin: String::from("manual"),
        })?;
        Ok(())
    }

    pub fn import_memories(&self, source: &str, memories: &[String]) -> Result<usize, String> {
        let mut saved = 0usize;
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        for (i, memory) in memories.iter().enumerate() {
            let text = memory.trim();
            if text.is_empty() {
                continue;
            }
            let id = format!("mem-{source}-{i}-{}", slugify(text));
            if conn.execute(
                "INSERT OR IGNORE INTO pages (tenant_id, slug, title, page_type, body, source, deleted, updated_at)
                 VALUES ('default', ?1, ?2, 'memory', '', ?3, 0, datetime('now'))",
                params![id, text, source],
            )
            .map_err(|e| e.to_string())? > 0 {
                saved += 1;
            }
            let _ = conn.execute(
                "INSERT OR IGNORE INTO links (tenant_id, from_slug, to_slug, rel, created_at)
                 VALUES ('default', 'user', ?1, ?2, datetime('now'))",
                params![id, source],
            );
        }
        let _ = conn.execute("INSERT INTO pages_fts(pages_fts) VALUES('rebuild')", []);
        Ok(saved)
    }

    pub fn list_chat(&self) -> Result<Vec<ChatMessage>, String> {
        self.list_chat_for_thread("t-welcome")
    }

    fn list_chat_for_thread(&self, thread_id: &str) -> Result<Vec<ChatMessage>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare(
                "SELECT sender, text, timestamp FROM chat WHERE thread_id = ?1 ORDER BY id ASC",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([thread_id], |r| {
                Ok(ChatMessage {
                    sender: r.get(0)?,
                    text: r.get(1)?,
                    timestamp: r.get(2)?,
                })
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())
    }

    pub fn recent_chat_history(
        &self,
        thread_id: &str,
        limit: usize,
    ) -> Result<Vec<ChatMessage>, String> {
        let mut messages = self.list_chat_for_thread(thread_id)?;
        if messages.len() > limit {
            messages.drain(..messages.len() - limit);
        }
        Ok(messages)
    }

    pub fn list_chat_threads(&self) -> Result<Vec<ChatThread>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare(
                "SELECT id, title, updated_at, archived, pinned, personality, is_companion FROM chat_threads
                 WHERE archived = 0 ORDER BY pinned DESC, updated_at DESC, id DESC",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, i64>(3)? != 0,
                    row.get::<_, i64>(4)? != 0,
                    row.get::<_, String>(5)?,
                    row.get::<_, i64>(6)? != 0,
                ))
            })
            .map_err(|e| e.to_string())?;
        let threads = rows
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        drop(stmt);
        drop(conn);
        threads
            .into_iter()
            .map(
                |(id, title, updated_at, archived, pinned, personality, is_companion)| {
                    Ok(ChatThread {
                        messages: self.list_chat_for_thread(&id)?,
                        id,
                        title,
                        updated_at,
                        archived,
                        pinned,
                        personality,
                        is_companion,
                    })
                },
            )
            .collect()
    }

    pub fn create_chat_thread(
        &self,
        id: &str,
        title: &str,
        is_companion: bool,
    ) -> Result<(), String> {
        if id == "t-companion" {
            return Err("the companion chat is created automatically".to_string());
        }
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "INSERT INTO chat_threads (id, title, personality, is_companion) VALUES (?1, ?2, '', ?3)
             ON CONFLICT(id) DO UPDATE SET title = excluded.title, is_companion = MAX(chat_threads.is_companion, excluded.is_companion), updated_at = datetime('now')",
            params![id, title, i64::from(is_companion)],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn rename_chat_thread(&self, id: &str, title: &str) -> Result<(), String> {
        let title = title.trim();
        if title.is_empty() {
            return Err("chat title cannot be empty".to_string());
        }
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "UPDATE chat_threads SET title = ?1, updated_at = datetime('now') WHERE id = ?2",
            params![title, id],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn archive_chat_thread(&self, id: &str) -> Result<(), String> {
        if id == "t-companion" {
            return Err("the companion chat cannot be archived".to_string());
        }
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "UPDATE chat_threads SET archived = 1, updated_at = datetime('now') WHERE id = ?1",
            params![id],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn delete_chat_thread(&self, id: &str) -> Result<(), String> {
        if id == "t-companion" {
            return Err("the companion chat cannot be deleted".to_string());
        }
        let mut conn = self.conn.lock().map_err(|e| e.to_string())?;
        let tx = conn.transaction().map_err(|e| e.to_string())?;
        tx.execute("DELETE FROM chat WHERE thread_id = ?1", params![id])
            .map_err(|e| e.to_string())?;
        tx.execute("DELETE FROM chat_drafts WHERE thread_id = ?1", params![id])
            .map_err(|e| e.to_string())?;
        tx.execute(
            "DELETE FROM project_chat_threads WHERE thread_id = ?1",
            params![id],
        )
        .map_err(|e| e.to_string())?;
        tx.execute("DELETE FROM chat_threads WHERE id = ?1", params![id])
            .map_err(|e| e.to_string())?;
        tx.commit().map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn set_chat_thread_pinned(&self, id: &str, pinned: bool) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let changed = conn
            .execute(
                "UPDATE chat_threads SET pinned = ?1, updated_at = datetime('now') WHERE id = ?2",
                params![i64::from(pinned), id],
            )
            .map_err(|e| e.to_string())?;
        if changed == 0 {
            return Err("chat thread not found".to_string());
        }
        Ok(())
    }

    pub fn set_chat_thread_personality(&self, id: &str, personality: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let changed = conn
            .execute(
                "UPDATE chat_threads SET personality = ?1, updated_at = datetime('now') WHERE id = ?2",
                params![personality, id],
            )
            .map_err(|e| e.to_string())?;
        if changed == 0 {
            return Err("chat thread not found".to_string());
        }
        Ok(())
    }

    pub fn list_projects(&self) -> Result<Vec<Project>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare("SELECT id, title, instructions, created_at, updated_at FROM projects ORDER BY updated_at DESC, id DESC")
            .map_err(|e| e.to_string())?;
        let mut projects = stmt
            .query_map([], |row| {
                Ok(Project {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    instructions: row.get(2)?,
                    created_at: row.get(3)?,
                    updated_at: row.get(4)?,
                    files: Vec::new(),
                    sources: Vec::new(),
                })
            })
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        drop(stmt);
        drop(conn);
        for project in &mut projects {
            for item in self.list_project_items(&project.id)? {
                if item.source_type == "file" {
                    project.files.push(item);
                } else {
                    project.sources.push(item);
                }
            }
        }
        Ok(projects)
    }

    pub fn create_project(&self, id: &str, title: &str, instructions: &str) -> Result<(), String> {
        let title = title.trim();
        if id.trim().is_empty() || title.is_empty() {
            return Err("project id and title cannot be empty".to_string());
        }
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "INSERT INTO projects (id, title, instructions) VALUES (?1, ?2, ?3)",
            params![id, title, instructions.trim()],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn update_project(&self, id: &str, title: &str, instructions: &str) -> Result<(), String> {
        let title = title.trim();
        if title.is_empty() {
            return Err("project title cannot be empty".to_string());
        }
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        if conn.execute("UPDATE projects SET title = ?1, instructions = ?2, updated_at = datetime('now') WHERE id = ?3", params![title, instructions.trim(), id]).map_err(|e| e.to_string())? == 0 {
            return Err("project not found".to_string());
        }
        Ok(())
    }

    pub fn delete_project(&self, id: &str) -> Result<(), String> {
        let mut conn = self.conn.lock().map_err(|e| e.to_string())?;
        let tx = conn.transaction().map_err(|e| e.to_string())?;
        tx.execute(
            "DELETE FROM project_chat_threads WHERE project_id = ?1",
            params![id],
        )
        .map_err(|e| e.to_string())?;
        tx.execute(
            "DELETE FROM project_items WHERE project_id = ?1",
            params![id],
        )
        .map_err(|e| e.to_string())?;
        tx.execute("DELETE FROM projects WHERE id = ?1", params![id])
            .map_err(|e| e.to_string())?;
        tx.commit().map_err(|e| e.to_string())
    }

    pub fn list_project_items(&self, project_id: &str) -> Result<Vec<ProjectItem>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn.prepare("SELECT id, project_id, title, content, source_type, context_mode, created_at, updated_at FROM project_items WHERE project_id = ?1 ORDER BY updated_at DESC, id DESC").map_err(|e| e.to_string())?;
        let items = stmt
            .query_map(params![project_id], |row| {
                Ok(ProjectItem {
                    id: row.get(0)?,
                    project_id: row.get(1)?,
                    title: row.get(2)?,
                    content: row.get(3)?,
                    source_type: row.get(4)?,
                    context_mode: row.get(5)?,
                    created_at: row.get(6)?,
                    updated_at: row.get(7)?,
                })
            })
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        Ok(items)
    }

    pub fn set_project_item_context_mode(
        &self,
        id: &str,
        context_mode: &str,
    ) -> Result<(), String> {
        if !matches!(context_mode, "automatic" | "always" | "exclude") {
            return Err("invalid project source context mode".to_string());
        }
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        if conn.execute("UPDATE project_items SET context_mode = ?1, updated_at = datetime('now') WHERE id = ?2", params![context_mode, id]).map_err(|e| e.to_string())? == 0 {
            return Err("project source not found".to_string());
        }
        Ok(())
    }

    pub fn add_project_item(
        &self,
        id: &str,
        project_id: &str,
        title: &str,
        content: &str,
        source_type: &str,
    ) -> Result<(), String> {
        if id.trim().is_empty() || title.trim().is_empty() || content.trim().is_empty() {
            return Err("project item id, title, and content cannot be empty".to_string());
        }
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let source_type = if source_type.trim().is_empty() {
            "note"
        } else {
            source_type.trim()
        };
        conn.execute("INSERT INTO project_items (id, project_id, title, content, source_type) VALUES (?1, ?2, ?3, ?4, ?5)", params![id, project_id, title.trim(), content.trim(), source_type]).map_err(|e| e.to_string())?;
        conn.execute(
            "UPDATE projects SET updated_at = datetime('now') WHERE id = ?1",
            params![project_id],
        )
        .map_err(|e| e.to_string())?;
        drop(conn);
        self.brain
            .put_page(
                &format!("project-item-{id}"),
                title.trim(),
                "project_source",
                content.trim(),
                "local",
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn add_project_conversation_item(
        &self,
        id: &str,
        project_id: &str,
        conversation_id: &str,
    ) -> Result<(), String> {
        let conversation = self
            .get_conversation(conversation_id)?
            .ok_or_else(|| "conversation not found".to_string())?;
        let transcript = self
            .get_conversation_segments(conversation_id)?
            .into_iter()
            .map(|segment| segment.text)
            .collect::<Vec<_>>()
            .join("\n");
        self.add_project_item(
            id,
            project_id,
            &conversation.title,
            &transcript,
            "conversation",
        )
    }

    pub fn link_project_chat_thread(
        &self,
        project_id: &str,
        thread_id: &str,
    ) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "INSERT OR IGNORE INTO project_chat_threads (project_id, thread_id) VALUES (?1, ?2)",
            params![project_id, thread_id],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn unlink_project_chat_thread(
        &self,
        project_id: &str,
        thread_id: &str,
    ) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "DELETE FROM project_chat_threads WHERE project_id = ?1 AND thread_id = ?2",
            params![project_id, thread_id],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn chat_context(
        &self,
        thread_id: &str,
        project_id: Option<&str>,
        query: &str,
    ) -> Result<String, String> {
        const MAX_ITEM_CHARS: usize = 1_600;
        const MAX_CONTEXT_CHARS: usize = 10_000;
        let retrieved = self
            .search_memories(query, 16)?
            .into_iter()
            .filter_map(|(slug, _, _)| slug.strip_prefix("project-item-").map(str::to_owned))
            .collect::<std::collections::HashSet<_>>();
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut projects = conn
            .prepare(
                "SELECT DISTINCT p.id, p.title, p.instructions FROM projects p
             LEFT JOIN project_chat_threads links ON links.project_id = p.id
             WHERE links.thread_id = ?1 OR p.id = ?2 ORDER BY p.updated_at DESC",
            )
            .map_err(|e| e.to_string())?;
        let selected = projects
            .query_map(params![thread_id, project_id], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                ))
            })
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        drop(projects);
        let mut context = String::new();
        for (id, name, instructions) in selected {
            if !instructions.trim().is_empty() {
                context.push_str(&format!(
                    "Project {name} instructions:\n{}\n\n",
                    instructions.trim()
                ));
            }
            let mut items = conn.prepare("SELECT id, title, content, source_type, context_mode FROM project_items WHERE project_id = ?1 ORDER BY updated_at DESC").map_err(|e| e.to_string())?;
            let terms = query.to_lowercase();
            let rows = items
                .query_map(params![id], |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                        row.get::<_, String>(3)?,
                        row.get::<_, String>(4)?,
                    ))
                })
                .map_err(|e| e.to_string())?;
            for item in rows
                .collect::<Result<Vec<_>, _>>()
                .map_err(|e| e.to_string())?
            {
                if item.4 == "exclude" {
                    continue;
                }
                if context.len() >= MAX_CONTEXT_CHARS {
                    break;
                }
                let relevant = item.4 == "always"
                    || item.2.len() <= MAX_ITEM_CHARS
                    || retrieved.contains(&item.0)
                    || terms
                        .split_whitespace()
                        .any(|term| term.len() > 2 && item.2.to_lowercase().contains(term));
                if relevant {
                    let excerpt = item.2.chars().take(MAX_ITEM_CHARS).collect::<String>();
                    context.push_str(&format!("Project {}: {}\n{}\n\n", item.3, item.1, excerpt));
                }
            }
        }
        drop(conn);
        if context.len() < MAX_CONTEXT_CHARS {
            context.push_str(&self.note_context(query, 4)?);
        }
        let lower_query = query.to_lowercase();
        let about_user = lower_query.contains("about me")
            || lower_query.contains("know about me")
            || lower_query.contains("who am i");
        let memory_query = if about_user { "Workspace Scan" } else { query };
        for (slug, title, _) in self.search_memories(memory_query, 4)? {
            if context.len() >= MAX_CONTEXT_CHARS {
                break;
            }
            let conn = self.conn.lock().map_err(|e| e.to_string())?;
            let excluded = slug.strip_prefix("project-item-").is_some_and(|id| {
                conn.query_row(
                    "SELECT context_mode FROM project_items WHERE id = ?1",
                    params![id],
                    |row| row.get::<_, String>(0),
                )
                .ok()
                .as_deref()
                    == Some("exclude")
            });
            if excluded {
                drop(conn);
                continue;
            }
            let body = conn.query_row("SELECT body FROM pages WHERE tenant_id = 'default' AND slug = ?1 AND deleted = 0", params![slug], |row| row.get::<_, String>(0)).unwrap_or_default();
            drop(conn);
            let excerpt = body.chars().take(700).collect::<String>();
            context.push_str(&format!("Relevant Omi memory: {title}\n{}\n\n", excerpt));
        }
        if context.len() < MAX_CONTEXT_CHARS {
            let files =
                crate::embeddings::workspace_context(self, query, if about_user { 6 } else { 3 });
            if !files.is_empty() {
                let label = if about_user {
                    "Indexed files that may describe the user"
                } else {
                    "Relevant workspace files"
                };
                context.push_str(&format!("{label}:\n{files}\n\n"));
            }
        }
        Ok(context.chars().take(MAX_CONTEXT_CHARS).collect())
    }

    pub fn append_chat(&self, thread_id: &str, m: &ChatMessage) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "INSERT INTO chat (thread_id, sender, text, timestamp) VALUES (?1, ?2, ?3, ?4)",
            params![thread_id, m.sender, m.text, m.timestamp],
        )
        .map_err(|e| e.to_string())?;
        conn.execute(
            "UPDATE chat_threads SET updated_at = datetime('now') WHERE id = ?1",
            [thread_id],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    // --- Chat Drafts ---
    pub fn save_draft(&self, thread_id: &str, text: &str) -> Result<(), String> {
        if text.trim().is_empty() {
            return self.delete_draft(thread_id);
        }
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let exists: bool = conn
            .query_row(
                "SELECT COUNT(*) FROM chat_drafts WHERE thread_id = ?1",
                params![thread_id],
                |r| r.get::<_, i64>(0),
            )
            .map(|c| c > 0)
            .unwrap_or(false);
        if exists {
            conn.execute(
                "UPDATE chat_drafts SET text = ?1, updated_at = datetime('now') WHERE thread_id = ?2",
                params![text, thread_id],
            )
            .map_err(|e| e.to_string())?;
        } else {
            conn.execute(
                "INSERT INTO chat_drafts (thread_id, text) VALUES (?1, ?2)",
                params![thread_id, text],
            )
            .map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    pub fn load_draft(&self, thread_id: &str) -> Result<Option<String>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let result = conn.query_row(
            "SELECT text FROM chat_drafts WHERE thread_id = ?1",
            params![thread_id],
            |r| r.get::<_, String>(0),
        );
        match result {
            Ok(text) => Ok(Some(text)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(e.to_string()),
        }
    }

    pub fn list_drafts(&self) -> Result<Vec<(String, String, String)>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare("SELECT thread_id, substr(text, 1, 80), updated_at FROM chat_drafts ORDER BY updated_at DESC")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                ))
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())
    }

    pub fn delete_draft(&self, thread_id: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "DELETE FROM chat_drafts WHERE thread_id = ?1",
            params![thread_id],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    // --- Conversations ---
    pub fn list_conversations(&self, limit: usize) -> Result<Vec<Conversation>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare(
                "SELECT id, title, started_at, ended_at, duration_secs, speaker_count, status, source
                 FROM conversations ORDER BY started_at DESC LIMIT ?1",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([limit as i64], conversation_from_row)
            .map_err(|e| e.to_string())?;
        Ok(rows.filter_map(|r| r.ok()).collect())
    }

    pub fn search_conversations(
        &self,
        query: &str,
        started_on: Option<&str>,
        limit: usize,
    ) -> Result<Vec<Conversation>, String> {
        let (terms, year) = conversation_search_terms(query);
        let semantic_hits = if terms.is_empty() {
            HashMap::new()
        } else {
            self.brain
                .search(&terms.join(" "), 100)
                .unwrap_or_default()
                .into_iter()
                .filter_map(|hit| {
                    hit.slug
                        .strip_prefix("conv-")
                        .map(|id| (id.to_string(), (hit.score, hit.snippet)))
                })
                .collect::<HashMap<_, _>>()
        };
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare(
                "SELECT c.id, c.title, c.started_at, c.ended_at, c.duration_secs, c.speaker_count, c.status, c.source,
                        COALESCE(GROUP_CONCAT(s.text, char(10)), '')
                 FROM conversations c
                 LEFT JOIN conversation_segments s ON s.conversation_id = c.id
                 WHERE (?1 IS NULL OR date(c.started_at) = date(?1))
                   AND (?2 IS NULL OR strftime('%Y', c.started_at) = ?2)
                 GROUP BY c.id
                 ORDER BY c.started_at DESC
                 LIMIT 500",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(
                params![started_on, year.map(|year| year.to_string())],
                |row| Ok((conversation_from_row(row)?, row.get::<_, String>(8)?)),
            )
            .map_err(|e| e.to_string())?;
        let mut conversations = rows
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?
            .into_iter()
            .filter_map(|(mut conversation, transcript)| {
                let searchable = format!("{}\n{transcript}", conversation.title).to_lowercase();
                let matched = terms
                    .iter()
                    .filter(|term| searchable.contains(term.as_str()))
                    .count();
                if terms.is_empty() || matched == terms.len() {
                    let semantic = semantic_hits.get(&conversation.id);
                    conversation.snippet = semantic
                        .map(|(_, snippet)| snippet.trim())
                        .filter(|snippet| !snippet.is_empty())
                        .map(str::to_owned)
                        .or_else(|| conversation_snippet(&transcript, &terms))
                        .or_else(|| {
                            (!conversation.title.is_empty()).then(|| conversation.title.clone())
                        });
                    conversation.score = (!terms.is_empty()).then_some(
                        matched as f32 / terms.len() as f32
                            + semantic.map_or(0.0, |(score, _)| *score),
                    );
                    Some(conversation)
                } else {
                    None
                }
            })
            .collect::<Vec<_>>();
        conversations.sort_by(|left, right| {
            right
                .score
                .partial_cmp(&left.score)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| right.started_at.cmp(&left.started_at))
        });
        conversations.truncate(limit.clamp(1, 100));
        Ok(conversations)
    }

    pub fn get_conversation(&self, id: &str) -> Result<Option<Conversation>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare(
                "SELECT id, title, started_at, ended_at, duration_secs, speaker_count, status, source
                 FROM conversations WHERE id = ?1",
            )
            .map_err(|e| e.to_string())?;
        let mut rows = stmt
            .query_map(params![id], conversation_from_row)
            .map_err(|e| e.to_string())?;
        Ok(rows.next().and_then(|r| r.ok()))
    }

    pub fn get_conversation_segments(
        &self,
        conv_id: &str,
    ) -> Result<Vec<ConversationSegment>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare(
                "SELECT id, speaker_index, speaker_label, text, start_secs, end_secs, is_user, person_id
                 FROM conversation_segments WHERE conversation_id = ?1 ORDER BY start_secs ASC",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![conv_id], |r| {
                Ok(ConversationSegment {
                    id: r.get::<_, i64>(0)? as u64,
                    speaker_index: r.get::<_, i64>(1)? as usize,
                    speaker_label: r.get(2)?,
                    text: r.get(3)?,
                    start_secs: r.get::<_, f64>(4)?,
                    end_secs: r.get::<_, Option<f64>>(5)?,
                    is_user: r.get::<_, i64>(6)? != 0,
                    person_id: r.get(7)?,
                })
            })
            .map_err(|e| e.to_string())?;
        Ok(rows.filter_map(|r| r.ok()).collect())
    }

    pub fn insert_conversation(
        &self,
        id: &str,
        title: &str,
        started_at: &str,
        source: &str,
    ) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "INSERT OR IGNORE INTO conversations (id, title, started_at, source, status)
             VALUES (?1, ?2, ?3, ?4, 'recording')",
            params![id, title, started_at, source],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn finalize_conversation(&self, id: &str, title: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "UPDATE conversations SET
                title = COALESCE(NULLIF(?1, ''), title),
                status = 'finalized',
                ended_at = COALESCE(ended_at, datetime('now')),
                duration_secs = CASE
                    WHEN ended_at IS NULL THEN CAST(ROUND((julianday('now') - julianday(started_at)) * 86400) AS INTEGER)
                    ELSE CAST(ROUND((julianday(ended_at) - julianday(started_at)) * 86400) AS INTEGER)
                END
             WHERE id = ?2",
            params![title, id],
        )
        .map_err(|e| e.to_string())?;
        drop(conn);
        let transcript = self
            .get_conversation_segments(id)?
            .into_iter()
            .map(|segment| segment.text)
            .collect::<Vec<_>>()
            .join("\n");
        let meta = format!("Conversation: {} (finalized)", title);
        let slug = format!("conv-{}", slugify(id));
        let _ = self
            .brain
            .put_page(&slug, &meta, "conversation", &transcript, "capture");
        let _ = self.brain.add_link("user", &slug, "had_conversation");
        Ok(())
    }

    pub fn delete_conversation(&self, id: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "UPDATE conversations SET status = 'archived' WHERE id = ?1",
            params![id],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn add_conversation_segment(
        &self,
        conv_id: &str,
        seg: &ConversationSegment,
    ) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "INSERT INTO conversation_segments
             (conversation_id, speaker_index, speaker_label, text, start_secs, end_secs, is_user, person_id)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                conv_id,
                seg.speaker_index as i64,
                seg.speaker_label,
                seg.text,
                seg.start_secs,
                seg.end_secs,
                seg.is_user as i64,
                seg.person_id,
            ],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn update_conversation_segment(
        &self,
        conversation_id: &str,
        segment_id: u64,
        text: &str,
    ) -> Result<(), String> {
        let text = text.trim();
        if text.is_empty() {
            return Err("segment text cannot be empty".to_string());
        }
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let changed = conn
            .execute(
                "UPDATE conversation_segments SET text = ?1 WHERE id = ?2 AND conversation_id = ?3",
                params![text, segment_id as i64, conversation_id],
            )
            .map_err(|e| e.to_string())?;
        if changed == 0 {
            return Err("conversation segment not found".to_string());
        }
        Ok(())
    }

    pub fn rename_conversation_speaker(
        &self,
        conversation_id: &str,
        speaker_index: usize,
        label: &str,
    ) -> Result<(), String> {
        let label = label.trim();
        if label.is_empty() {
            return Err("speaker name cannot be empty".to_string());
        }
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let changed = conn
            .execute(
                "UPDATE conversation_segments SET speaker_label = ?1 WHERE conversation_id = ?2 AND speaker_index = ?3",
                params![label, conversation_id, speaker_index as i64],
            )
            .map_err(|e| e.to_string())?;
        if changed == 0 {
            return Err("conversation speaker not found".to_string());
        }
        Ok(())
    }

    pub fn create_meeting_conversation(
        &self,
        id: &str,
        title: &str,
        started_at: &str,
        ended_at: &str,
        transcript: &str,
    ) -> Result<Conversation, String> {
        let started = chrono::DateTime::parse_from_rfc3339(started_at)
            .map_err(|e| format!("invalid started_at: {e}"))?;
        let ended = chrono::DateTime::parse_from_rfc3339(ended_at)
            .map_err(|e| format!("invalid ended_at: {e}"))?;
        let duration_secs = (ended - started).num_seconds().max(0) as u64;
        let segments = parse_meeting_transcript(transcript);
        let speaker_count = segments
            .iter()
            .map(|seg| seg.speaker_index)
            .max()
            .map(|max| max + 1)
            .unwrap_or(1);

        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "INSERT INTO conversations (id, title, started_at, ended_at, duration_secs, speaker_count, status, source)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'processing', 'meeting')",
            params![id, title, started_at, ended_at, duration_secs as i64, speaker_count as i64],
        )
        .map_err(|e| e.to_string())?;
        drop(conn);

        for seg in &segments {
            self.add_conversation_segment(id, seg)?;
        }

        self.get_conversation(id)?
            .ok_or_else(|| "conversation not found".to_string())
    }

    pub fn set_meeting_conversation_finalized(&self, id: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "UPDATE conversations SET status = 'finalized' WHERE id = ?1",
            params![id],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn export_meeting_conversation(&self, id: &str) -> Result<Note, String> {
        let conv = self
            .get_conversation(id)?
            .ok_or_else(|| "conversation not found".to_string())?;
        let segments = self.get_conversation_segments(id)?;
        let summary = self.get_meeting_summary(id).unwrap_or_default();

        let started_dt = chrono::DateTime::parse_from_rfc3339(&conv.started_at).ok();
        let date_str = started_dt
            .map(|dt| dt.format("%Y-%m-%d %H:%M").to_string())
            .unwrap_or_else(|| conv.started_at.clone());
        let file_date = started_dt
            .map(|dt| dt.format("%Y-%m-%d-%H%M").to_string())
            .unwrap_or_else(|| "unknown".to_string());
        let safe_title = slugify(&conv.title);
        let safe_title = if safe_title.is_empty() {
            "meeting".to_string()
        } else {
            safe_title
        };
        let path = format!("meetings/{file_date}-{safe_title}.md");

        let mut body = String::new();
        body.push_str(&format!("# {}\n\n", conv.title));
        body.push_str(&format!("- **Date:** {date_str}\n"));
        body.push_str(&format!(
            "- **Duration:** {}\n",
            format_duration(conv.duration_secs)
        ));
        body.push_str(&format!("- **Speakers:** {}\n\n", conv.speaker_count));

        body.push_str("## Summary\n\n");
        if summary.summary.is_empty() {
            body.push_str("No summary generated.\n\n");
        } else {
            body.push_str(&summary.summary);
            body.push_str("\n\n");
        }

        body.push_str("## Action items\n\n");
        if summary.actions.is_empty() {
            body.push_str("- None identified.\n\n");
        } else {
            for action in &summary.actions {
                body.push_str(&format!("- {action}\n"));
            }
            body.push('\n');
        }

        body.push_str("## Transcript\n\n");
        for seg in &segments {
            let speaker = seg.speaker_label.clone().unwrap_or_else(|| {
                if seg.is_user {
                    "Me".to_string()
                } else {
                    format!("Speaker {}", seg.speaker_index + 1)
                }
            });
            body.push_str(&format!(
                "**{}** ({}): {}\n\n",
                speaker,
                format_time(seg.start_secs),
                seg.text
            ));
        }

        let note_summary = if summary.summary.is_empty() {
            format!("Meeting with {} speakers", conv.speaker_count)
        } else {
            summary.summary.chars().take(120).collect()
        };
        match self.create_note(&path, &conv.title, &body, Some(&note_summary), "meeting") {
            Ok(note) => Ok(note),
            Err(_) => {
                let existing = self.get_note(&path)?;
                self.apply_note_overwrite(&path, &existing.body, &body, Some(&note_summary))
            }
        }
    }

    pub fn get_meeting_summary(&self, id: &str) -> Option<MeetingSummary> {
        MEETING_SUMMARY_CACHE.lock().ok()?.get(id).cloned()
    }

    pub async fn generate_meeting_summary(
        &self,
        id: &str,
        transcript: &str,
        provider: &str,
        api_key: &str,
        endpoint: Option<&str>,
        model: &str,
    ) -> Result<MeetingSummary, String> {
        if provider.is_empty() || api_key.is_empty() || transcript.trim().len() < 20 {
            return Ok(MeetingSummary::default());
        }
        let trimmed_transcript = transcript.chars().take(12000).collect::<String>();
        let prompt = format!("{MEETING_SUMMARY_PROMPT}{trimmed_transcript}");
        let req = ChatRequest {
            messages: vec![ChatMsg {
                role: "user".into(),
                text: prompt,
            }],
            model: model.to_string(),
            api_key: api_key.to_string(),
            endpoint: endpoint.map(str::to_string),
            xai_oauth: false,
            xai_session: String::new(),
        };
        let response = crate::backend_bridge::chat_completion(req)
            .await
            .map_err(|e| e.to_string())?;
        let summary = parse_meeting_summary(&response.content).unwrap_or_default();
        self.set_meeting_summary(id, summary.clone());
        Ok(summary)
    }

    fn set_meeting_summary(&self, id: &str, summary: MeetingSummary) {
        if let Ok(mut cache) = MEETING_SUMMARY_CACHE.lock() {
            cache.insert(id.to_string(), summary);
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct MeetingSummary {
    pub summary: String,
    pub actions: Vec<String>,
}

const MEETING_SUMMARY_PROMPT: &str = r#"You are a meeting assistant. Given the transcript below, produce a concise summary and a list of action items.

Return ONLY valid JSON in this exact format:
{"summary":"2-3 sentence summary of the meeting","actions":["action item 1","action item 2"]}

Transcript:
"#;

static MEETING_SUMMARY_CACHE: LazyLock<Mutex<HashMap<String, MeetingSummary>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

fn parse_meeting_transcript(transcript: &str) -> Vec<ConversationSegment> {
    let transcript = transcript.trim();
    if transcript.is_empty() {
        return Vec::new();
    }
    if !transcript.contains("[Speaker ") {
        return vec![ConversationSegment {
            id: 0,
            speaker_index: 0,
            speaker_label: Some("Me".to_string()),
            text: transcript.to_string(),
            start_secs: 0.0,
            end_secs: None,
            is_user: true,
            person_id: None,
        }];
    }

    let mut segments = Vec::new();
    let mut i = 0usize;
    let mut start_secs = 0.0f64;
    while i < transcript.len() {
        if let Some(rest) = transcript.get(i..) {
            if let Some(prefix_end) = rest.find("[Speaker ") {
                i += prefix_end;
                let rest = transcript.get(i..).unwrap_or("");
                let prefix = "[Speaker ";
                if let Some(close) = rest.find(']') {
                    let num_part = &rest[prefix.len()..close];
                    if let Ok(speaker_index) = num_part.trim().parse::<usize>() {
                        let after = &rest[close + 1..];
                        let text_end = after.find("[Speaker ").unwrap_or(after.len());
                        let text = &after[..text_end];
                        let text = text.trim_start_matches(':').trim();
                        if !text.is_empty() {
                            segments.push(ConversationSegment {
                                id: 0,
                                speaker_index,
                                speaker_label: None,
                                text: text.to_string(),
                                start_secs,
                                end_secs: None,
                                is_user: speaker_index == 0,
                                person_id: None,
                            });
                            start_secs += 10.0;
                        }
                        i += prefix.len() + num_part.len() + 1 + text_end;
                        continue;
                    }
                }
            }
        }
        i += 1;
    }
    segments
}

fn parse_meeting_summary(content: &str) -> Option<MeetingSummary> {
    let trimmed = content.trim();
    let json = trimmed
        .strip_prefix("```json")
        .and_then(|s| s.strip_suffix("```"))
        .or_else(|| {
            trimmed
                .strip_prefix("```")
                .and_then(|s| s.strip_suffix("```"))
        })
        .unwrap_or(trimmed)
        .trim();
    let value: serde_json::Value = serde_json::from_str(json).ok()?;
    let summary = value["summary"].as_str().unwrap_or("").to_string();
    let actions = value["actions"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    Some(MeetingSummary { summary, actions })
}

fn format_duration(secs: u64) -> String {
    let m = secs / 60;
    let s = secs % 60;
    if m > 0 {
        format!("{m}m {s}s")
    } else {
        format!("{s}s")
    }
}

fn format_time(secs: f64) -> String {
    let total = secs as u64;
    let m = total / 60;
    let s = total % 60;
    format!("{m}:{s:02}")
}

fn conversation_search_terms(query: &str) -> (Vec<String>, Option<i32>) {
    let mut year = None;
    let terms = query
        .split(|character: char| !character.is_alphanumeric())
        .filter_map(|term| {
            let normalized = term.to_lowercase();
            if normalized.len() == 4
                && normalized.starts_with("20")
                && normalized.parse::<i32>().is_ok()
            {
                year = normalized.parse().ok();
                None
            } else if normalized.len() >= 3 {
                Some(normalized)
            } else {
                None
            }
        })
        .collect();
    (terms, year)
}

fn conversation_snippet(transcript: &str, terms: &[String]) -> Option<String> {
    transcript
        .lines()
        .find(|line| {
            let line = line.to_lowercase();
            terms.iter().any(|term| line.contains(term))
        })
        .or_else(|| transcript.lines().next())
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(|line| line.chars().take(240).collect())
}

fn meeting_brief_from_pages(
    title: &str,
    terms: &[String],
    pages: Vec<(String, String)>,
) -> MeetingBrief {
    let mut context = Vec::new();
    let mut people: Vec<String> = Vec::new();
    for (page_title, body) in pages {
        let page = format!("{page_title} {body}");
        if !terms.iter().any(|term| page.to_lowercase().contains(term)) {
            continue;
        }
        if context.len() < 4 {
            context.push(page_title);
        }
        if let Some(attendees) = page
            .split("Attendees: ")
            .nth(1)
            .and_then(|value| value.split('.').next())
        {
            for attendee in attendees
                .split(',')
                .map(str::trim)
                .filter(|attendee| !attendee.is_empty())
            {
                if !people
                    .iter()
                    .any(|person| person.eq_ignore_ascii_case(attendee))
                {
                    people.push(attendee.to_string());
                }
            }
        }
    }
    MeetingBrief {
        title: title.to_string(),
        context,
        people,
        research: Vec::new(),
        summary: None,
    }
}

fn enrich_meeting_brief_with_research(brief: &mut MeetingBrief) {
    let query = brief
        .people
        .first()
        .cloned()
        .filter(|person| !person.trim().is_empty())
        .unwrap_or_else(|| brief.title.clone());
    let query = query.trim();
    if query.is_empty() {
        return;
    }

    let mut research = Vec::new();
    let encoded = urlencoding_lite(query);
    research.push(format!(
        "LinkedIn search: https://www.linkedin.com/search/results/all/?keywords={encoded}"
    ));
    research.push(format!(
        "Web research: https://duckduckgo.com/?q={}",
        urlencoding_lite(&format!("{query} company OR role OR profile"))
    ));
    research.push(format!(
        "Company mentions: https://duckduckgo.com/?q={}",
        urlencoding_lite(&format!(
            "\"{query}\" (CEO OR founder OR engineer OR product)"
        ))
    ));
    brief.research = research;
    brief.summary = Some(if brief.people.is_empty() && brief.context.is_empty() {
        format!("No local memory for “{query}”. Use the research links to prep before the call.")
    } else if !brief.people.is_empty() {
        format!(
            "Found {} related contact{} and {} local note{} for “{query}”.",
            brief.people.len(),
            if brief.people.len() == 1 { "" } else { "s" },
            brief.context.len(),
            if brief.context.len() == 1 { "" } else { "s" },
        )
    } else {
        format!(
            "Found {} local note{} for “{query}”.",
            brief.context.len(),
            if brief.context.len() == 1 { "" } else { "s" },
        )
    });
}

fn urlencoding_lite(value: &str) -> String {
    let mut out = String::with_capacity(value.len() * 3);
    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char)
            }
            b' ' => out.push_str("%20"),
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::meeting_brief_from_pages;
    use crate::memory::{ConversationSegment, MemoryDb};
    use tempfile::TempDir;

    #[test]
    fn brief_includes_calendar_attendees_for_matching_meeting() {
        let brief = meeting_brief_from_pages(
            "Ada planning",
            &["ada".into(), "planning".into()],
            vec![("Calendar event: Ada planning from now to later Attendees: Ada Lovelace, Grace Hopper.".into(), String::new())],
        );
        assert_eq!(brief.people, ["Ada Lovelace", "Grace Hopper"]);
    }

    #[test]
    fn conversation_transcript_edits_and_speaker_names_persist() {
        let dir = TempDir::new().unwrap();
        let db = MemoryDb::open_at(dir.path().join("memory.db")).unwrap();
        db.insert_conversation(
            "conversation",
            "Conversation",
            "2026-01-01T00:00:00Z",
            "capture",
        )
        .unwrap();
        db.add_conversation_segment(
            "conversation",
            &ConversationSegment {
                id: 0,
                speaker_index: 1,
                speaker_label: None,
                text: "Original".into(),
                start_secs: 0.0,
                end_secs: None,
                is_user: false,
                person_id: None,
            },
        )
        .unwrap();
        let segment = db
            .get_conversation_segments("conversation")
            .unwrap()
            .pop()
            .unwrap();

        db.update_conversation_segment("conversation", segment.id, "Edited")
            .unwrap();
        db.rename_conversation_speaker("conversation", 1, "Ada")
            .unwrap();

        let segment = db
            .get_conversation_segments("conversation")
            .unwrap()
            .pop()
            .unwrap();
        assert_eq!(segment.text, "Edited");
        assert_eq!(segment.speaker_label.as_deref(), Some("Ada"));
    }

    #[test]
    fn conversation_search_matches_titles() {
        let dir = TempDir::new().unwrap();
        let db = MemoryDb::open_at(dir.path().join("memory.db")).unwrap();
        db.insert_conversation("title", "Project Atlas", "2026-01-01T00:00:00Z", "capture")
            .unwrap();
        db.insert_conversation("other", "Weekly review", "2026-01-02T00:00:00Z", "capture")
            .unwrap();

        let results = db.search_conversations("atlas", None, 50).unwrap();

        assert_eq!(
            results.iter().map(|result| &result.id).collect::<Vec<_>>(),
            ["title"]
        );
    }

    #[test]
    fn conversation_search_matches_segments_with_a_date_filter() {
        let dir = TempDir::new().unwrap();
        let db = MemoryDb::open_at(dir.path().join("memory.db")).unwrap();
        db.insert_conversation("matching", "Daily notes", "2026-01-02T09:00:00Z", "capture")
            .unwrap();
        db.insert_conversation(
            "other-day",
            "Daily notes",
            "2026-01-03T09:00:00Z",
            "capture",
        )
        .unwrap();
        for conversation_id in ["matching", "other-day"] {
            db.add_conversation_segment(
                conversation_id,
                &ConversationSegment {
                    id: 0,
                    speaker_index: 0,
                    speaker_label: None,
                    text: "Discussed release readiness".into(),
                    start_secs: 0.0,
                    end_secs: None,
                    is_user: false,
                    person_id: None,
                },
            )
            .unwrap();
        }

        let results = db
            .search_conversations("release readiness", Some("2026-01-02"), 50)
            .unwrap();

        assert_eq!(
            results.iter().map(|result| &result.id).collect::<Vec<_>>(),
            ["matching"]
        );
    }

    #[test]
    fn conversation_search_interprets_a_year_without_a_date_filter() {
        let dir = TempDir::new().unwrap();
        let db = MemoryDb::open_at(dir.path().join("memory.db")).unwrap();
        db.insert_conversation("iran-2025", "News", "2025-06-01T09:00:00Z", "capture")
            .unwrap();
        db.insert_conversation("iran-2026", "News", "2026-06-01T09:00:00Z", "capture")
            .unwrap();
        for conversation_id in ["iran-2025", "iran-2026"] {
            db.add_conversation_segment(
                conversation_id,
                &ConversationSegment {
                    id: 0,
                    speaker_index: 0,
                    speaker_label: None,
                    text: "Discussed Iran and regional policy".into(),
                    start_secs: 0.0,
                    end_secs: None,
                    is_user: false,
                    person_id: None,
                },
            )
            .unwrap();
        }

        let results = db.search_conversations("Iran in 2025", None, 50).unwrap();

        assert_eq!(results.len(), 1);
        assert_eq!(results[0].id, "iran-2025");
        assert_eq!(
            results[0].snippet.as_deref(),
            Some("Discussed Iran and regional policy")
        );
    }

    #[test]
    fn finalizing_a_conversation_indexes_its_transcript_locally() {
        let dir = TempDir::new().unwrap();
        let db = MemoryDb::open_at(dir.path().join("memory.db")).unwrap();
        db.insert_conversation("local-index", "News", "2025-06-01T09:00:00Z", "capture")
            .unwrap();
        db.add_conversation_segment(
            "local-index",
            &ConversationSegment {
                id: 0,
                speaker_index: 0,
                speaker_label: None,
                text: "Discussed Iran and regional policy".into(),
                start_secs: 0.0,
                end_secs: None,
                is_user: false,
                person_id: None,
            },
        )
        .unwrap();
        db.finalize_conversation("local-index", "News").unwrap();

        assert!(db
            .brain
            .search("Iran", 10)
            .unwrap()
            .iter()
            .any(|hit| hit.slug == "conv-local-index"));
    }
}
