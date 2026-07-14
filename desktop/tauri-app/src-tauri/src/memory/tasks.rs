use super::*;

impl MemoryDb {
    // --- Tasks ---
    pub fn list_tasks(&self, filter: Option<&str>) -> Result<Vec<Task>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let (where_clause, query) = match filter {
            Some("incomplete") => ("WHERE status = 'incomplete'",
                "SELECT id, title, description, category, status, priority, due_date, tags, created_at, updated_at FROM tasks WHERE status = 'incomplete' ORDER BY priority DESC, created_at DESC"),
            Some("complete") => ("WHERE status = 'complete'",
                "SELECT id, title, description, category, status, priority, due_date, tags, created_at, updated_at FROM tasks WHERE status = 'complete' ORDER BY updated_at DESC"),
            _ => ("",
                "SELECT id, title, description, category, status, priority, due_date, tags, created_at, updated_at FROM tasks ORDER BY CASE WHEN status = 'incomplete' THEN 0 ELSE 1 END, priority DESC, created_at DESC"),
        };
        let _ = where_clause;
        let mut stmt = conn.prepare(query).map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| {
                let tags_str: String = r.get::<_, String>(7).unwrap_or_default();
                let tags: Vec<String> = serde_json::from_str(&tags_str).unwrap_or_default();
                Ok(Task {
                    id: r.get(0)?,
                    title: r.get(1)?,
                    description: r.get(2)?,
                    category: r.get(3)?,
                    status: r.get(4)?,
                    priority: r.get(5)?,
                    due_date: r.get(6)?,
                    tags,
                    created_at: r.get(8)?,
                    updated_at: r.get(9)?,
                })
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())
    }

    pub fn create_task(
        &self,
        title: &str,
        category: &str,
        priority: &str,
        due_date: Option<&str>,
        tags: &[String],
    ) -> Result<Task, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        use std::time::{SystemTime, UNIX_EPOCH};
        let id = format!(
            "task-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        );
        let tags_json = serde_json::to_string(tags).unwrap_or_default();
        conn.execute(
            "INSERT INTO tasks (id, title, description, category, status, priority, due_date, tags) VALUES (?1, ?2, '', ?3, 'incomplete', ?4, ?5, ?6)",
            params![id, title, category, priority, due_date, tags_json],
        )
        .map_err(|e| e.to_string())?;
        let now = chrono::Utc::now().to_rfc3339();
        Ok(Task {
            id,
            title: title.to_string(),
            description: String::new(),
            category: category.to_string(),
            status: "incomplete".to_string(),
            priority: priority.to_string(),
            due_date: due_date.map(|s| s.to_string()),
            tags: tags.to_vec(),
            created_at: now.clone(),
            updated_at: now,
        })
    }

    pub fn update_task(
        &self,
        id: &str,
        title: Option<&str>,
        description: Option<&str>,
        category: Option<&str>,
        priority: Option<&str>,
        due_date: Option<&str>,
        tags: Option<&[String]>,
    ) -> Result<Task, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        if let Some(t) = title {
            conn.execute(
                "UPDATE tasks SET title = ?1, updated_at = datetime('now') WHERE id = ?2",
                params![t, id],
            )
            .map_err(|e| e.to_string())?;
        }
        if let Some(d) = description {
            conn.execute(
                "UPDATE tasks SET description = ?1, updated_at = datetime('now') WHERE id = ?2",
                params![d, id],
            )
            .map_err(|e| e.to_string())?;
        }
        if let Some(c) = category {
            conn.execute(
                "UPDATE tasks SET category = ?1, updated_at = datetime('now') WHERE id = ?2",
                params![c, id],
            )
            .map_err(|e| e.to_string())?;
        }
        if let Some(p) = priority {
            conn.execute(
                "UPDATE tasks SET priority = ?1, updated_at = datetime('now') WHERE id = ?2",
                params![p, id],
            )
            .map_err(|e| e.to_string())?;
        }
        if let Some(t) = due_date {
            conn.execute(
                "UPDATE tasks SET due_date = ?1, updated_at = datetime('now') WHERE id = ?2",
                params![t, id],
            )
            .map_err(|e| e.to_string())?;
        }
        if let Some(t) = tags {
            conn.execute(
                "UPDATE tasks SET tags = ?1, updated_at = datetime('now') WHERE id = ?2",
                params![serde_json::to_string(t).unwrap_or_default(), id],
            )
            .map_err(|e| e.to_string())?;
        }
        let mut stmt = conn.prepare("SELECT id, title, description, category, status, priority, due_date, tags, created_at, updated_at FROM tasks WHERE id = ?1").map_err(|e| e.to_string())?;
        let row = stmt
            .query_row(params![id], |r| {
                let tags_str: String = r.get::<_, String>(7).unwrap_or_default();
                let tags: Vec<String> = serde_json::from_str(&tags_str).unwrap_or_default();
                Ok(Task {
                    id: r.get(0)?,
                    title: r.get(1)?,
                    description: r.get(2)?,
                    category: r.get(3)?,
                    status: r.get(4)?,
                    priority: r.get(5)?,
                    due_date: r.get(6)?,
                    tags,
                    created_at: r.get(8)?,
                    updated_at: r.get(9)?,
                })
            })
            .map_err(|e| e.to_string())?;
        Ok(row)
    }

    pub fn toggle_task(&self, id: &str) -> Result<Task, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let current: String = conn
            .query_row("SELECT status FROM tasks WHERE id = ?1", params![id], |r| {
                r.get(0)
            })
            .map_err(|e| e.to_string())?;
        let new = if current == "complete" {
            "incomplete"
        } else {
            "complete"
        };
        conn.execute(
            "UPDATE tasks SET status = ?1, updated_at = datetime('now') WHERE id = ?2",
            params![new, id],
        )
        .map_err(|e| e.to_string())?;
        let mut stmt = conn.prepare("SELECT id, title, description, category, status, priority, due_date, tags, created_at, updated_at FROM tasks WHERE id = ?1").map_err(|e| e.to_string())?;
        let row = stmt
            .query_row(params![id], |r| {
                let tags_str: String = r.get::<_, String>(7).unwrap_or_default();
                let tags: Vec<String> = serde_json::from_str(&tags_str).unwrap_or_default();
                Ok(Task {
                    id: r.get(0)?,
                    title: r.get(1)?,
                    description: r.get(2)?,
                    category: r.get(3)?,
                    status: r.get(4)?,
                    priority: r.get(5)?,
                    due_date: r.get(6)?,
                    tags,
                    created_at: r.get(8)?,
                    updated_at: r.get(9)?,
                })
            })
            .map_err(|e| e.to_string())?;
        Ok(row)
    }

    pub fn delete_task(&self, id: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute("DELETE FROM tasks WHERE id = ?1", params![id])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn task_stats(&self) -> Result<(usize, usize, usize), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let total: i64 = conn
            .query_row("SELECT COUNT(*) FROM tasks", [], |r| r.get(0))
            .unwrap_or(0);
        let incomplete: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM tasks WHERE status = 'incomplete'",
                [],
                |r| r.get(0),
            )
            .unwrap_or(0);
        let complete: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM tasks WHERE status = 'complete'",
                [],
                |r| r.get(0),
            )
            .unwrap_or(0);
        Ok((total as usize, incomplete as usize, complete as usize))
    }

    // --- Goals ---
    pub fn list_goals(&self, status_filter: Option<&str>) -> Result<Vec<Goal>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let sql = match status_filter {
            Some("active") => "SELECT id, title, description, goal_type, target, min_val, max_val, progress, status, linked_task_ids, reasoning, created_at, updated_at FROM goals WHERE status = 'active' ORDER BY created_at DESC",
            Some("completed") => "SELECT id, title, description, goal_type, target, min_val, max_val, progress, status, linked_task_ids, reasoning, created_at, updated_at FROM goals WHERE status = 'completed' ORDER BY created_at DESC",
            _ => "SELECT id, title, description, goal_type, target, min_val, max_val, progress, status, linked_task_ids, reasoning, created_at, updated_at FROM goals ORDER BY created_at DESC",
        };
        let mut stmt = conn.prepare(sql).map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| {
                let ids: String = r.get::<_, String>(9).unwrap_or_default();
                let linked: Vec<String> = serde_json::from_str(&ids).unwrap_or_default();
                Ok(Goal {
                    id: r.get(0)?,
                    title: r.get(1)?,
                    description: r.get(2)?,
                    goal_type: r.get(3)?,
                    target: r.get::<_, f64>(4)?,
                    min_val: r.get(5)?,
                    max_val: r.get(6)?,
                    progress: r.get::<_, f64>(7)?,
                    status: r.get(8)?,
                    linked_task_ids: linked,
                    reasoning: r.get(10)?,
                    created_at: r.get(11)?,
                    updated_at: r.get(12)?,
                })
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())
    }

    pub fn create_goal(
        &self,
        title: &str,
        goal_type: &str,
        target: f64,
        description: &str,
    ) -> Result<Goal, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        use std::time::{SystemTime, UNIX_EPOCH};
        let id = format!(
            "goal-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        );
        conn.execute(
            "INSERT INTO goals (id, title, description, goal_type, target) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![id, title, description, goal_type, target],
        ).map_err(|e| e.to_string())?;
        Ok(Goal {
            id,
            title: title.into(),
            description: description.into(),
            goal_type: goal_type.into(),
            target,
            min_val: None,
            max_val: None,
            progress: 0.0,
            status: "active".into(),
            linked_task_ids: vec![],
            reasoning: None,
            created_at: String::new(),
            updated_at: String::new(),
        })
    }

    pub fn update_goal_progress(&self, id: &str, progress: f64) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute("UPDATE goals SET progress = ?1, status = CASE WHEN ?1 >= target THEN 'completed' ELSE status END, updated_at = datetime('now') WHERE id = ?2", params![progress, id])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn delete_goal(&self, id: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute("DELETE FROM goals WHERE id = ?1", params![id])
            .map_err(|e| e.to_string())?;
        Ok(())
    }
}
