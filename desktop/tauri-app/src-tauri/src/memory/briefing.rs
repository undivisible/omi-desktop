use super::*;

#[derive(Serialize)]
pub struct ProactiveBriefing {
    pub open_tasks: usize,
    pub due_today: usize,
    pub calendar_events_today: usize,
    pub highlights: Vec<ProactiveHighlight>,
    pub summary: String,
}

#[derive(Serialize)]
pub struct ProactiveHighlight {
    pub kind: String,
    pub title: String,
    pub detail: String,
}

impl MemoryDb {
    pub fn proactive_briefing(&self, today: &str) -> Result<ProactiveBriefing, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        proactive_briefing_in(&conn, today)
    }
}

pub(crate) fn proactive_briefing_in(
    conn: &rusqlite::Connection,
    today: &str,
) -> Result<ProactiveBriefing, String> {
    let (open_tasks, due_today): (usize, usize) = conn
        .query_row(
            "SELECT COUNT(*), COUNT(CASE WHEN category = 'today' OR substr(due_date, 1, 10) = ?1 THEN 1 END) FROM tasks WHERE status = 'incomplete'",
            [today],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .map_err(|e| e.to_string())?;
    let calendar_events_today = conn
        .query_row(
            "SELECT COUNT(*) FROM pages WHERE source = 'calendar' AND deleted = 0 AND title LIKE ?1",
            [format!("Calendar event:% from {today}%")],
            |row| row.get(0),
        )
        .map_err(|e| e.to_string())?;
    let mut highlights = Vec::new();
    let mut task_statement = conn
        .prepare(
            "SELECT title, priority, due_date FROM tasks
             WHERE status = 'incomplete'
               AND (priority = 'high' OR category = 'today' OR substr(due_date, 1, 10) = ?1)
             ORDER BY CASE WHEN priority = 'high' THEN 0 ELSE 1 END, due_date ASC
             LIMIT 3",
        )
        .map_err(|e| e.to_string())?;
    let tasks = task_statement
        .query_map([today], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, Option<String>>(2)?,
            ))
        })
        .map_err(|e| e.to_string())?;
    for task in tasks {
        let (title, priority, due_date) = task.map_err(|e| e.to_string())?;
        highlights.push(ProactiveHighlight {
            kind: "task".to_string(),
            title,
            detail: if due_date
                .as_deref()
                .is_some_and(|date| date.starts_with(today))
            {
                "Due today".to_string()
            } else if priority == "high" {
                "High priority".to_string()
            } else {
                "Today".to_string()
            },
        });
    }
    let mut calendar_statement = conn
        .prepare(
            "SELECT title FROM pages
             WHERE source = 'calendar' AND deleted = 0 AND title LIKE ?1
             ORDER BY updated_at DESC
             LIMIT 3",
        )
        .map_err(|e| e.to_string())?;
    let calendar = calendar_statement
        .query_map([format!("Calendar event:% from {today}%")], |row| {
            row.get::<_, String>(0)
        })
        .map_err(|e| e.to_string())?;
    for event in calendar {
        let event = event.map_err(|e| e.to_string())?;
        let title = event
            .strip_prefix("Calendar event: ")
            .and_then(|event| event.split_once(" from ").map(|(title, _)| title))
            .unwrap_or(&event)
            .trim()
            .to_string();
        highlights.push(ProactiveHighlight {
            kind: "calendar".to_string(),
            title,
            detail: "Calendar today".to_string(),
        });
    }
    highlights.truncate(6);
    let mut parts = Vec::new();
    if calendar_events_today > 0 {
        parts.push(format!("{calendar_events_today} calendar events today"));
    }
    if due_today > 0 {
        parts.push(format!("{due_today} tasks due today"));
    } else if open_tasks > 0 {
        parts.push(format!("{open_tasks} open tasks"));
    }
    Ok(ProactiveBriefing {
        open_tasks,
        due_today,
        calendar_events_today,
        highlights,
        summary: if parts.is_empty() {
            "Nothing urgent is queued.".to_string()
        } else {
            format!("{}.", parts.join(" · "))
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;
    use tempfile::TempDir;

    #[test]
    fn briefing_counts_today_tasks_and_calendar_events() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("memory.db");
        let db = MemoryDb {
            brain: BrainEngine::open_scoped(&path, "default").unwrap(),
            conn: Mutex::new(Connection::open(&path).unwrap()),
        };
        let conn = db.conn.lock().unwrap();
        conn.execute_batch("CREATE TABLE tasks (title TEXT, status TEXT, category TEXT, priority TEXT, due_date TEXT);")
            .unwrap();
        conn.execute(
            "INSERT INTO tasks VALUES ('Today task', 'incomplete', 'today', 'medium', NULL)",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO tasks VALUES ('Due task', 'incomplete', 'later', 'high', '2026-07-12T09:00:00Z')",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO pages (tenant_id, slug, title, page_type, body, source, deleted, updated_at)
             VALUES ('default', 'calendar-standup', 'Calendar event: Standup from 2026-07-12T10:00:00Z', 'memory', '', 'calendar', 0, datetime('now'))",
            [],
        )
        .unwrap();
        drop(conn);

        let briefing = db.proactive_briefing("2026-07-12").unwrap();
        assert_eq!(briefing.open_tasks, 2);
        assert_eq!(briefing.due_today, 2);
        assert_eq!(briefing.calendar_events_today, 1);
        assert_eq!(briefing.highlights[0].title, "Due task");
    }
}
