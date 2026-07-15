use super::*;

impl MemoryDb {
    // --- Focus sessions ---
    pub fn list_focus_sessions(&self, limit: usize) -> Result<Vec<FocusSession>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare("SELECT id, name, started_at, ended_at, duration_secs, app_tracked, note FROM focus_sessions ORDER BY id DESC LIMIT ?1")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([limit as i64], |r| {
                let app_json: String = r.get::<_, String>(5).unwrap_or_default();
                let apps: Vec<String> = serde_json::from_str(&app_json).unwrap_or_default();
                Ok(FocusSession {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    started_at: r.get(2)?,
                    ended_at: r.get(3)?,
                    duration_secs: r.get(4)?,
                    app_tracked: apps,
                    note: r.get(6)?,
                })
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())
    }

    pub fn start_focus_session(
        &self,
        name: &str,
        app_tracked: &[String],
    ) -> Result<FocusSession, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let started = chrono::Utc::now().to_rfc3339();
        let apps_json = serde_json::to_string(app_tracked).unwrap_or_default();
        conn.execute(
            "INSERT INTO focus_sessions (name, started_at, app_tracked) VALUES (?1, ?2, ?3)",
            params![name, started, apps_json],
        )
        .map_err(|e| e.to_string())?;
        let id = conn.last_insert_rowid();
        Ok(FocusSession {
            id,
            name: name.to_string(),
            started_at: started,
            ended_at: None,
            duration_secs: None,
            app_tracked: app_tracked.to_vec(),
            note: String::new(),
        })
    }

    pub fn end_focus_session(&self, id: i64) -> Result<FocusSession, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let ended = chrono::Utc::now().to_rfc3339();
        conn.execute(
            "UPDATE focus_sessions SET ended_at = ?1, duration_secs = CAST((julianday(?1) - julianday(started_at)) * 86400 AS INTEGER) WHERE id = ?2",
            params![ended, id],
        )
        .map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare("SELECT id, name, started_at, ended_at, duration_secs, app_tracked, note FROM focus_sessions WHERE id = ?1")
            .map_err(|e| e.to_string())?;
        let session = stmt
            .query_row([id], |r| {
                let app_json: String = r.get::<_, String>(5).unwrap_or_default();
                let apps: Vec<String> = serde_json::from_str(&app_json).unwrap_or_default();
                Ok(FocusSession {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    started_at: r.get(2)?,
                    ended_at: r.get(3)?,
                    duration_secs: r.get(4)?,
                    app_tracked: apps,
                    note: r.get(6)?,
                })
            })
            .map_err(|e| e.to_string())?;
        Ok(session)
    }

    pub fn record_focus_activity(&self, id: i64, app: &str) -> Result<(), String> {
        let app = app.trim();
        if app.is_empty() {
            return Ok(());
        }
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let app_json: String = conn
            .query_row(
                "SELECT app_tracked FROM focus_sessions WHERE id = ?1 AND ended_at IS NULL",
                [id],
                |row| row.get(0),
            )
            .map_err(|e| e.to_string())?;
        let mut apps: Vec<String> = serde_json::from_str(&app_json).unwrap_or_default();
        if apps.iter().any(|tracked| tracked.eq_ignore_ascii_case(app)) {
            return Ok(());
        }
        apps.push(app.to_string());
        let app_json = serde_json::to_string(&apps).map_err(|e| e.to_string())?;
        conn.execute(
            "UPDATE focus_sessions SET app_tracked = ?1 WHERE id = ?2",
            params![app_json, id],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn get_focus_stats(&self) -> Result<(i64, f64), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let total: i64 = conn
            .query_row("SELECT COUNT(*) FROM focus_sessions", [], |r| r.get(0))
            .unwrap_or(0);
        let total_mins: f64 = conn
            .query_row(
                "SELECT COALESCE(SUM(duration_secs), 0) FROM focus_sessions WHERE ended_at IS NOT NULL",
                [],
                |r| r.get::<_, f64>(0),
            )
            .unwrap_or(0.0)
            / 60.0;
        Ok((total, total_mins))
    }

    // --- Insights ---
    pub fn list_insights(
        &self,
        show_dismissed: bool,
        limit: usize,
    ) -> Result<Vec<StoredInsight>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let sql = if show_dismissed {
            "SELECT id, insight_text, headline, reasoning, category, source_app, confidence, context_summary, current_activity, created_at, is_read, is_dismissed FROM insights ORDER BY created_at DESC LIMIT ?1"
        } else {
            "SELECT id, insight_text, headline, reasoning, category, source_app, confidence, context_summary, current_activity, created_at, is_read, is_dismissed FROM insights WHERE is_dismissed = 0 ORDER BY created_at DESC LIMIT ?1"
        };
        let mut stmt = conn.prepare(sql).map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([limit as i64], |r| {
                Ok(StoredInsight {
                    id: r.get(0)?,
                    insight_text: r.get(1)?,
                    headline: r.get(2)?,
                    reasoning: r.get(3)?,
                    category: r.get(4)?,
                    source_app: r.get(5)?,
                    confidence: r.get::<_, f64>(6)?,
                    context_summary: r.get(7)?,
                    current_activity: r.get(8)?,
                    created_at: r.get(9)?,
                    is_read: r.get::<_, i64>(10)? != 0,
                    is_dismissed: r.get::<_, i64>(11)? != 0,
                })
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())
    }

    pub fn generate_insight(
        &self,
        insight_text: &str,
        headline: Option<&str>,
        reasoning: Option<&str>,
        category: &str,
        source_app: &str,
        confidence: f64,
    ) -> Result<StoredInsight, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        use std::time::{SystemTime, UNIX_EPOCH};
        let id = format!(
            "ins-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        );
        let created = chrono::Utc::now().to_rfc3339();
        conn.execute(
            "INSERT INTO insights (id, insight_text, headline, reasoning, category, source_app, confidence, context_summary, current_activity, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, '', '', ?8)",
            params![id, insight_text, headline, reasoning, category, source_app, confidence, created],
        )
        .map_err(|e| e.to_string())?;
        Ok(StoredInsight {
            id,
            insight_text: insight_text.to_string(),
            headline: headline.map(str::to_string),
            reasoning: reasoning.map(str::to_string),
            category: category.to_string(),
            source_app: source_app.to_string(),
            confidence,
            context_summary: String::new(),
            current_activity: String::new(),
            created_at: created,
            is_read: false,
            is_dismissed: false,
        })
    }

    pub fn mark_insight_read(&self, id: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute("UPDATE insights SET is_read = 1 WHERE id = ?1", params![id])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn mark_all_insights_read(&self) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute("UPDATE insights SET is_read = 1 WHERE is_read = 0", [])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn dismiss_insight(&self, id: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "UPDATE insights SET is_dismissed = 1 WHERE id = ?1",
            params![id],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn delete_insight(&self, id: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute("DELETE FROM insights WHERE id = ?1", params![id])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn clear_insights(&self) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute("DELETE FROM insights", [])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    // --- Live Notes ---
    pub fn list_live_notes(&self, limit: usize) -> Result<Vec<LiveNote>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare(
                "SELECT id, text, source, created_at FROM live_notes ORDER BY id DESC LIMIT ?1",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([limit as i64], |r| {
                Ok(LiveNote {
                    id: r.get(0)?,
                    text: r.get(1)?,
                    source: r.get(2)?,
                    created_at: r.get(3)?,
                })
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())
    }

    pub fn create_live_note(&self, text: &str, source: &str) -> Result<LiveNote, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "INSERT INTO live_notes (text, source) VALUES (?1, ?2)",
            params![text, source],
        )
        .map_err(|e| e.to_string())?;
        let id = conn.last_insert_rowid();
        let created = chrono::Utc::now().to_rfc3339();
        Ok(LiveNote {
            id,
            text: text.to_string(),
            source: source.to_string(),
            created_at: created,
        })
    }

    pub fn delete_live_note(&self, id: i64) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute("DELETE FROM live_notes WHERE id = ?1", params![id])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn update_live_note(&self, id: i64, text: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "UPDATE live_notes SET text = ?1 WHERE id = ?2",
            params![text, id],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn search_live_notes(&self, query: &str, limit: usize) -> Result<Vec<LiveNote>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let like = format!("%{}%", query.replace('%', "%%"));
        let mut stmt = conn
            .prepare("SELECT id, text, source, created_at FROM live_notes WHERE text LIKE ?1 ORDER BY id DESC LIMIT ?2")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![like, limit as i64], |r| {
                Ok(LiveNote {
                    id: r.get(0)?,
                    text: r.get(1)?,
                    source: r.get(2)?,
                    created_at: r.get(3)?,
                })
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())
    }
    pub fn insight_stats(&self) -> Result<(usize, usize), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let total: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM insights WHERE is_dismissed = 0",
                [],
                |r| r.get(0),
            )
            .unwrap_or(0);
        let unread: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM insights WHERE is_dismissed = 0 AND is_read = 0",
                [],
                |r| r.get(0),
            )
            .unwrap_or(0);
        Ok((total as usize, unread as usize))
    }
}
