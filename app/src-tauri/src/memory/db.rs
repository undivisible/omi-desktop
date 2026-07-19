use super::*;
use crate::memory::structs::{db_path, verify_omi_dir_within_home};
use std::path::PathBuf;
use std::sync::Mutex;

fn graph_nodes(nodes: Vec<MemoryNode>, limit: usize) -> Vec<MemoryNode> {
    let category_count = nodes
        .iter()
        .map(|node| node.node_type.as_str())
        .collect::<std::collections::HashSet<_>>()
        .len()
        .max(1);
    let per_category = limit.div_ceil(category_count);
    let mut counts = std::collections::HashMap::<&str, usize>::new();
    let mut selected = Vec::with_capacity(limit);
    let mut selected_ids = std::collections::HashSet::new();

    for node in &nodes {
        let count = counts.entry(&node.node_type).or_default();
        if *count < per_category && selected.len() < limit {
            selected_ids.insert(node.id.clone());
            selected.push(node.clone());
            *count += 1;
        }
    }
    for node in nodes {
        if selected.len() == limit {
            break;
        }
        if selected_ids.insert(node.id.clone()) {
            selected.push(node);
        }
    }
    selected
}

impl MemoryDb {
    pub fn open() -> Result<Self, String> {
        let path = db_path();
        let dir = path
            .parent()
            .ok_or_else(|| "memory database has no parent directory".to_string())?;
        std::fs::create_dir_all(dir).map_err(|e| format!("create ~/.omi: {e}"))?;
        verify_omi_dir_within_home(dir)?;
        Self::open_at(path)
    }

    pub(crate) fn open_at(path: PathBuf) -> Result<Self, String> {
        let dir = path
            .parent()
            .ok_or_else(|| "memory database has no parent directory".to_string())?;
        std::fs::create_dir_all(dir).map_err(|e| format!("create ~/.omi: {e}"))?;

        // 1. Open gbrain engine (creates pages/links/tags/… tables + FTS)
        let brain =
            BrainEngine::open_scoped(&path, "default").map_err(|e| format!("gbrain open: {e}"))?;

        // 2. Add chat table (gbrain schema has timeline but not raw chat)
        let conn = Connection::open(&path).map_err(|e| format!("conn: {e}"))?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS chat (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                sender TEXT NOT NULL,
                text TEXT NOT NULL,
                timestamp TEXT NOT NULL DEFAULT ''
            );",
        )
        .map_err(|e| format!("chat table: {e}"))?;

