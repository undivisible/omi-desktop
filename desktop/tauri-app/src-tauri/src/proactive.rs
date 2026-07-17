use crate::memory::MemoryDb;
use chrono::{DateTime, Utc};
use serde::Serialize;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ProactiveKind {
    Task,
    Memory,
    Appointment,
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
