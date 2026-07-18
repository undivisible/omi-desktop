use crate::memory::MemoryDb;
use chrono::{DateTime, Utc};
use serde::Serialize;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ProactiveKind {
    Task,
    Memory,
    Appointment,
    Note,
    Email,
    Reminder,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct ProactiveEvent {
    pub id: String,
    pub kind: ProactiveKind,
    pub title: String,
    pub detail: String,
    #[serde(skip_serializing)]
    pub score: i64,
}

pub(crate) fn parse_rfc3339(value: &str) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(value)
        .ok()
        .map(|value| value.with_timezone(&Utc))
}

pub(crate) fn parse_calendar_event(value: &str) -> Option<(&str, DateTime<Utc>, DateTime<Utc>)> {
    let (title, times) = value
        .strip_prefix("Calendar event: ")?
        .rsplit_once(" from ")?;
    let (start, end_and_location) = times.split_once(" to ")?;
    Some((
        title.trim(),
        parse_rfc3339(start)?,
        parse_rfc3339(end_and_location.split_whitespace().next()?)?,
    ))
}

fn rank(mut events: Vec<ProactiveEvent>) -> Vec<ProactiveEvent> {
    events.sort_by(|left, right| {
        right
            .score
            .cmp(&left.score)
            .then_with(|| left.id.cmp(&right.id))
    });
    events.truncate(6);
    events
}

fn recent_notes(memory: &MemoryDb) -> Vec<ProactiveEvent> {
    let conn = match memory.conn() {
        Ok(conn) => conn,
        Err(_) => return Vec::new(),
    };
    let mut stmt = match conn
        .prepare("SELECT path, title, summary, body FROM notes ORDER BY updated_at DESC LIMIT 5")
    {
        Ok(stmt) => stmt,
        Err(_) => return Vec::new(),
    };
    let rows = stmt.query_map([], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, String>(2)?,
            row.get::<_, String>(3)?,
        ))
    });
    let mut events = Vec::new();
    let Ok(rows) = rows else { return Vec::new() };
    for row in rows.flatten() {
        let (path, title, summary, body) = row;
        let title = title.trim();
        let title = if title.is_empty() {
            path.split('/').next_back().unwrap_or(&path).to_string()
        } else {
            title.to_string()
        };
        let detail = if summary.trim().is_empty() {
            body.trim().chars().take(80).collect::<String>()
        } else {
            summary.trim().chars().take(80).collect::<String>()
        };
        events.push(ProactiveEvent {
            id: format!("note:{path}"),
            kind: ProactiveKind::Note,
            title,
            detail: if detail.is_empty() {
                "Recent note".into()
            } else {
                detail
            },
            score: 60,
        });
    }
    events
}

fn recent_emails(memory: &MemoryDb) -> Vec<ProactiveEvent> {
    let conn = match memory.conn() {
        Ok(conn) => conn,
        Err(_) => return Vec::new(),
    };
    let mut stmt = match conn.prepare(
        "SELECT slug, title, source FROM pages
         WHERE tenant_id = 'default' AND deleted = 0
           AND (source = 'gmail' OR page_type = 'email')
         ORDER BY updated_at DESC LIMIT 5",
    ) {
        Ok(stmt) => stmt,
        Err(_) => return Vec::new(),
    };
    let rows = stmt.query_map([], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, String>(2)?,
        ))
    });
    let mut events = Vec::new();
    let Ok(rows) = rows else { return Vec::new() };
    for row in rows.flatten() {
        let (slug, title, source) = row;
        let title = title.trim();
        let title = if title.is_empty() {
            "Email".into()
        } else {
            title.to_string()
        };
        events.push(ProactiveEvent {
            id: format!("email:{slug}"),
            kind: ProactiveKind::Email,
            title,
            detail: format!("Recent email from {source}"),
            score: 60,
        });
    }
    events
}

fn upcoming_reminders(memory: &MemoryDb, now: DateTime<Utc>) -> Vec<ProactiveEvent> {
    let tasks = memory.list_tasks(Some("incomplete")).unwrap_or_default();
    let mut events = Vec::new();
    for task in tasks {
        let Some(due_str) = task.due_date.as_deref() else {
            continue;
        };
        let Some(due) = parse_rfc3339(due_str) else {
            continue;
        };
        let seconds = due.signed_duration_since(now).num_seconds();
        if !(86_400..=604_800).contains(&seconds) {
            continue;
        }
        let days = (seconds as f64 / 86_400.0).ceil() as i64;
        let detail = if days == 1 {
            "Due tomorrow".to_string()
        } else {
            format!("Due in {days} days")
        };
        events.push(ProactiveEvent {
            id: format!("reminder:{}", task.id),
            kind: ProactiveKind::Reminder,
            title: task.title,
            detail,
            score: 55,
        });
    }
    events
}