        let has_thread_id = conn
            .prepare("PRAGMA table_info(chat)")
            .and_then(|mut stmt| {
                stmt.query_map([], |row| row.get::<_, String>(1))?
                    .collect::<Result<Vec<_>, _>>()
            })
            .map_err(|e| format!("chat schema: {e}"))?
            .iter()
            .any(|column| column == "thread_id");
        if !has_thread_id {
            conn.execute(
                "ALTER TABLE chat ADD COLUMN thread_id TEXT NOT NULL DEFAULT 't-welcome'",
                [],
            )
            .map_err(|e| format!("chat migration: {e}"))?;
        }
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS chat_threads (
                id TEXT PRIMARY KEY,
                title TEXT NOT NULL,
                updated_at TEXT NOT NULL DEFAULT (datetime('now')),
                archived INTEGER NOT NULL DEFAULT 0,
                pinned INTEGER NOT NULL DEFAULT 0,
                personality TEXT NOT NULL DEFAULT '',
                is_companion INTEGER NOT NULL DEFAULT 0
            );",
        )
        .map_err(|e| format!("chat threads: {e}"))?;
        let has_archived = conn
            .prepare("PRAGMA table_info(chat_threads)")
            .and_then(|mut stmt| {
                stmt.query_map([], |row| row.get::<_, String>(1))?
                    .collect::<Result<Vec<_>, _>>()
            })
            .map_err(|e| format!("chat threads schema: {e}"))?
            .iter()
            .any(|column| column == "archived");
        if !has_archived {
            conn.execute(
                "ALTER TABLE chat_threads ADD COLUMN archived INTEGER NOT NULL DEFAULT 0",
                [],
            )
            .map_err(|e| format!("chat threads migration: {e}"))?;
        }
        let has_pinned = conn
            .prepare("PRAGMA table_info(chat_threads)")
            .and_then(|mut stmt| {
                stmt.query_map([], |row| row.get::<_, String>(1))?
                    .collect::<Result<Vec<_>, _>>()
            })
            .map_err(|e| format!("chat threads schema: {e}"))?
            .iter()
            .any(|column| column == "pinned");
        if !has_pinned {
            conn.execute(
                "ALTER TABLE chat_threads ADD COLUMN pinned INTEGER NOT NULL DEFAULT 0",
                [],
            )
            .map_err(|e| format!("chat threads migration: {e}"))?;
        }
        let has_personality = conn
            .prepare("PRAGMA table_info(chat_threads)")
            .and_then(|mut stmt| {
                stmt.query_map([], |row| row.get::<_, String>(1))?
                    .collect::<Result<Vec<_>, _>>()
            })
            .map_err(|e| format!("chat threads schema: {e}"))?
            .iter()
            .any(|column| column == "personality");
        if !has_personality {
            conn.execute(
                "ALTER TABLE chat_threads ADD COLUMN personality TEXT NOT NULL DEFAULT ''",
                [],
            )
            .map_err(|e| format!("chat threads migration: {e}"))?;
        }
        let has_companion = conn
            .prepare("PRAGMA table_info(chat_threads)")
            .and_then(|mut stmt| {
                stmt.query_map([], |row| row.get::<_, String>(1))?
                    .collect::<Result<Vec<_>, _>>()
            })
            .map_err(|e| format!("chat threads schema: {e}"))?
            .iter()
            .any(|column| column == "is_companion");
        if !has_companion {
            conn.execute(
                "ALTER TABLE chat_threads ADD COLUMN is_companion INTEGER NOT NULL DEFAULT 0",
                [],
            )
            .map_err(|e| format!("chat threads migration: {e}"))?;
        }
        conn.execute(
            "INSERT OR IGNORE INTO chat_threads (id, title, personality) VALUES ('t-welcome', 'Welcome', '')",
            [],
        )
        .map_err(|e| format!("welcome thread: {e}"))?;
        conn.execute(
            "INSERT INTO chat_threads (id, title, archived, pinned, personality, is_companion) VALUES ('t-companion', 'Companion', 0, 0, '', 1)
             ON CONFLICT(id) DO UPDATE SET title = 'Companion', archived = 0, pinned = 0, personality = COALESCE(personality, ''), is_companion = 1",
            [],
        )
        .map_err(|e| format!("companion thread: {e}"))?;

        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS live_notes (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                text TEXT NOT NULL,
                source TEXT NOT NULL DEFAULT 'manual',
                created_at TEXT NOT NULL DEFAULT (datetime('now'))
            );",
        )
        .map_err(|e| format!("live_notes table: {e}"))?;

        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS notes (
                path TEXT PRIMARY KEY,
                title TEXT NOT NULL,
                body TEXT NOT NULL,
                summary TEXT NOT NULL DEFAULT '',
                source TEXT NOT NULL DEFAULT 'manual',
                created_at TEXT NOT NULL DEFAULT (datetime('now')),
                updated_at TEXT NOT NULL DEFAULT (datetime('now'))
            );
            CREATE TABLE IF NOT EXISTS note_notebooks (
                name TEXT PRIMARY KEY,
                color TEXT NOT NULL
            );
            CREATE VIRTUAL TABLE IF NOT EXISTS notes_fts USING fts5(
                path UNINDEXED,
                title,
                body,
                summary
            );
            CREATE TRIGGER IF NOT EXISTS notes_ai AFTER INSERT ON notes BEGIN
                INSERT INTO notes_fts(path, title, body, summary)
                VALUES (new.path, new.title, new.body, new.summary);
            END;
            CREATE TRIGGER IF NOT EXISTS notes_ad AFTER DELETE ON notes BEGIN
                DELETE FROM notes_fts WHERE path = old.path;
            END;
            CREATE TRIGGER IF NOT EXISTS notes_au AFTER UPDATE ON notes BEGIN
                DELETE FROM notes_fts WHERE path = old.path;
                INSERT INTO notes_fts(path, title, body, summary)
                VALUES (new.path, new.title, new.body, new.summary);
            END;
            INSERT OR IGNORE INTO notes (path, title, body, summary, source, created_at, updated_at)
            SELECT
                'live-notes/' || id || '.md',
                'Live note ' || id,
                text,
                substr(trim(replace(replace(text, char(10), ' '), char(13), ' ')), 1, 280),
                source,
                created_at,
                created_at
            FROM live_notes;",
        )
        .map_err(|e| format!("notes tables: {e}"))?;

        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS conversations (
                id TEXT PRIMARY KEY,
                title TEXT NOT NULL DEFAULT '',
                started_at TEXT NOT NULL,
                ended_at TEXT,
                duration_secs INTEGER NOT NULL DEFAULT 0,
                speaker_count INTEGER NOT NULL DEFAULT 1,
                status TEXT NOT NULL DEFAULT 'recording',
                source TEXT DEFAULT 'capture'
            );
            CREATE TABLE IF NOT EXISTS conversation_segments (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                conversation_id TEXT NOT NULL,
                speaker_index INTEGER NOT NULL DEFAULT 0,
                speaker_label TEXT,
                text TEXT NOT NULL,
                start_secs REAL NOT NULL DEFAULT 0,
                end_secs REAL,
                is_user INTEGER NOT NULL DEFAULT 0,
                person_id TEXT,
                FOREIGN KEY (conversation_id) REFERENCES conversations(id)
            );
            CREATE TABLE IF NOT EXISTS chat_drafts (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                thread_id TEXT NOT NULL,
                text TEXT NOT NULL DEFAULT '',
                updated_at TEXT NOT NULL DEFAULT (datetime('now'))
            );

            CREATE TABLE IF NOT EXISTS projects (
                id TEXT PRIMARY KEY,
                title TEXT NOT NULL,
                instructions TEXT NOT NULL DEFAULT '',
                created_at TEXT NOT NULL DEFAULT (datetime('now')),
                updated_at TEXT NOT NULL DEFAULT (datetime('now'))
            );
            CREATE TABLE IF NOT EXISTS project_items (
                id TEXT PRIMARY KEY,
                project_id TEXT NOT NULL,
                title TEXT NOT NULL,
                content TEXT NOT NULL,
                source_type TEXT NOT NULL DEFAULT 'note',
                context_mode TEXT NOT NULL DEFAULT 'automatic',
                created_at TEXT NOT NULL DEFAULT (datetime('now')),
                updated_at TEXT NOT NULL DEFAULT (datetime('now')),
                FOREIGN KEY (project_id) REFERENCES projects(id)
            );
            CREATE TABLE IF NOT EXISTS project_chat_threads (
                project_id TEXT NOT NULL,
                thread_id TEXT NOT NULL,
                PRIMARY KEY (project_id, thread_id),
                FOREIGN KEY (project_id) REFERENCES projects(id),
                FOREIGN KEY (thread_id) REFERENCES chat_threads(id)
            );

            CREATE TABLE IF NOT EXISTS tasks (
                id TEXT PRIMARY KEY,
                title TEXT NOT NULL,
                description TEXT NOT NULL DEFAULT '',
                category TEXT NOT NULL DEFAULT 'no_deadline',
                status TEXT NOT NULL DEFAULT 'incomplete',
                priority TEXT NOT NULL DEFAULT 'medium',
                due_date TEXT,
                tags TEXT NOT NULL DEFAULT '[]',
                created_at TEXT NOT NULL DEFAULT (datetime('now')),
                updated_at TEXT NOT NULL DEFAULT (datetime('now'))
            );

            CREATE TABLE IF NOT EXISTS focus_sessions (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                name TEXT NOT NULL DEFAULT '',
                started_at TEXT NOT NULL,
                ended_at TEXT,
                duration_secs INTEGER,
                app_tracked TEXT NOT NULL DEFAULT '[]',
                note TEXT NOT NULL DEFAULT ''
            );

            CREATE TABLE IF NOT EXISTS goals (
                id TEXT PRIMARY KEY,
                title TEXT NOT NULL,
                description TEXT NOT NULL DEFAULT '',
                goal_type TEXT NOT NULL DEFAULT 'numeric',
                target REAL NOT NULL DEFAULT 0,
                min_val REAL,
                max_val REAL,
                progress REAL NOT NULL DEFAULT 0,
                status TEXT NOT NULL DEFAULT 'active',
                linked_task_ids TEXT NOT NULL DEFAULT '[]',
                reasoning TEXT,
                created_at TEXT NOT NULL DEFAULT (datetime('now')),
                updated_at TEXT NOT NULL DEFAULT (datetime('now'))
            );

            CREATE TABLE IF NOT EXISTS insights (
                id TEXT PRIMARY KEY,
                insight_text TEXT NOT NULL,
                headline TEXT,
                reasoning TEXT,
                category TEXT NOT NULL DEFAULT 'other',
                source_app TEXT NOT NULL DEFAULT 'Unknown',
                confidence REAL NOT NULL DEFAULT 0.5,
                context_summary TEXT NOT NULL DEFAULT '',
                current_activity TEXT NOT NULL DEFAULT '',
                created_at TEXT NOT NULL DEFAULT (datetime('now')),
                is_read INTEGER NOT NULL DEFAULT 0,
                is_dismissed INTEGER NOT NULL DEFAULT 0
            );",
        )
        .map_err(|e| format!("conversations tables: {e}"))?;
        let has_project_context_mode = conn
            .prepare("PRAGMA table_info(project_items)")
            .and_then(|mut stmt| {
                stmt.query_map([], |row| row.get::<_, String>(1))?
                    .collect::<Result<Vec<_>, _>>()
            })
            .map_err(|e| format!("project items schema: {e}"))?
            .iter()
            .any(|column| column == "context_mode");
        if !has_project_context_mode {
            conn.execute(
                "ALTER TABLE project_items ADD COLUMN context_mode TEXT NOT NULL DEFAULT 'automatic'",
                [],
            )
            .map_err(|e| format!("project items migration: {e}"))?;
        }
        // 3. Migrate legacy nodes/edges → gbrain pages/links if pages empty
        let page_count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM pages WHERE tenant_id='default' AND deleted=0",
                [],
                |r| r.get(0),
            )
            .unwrap_or(0);
        if page_count == 0 {
            let has_old: bool = conn
                .prepare("SELECT name FROM sqlite_master WHERE type='table' AND name='nodes'")
                .and_then(|mut s| s.exists([]))
                .unwrap_or(false);
            if has_old {
                let _ = conn.execute_batch(
                    "INSERT OR IGNORE INTO pages (tenant_id, slug, title, page_type, body, source, deleted, updated_at)
                     SELECT 'default', id, label, node_type, '', 'legacy', 0, datetime('now') FROM nodes;
                     INSERT OR IGNORE INTO links (tenant_id, from_slug, to_slug, rel, created_at)
                     SELECT 'default', source, target, label, datetime('now') FROM edges;",
                );
            }
        }

        // 4. Seed default user+omi if still empty
        let after: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM pages WHERE tenant_id='default' AND deleted=0",
                [],
                |r| r.get(0),
            )
            .unwrap_or(0);
        if after == 0 {
            brain
                .put_page("user", "User Profile", "user", "", "local")
                .map_err(|e| e.to_string())?;
            brain
                .put_page("omi", "Omi Assistant", "agent", "", "local")
                .map_err(|e| e.to_string())?;
            brain
                .add_link("user", "omi", "interacts_with")
                .map_err(|e| e.to_string())?;
        }

        Ok(MemoryDb {
            brain,
            conn: Mutex::new(conn),
        })
    }

    pub fn path_display() -> String {
        db_path().display().to_string()
    }
}

impl MemoryDb {
    /// Expose the underlying BrainEngine for advanced operations.
    pub fn brain(&self) -> &BrainEngine {
        &self.brain
    }

    /// Direct SQL connection for focus/insight/live_notes custom tables.
    pub fn conn(&self) -> Result<std::sync::MutexGuard<'_, Connection>, String> {
        self.conn.lock().map_err(|e| e.to_string())
    }

    pub fn graph(&self) -> Result<(Vec<MemoryNode>, Vec<MemoryEdge>), String> {
        const MAX_GRAPH_NODES: usize = 64;
        let mut nodes = self.list_nodes(None, None)?;
        nodes.retain(|node| node.id != "user" && node.id != "omi");
        let mut seen = std::collections::HashSet::new();
        nodes.retain(|node| seen.insert(node.id.clone()));
        nodes = graph_nodes(nodes, MAX_GRAPH_NODES.saturating_sub(2));
        if !nodes.iter().any(|node| node.id == "user") {
            nodes.push(MemoryNode {
                id: "user".into(),
                label: "User Profile".into(),
                node_type: "user".into(),
                created_at: String::new(),
            });
        }
        if !nodes.iter().any(|node| node.id == "omi") {
            nodes.push(MemoryNode {
                id: "omi".into(),
                label: "Omi Assistant".into(),
                node_type: "agent".into(),
                created_at: String::new(),
            });
        }
        nodes.truncate(MAX_GRAPH_NODES);
        let keep = nodes
            .iter()
            .map(|node| node.id.as_str())
            .collect::<std::collections::HashSet<_>>();
        let edges = self
            .list_edges()?
            .into_iter()
            .filter(|edge| {
                keep.contains(edge.source.as_str()) && keep.contains(edge.target.as_str())
            })
            .collect();
        Ok((nodes, edges))
    }

    // --- gbrain extras exposed to frontend ---
    pub fn search_memories(
        &self,
        query: &str,
        limit: usize,
    ) -> Result<Vec<(String, String, f32)>, String> {
        // returns (slug, title, score)
        let hits = self.brain.search(query, limit).map_err(|e| e.to_string())?;
        Ok(hits
            .into_iter()
            .map(|h| (h.slug, h.title, h.score))
            .collect())
    }

    pub fn brain_stats(&self) -> Result<(usize, usize, usize), String> {
        let s = self.brain.brain_stats().map_err(|e| e.to_string())?;
        Ok((s.page_count, s.link_count, s.tag_count))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(id: &str, node_type: &str) -> MemoryNode {
        MemoryNode {
            id: id.into(),
            label: id.into(),
            node_type: node_type.into(),
            created_at: String::new(),
        }
    }

    #[test]
    fn graph_nodes_keeps_recent_nodes_from_each_category() {
        let nodes = [
            node("document-1", "document"),
            node("document-2", "document"),
            node("project-1", "project"),
            node("application-1", "application"),
        ];
        let selected = graph_nodes(nodes.to_vec(), 3);
        assert_eq!(
            selected
                .iter()
                .map(|node| node.id.as_str())
                .collect::<Vec<_>>(),
            ["document-1", "project-1", "application-1"]
        );
    }
}