pub fn list(memory: &MemoryDb, now: DateTime<Utc>) -> Vec<ProactiveEvent> {
    let mut events = Vec::new();

    for task in memory.list_tasks(Some("incomplete")).unwrap_or_default() {
        let due = task.due_date.as_deref().and_then(parse_rfc3339);
        let seconds = due.map(|due| due.signed_duration_since(now).num_seconds());
        let due_soon = seconds.is_some_and(|seconds| (-3600..=86_400).contains(&seconds));
        if task.priority != "high" && !due_soon {
            continue;
        }
        let detail = match seconds {
            Some(seconds) if seconds < 0 => "Overdue",
            Some(seconds) if seconds < 3600 => "Due within the hour",
            Some(_) => "Due today",
            None => "High priority task",
        };
        events.push(ProactiveEvent {
            id: format!("task:{}", task.id),
            kind: ProactiveKind::Task,
            title: task.title,
            detail: detail.to_string(),
            score: if due_soon { 90 } else { 80 },
        });
    }

    for insight in memory.list_insights(false, 20).unwrap_or_default() {
        if insight.is_read || insight.confidence < 0.7 {
            continue;
        }
        events.push(ProactiveEvent {
            id: format!("memory:{}", insight.id),
            kind: ProactiveKind::Memory,
            title: insight.headline.unwrap_or(insight.insight_text),
            detail: "New memory insight".to_string(),
            score: 70,
        });
    }

    if let Ok(pages) = memory.brain().list_pages(Some("mem-calendar-"), 500) {
        for page in pages {
            let Some((title, start, end)) = parse_calendar_event(&page.title) else {
                continue;
            };
            let until_start = start.signed_duration_since(now).num_seconds();
            let active = start <= now && now < end;
            if !active && !(0..=86_400).contains(&until_start) {
                continue;
            }
            let (detail, score) = if active {
                ("In progress", 100)
            } else if until_start < 3600 {
                ("Starts within the hour", 95)
            } else {
                ("Today", 90)
            };
            events.push(ProactiveEvent {
                id: page.slug,
                kind: ProactiveKind::Appointment,
                title: title.to_string(),
                detail: detail.to_string(),
                score,
            });
        }
    }

    events.extend(recent_notes(memory));
    events.extend(recent_emails(memory));
    events.extend(upcoming_reminders(memory, now));

    rank(events)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranking_prefers_timely_tasks() {
        let events = rank(vec![
            ProactiveEvent {
                id: "memory:one".into(),
                kind: ProactiveKind::Memory,
                title: "Insight".into(),
                detail: "New memory insight".into(),
                score: 70,
            },
            ProactiveEvent {
                id: "task:one".into(),
                kind: ProactiveKind::Task,
                title: "Task".into(),
                detail: "High priority task".into(),
                score: 80,
            },
        ]);
        assert_eq!(events[0].detail, "High priority task");
    }

    #[test]
    fn calendar_parser_reads_imported_event_labels() {
        let (title, start, end) = parse_calendar_event(
            "Calendar event: Project sync from 2026-07-12T09:15:00Z to 2026-07-12T10:00:00Z Room 2",
        )
        .expect("calendar import format should parse");
        assert_eq!(title, "Project sync");
        assert_eq!(
            start,
            parse_rfc3339("2026-07-12T09:15:00Z").expect("valid time")
        );
        assert_eq!(
            end,
            parse_rfc3339("2026-07-12T10:00:00Z").expect("valid time")
        );
    }

    #[test]
    fn event_serialization_keeps_ranking_internal() {
        let event = ProactiveEvent {
            id: "task:one".into(),
            kind: ProactiveKind::Task,
            title: "Task".into(),
            detail: "High priority task".into(),
            score: 80,
        };
        let value = serde_json::to_value(event).expect("event should serialize");
        assert_eq!(value["kind"], "task");
        assert!(value.get("score").is_none());
    }
}
