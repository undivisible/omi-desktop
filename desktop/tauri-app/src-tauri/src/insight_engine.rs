//! Insight ML engine — generates insights from local data.
//! Reads conversations, tasks, focus sessions, and memory graph
//! to surface patterns, trends, and recommendations.

use crate::memory::{Conversation, FocusSession, MemoryDb, Task};
use chrono::{DateTime, Timelike, Utc};

pub struct InsightGen {
    pub text: String,
    pub headline: String,
    pub reasoning: String,
    pub category: String,
    pub confidence: f64,
    pub source: String,
}

/// Run the full insight analysis pipeline.
pub fn analyze(memory: &MemoryDb) -> Vec<InsightGen> {
    let mut insights = Vec::new();

    let convos = memory.list_conversations(100).unwrap_or_default();
    let tasks = memory.list_tasks(None).unwrap_or_default();
    let focus = memory.list_focus_sessions(50).unwrap_or_default();
    let (_nodes, _edges) = memory.graph().unwrap_or_default();

    // 1. Conversation volume trend
    if let Some(i) = analyze_conversation_trend(&convos) {
        insights.push(i);
    }

    // 2. Task completion rate
    if let Some(i) = analyze_task_completion(&tasks) {
        insights.push(i);
    }

    // 3. Focus time trend
    if let Some(i) = analyze_focus_trend(&focus) {
        insights.push(i);
    }

    // 4. Most active time of day
    if let Some(i) = analyze_active_hours(&convos) {
        insights.push(i);
    }

    insights
}

fn analyze_conversation_trend(convos: &[Conversation]) -> Option<InsightGen> {
    if convos.len() < 3 {
        return None;
    }
    let total = convos.len();
    let recent = convos
        .iter()
        .filter(|c| {
            if let Ok(dt) = DateTime::parse_from_rfc3339(&c.started_at) {
                let dt_utc: DateTime<Utc> = dt.with_timezone(&Utc);
                (Utc::now() - dt_utc).num_days() < 7
            } else {
                false
            }
        })
        .count();

    let pct = (recent as f64 / total as f64) * 100.0;
    let trend = if pct > 50.0 { "increasing" } else { "steady" };
    let headline = format!("{total} conversations recorded");
    let text = format!(
        "You've had {total} conversations total, with {recent} in the last week ({pct:.0}% recent). \
         Activity is {trend}.", trend = trend
    );
    Some(InsightGen {
        text,
        headline,
        reasoning: format!("{recent} of {total} conversations are from the past 7 days"),
        category: "productivity".into(),
        confidence: (pct / 100.0).clamp(0.3, 0.95),
        source: "local_analysis".into(),
    })
}

fn analyze_task_completion(tasks: &[Task]) -> Option<InsightGen> {
    if tasks.is_empty() {
        return None;
    }
    let total = tasks.len();
    let done = tasks.iter().filter(|t| t.status == "complete").count();
    let rate = if total > 0 {
        done as f64 / total as f64
    } else {
        0.0
    };
    let headline = format!("{done}/{total} tasks completed ({:.0}%)", rate * 100.0);
    let text = if rate > 0.5 {
        format!(
            "Strong task completion at {:.0}%. Keep it up!",
            rate * 100.0
        )
    } else {
        format!(
            "Task completion at {:.0}%. Try breaking down remaining tasks.",
            rate * 100.0
        )
    };
    Some(InsightGen {
        text,
        headline,
        reasoning: format!("{done} complete out of {total} tasks"),
        category: "productivity".into(),
        confidence: 0.7 + (rate * 0.2),
        source: "local_analysis".into(),
    })
}

fn analyze_focus_trend(sessions: &[FocusSession]) -> Option<InsightGen> {
    if sessions.len() < 2 {
        return None;
    }
    let total_mins: i64 = sessions
        .iter()
        .filter_map(|s| s.duration_secs)
        .map(|s| s / 60)
        .sum();
    let headline = format!("{:.0} min total focus time", total_mins as f64);
    let avg = total_mins as f64 / sessions.len() as f64;
    let text = format!(
        "Average focus session: {:.0} min across {} sessions.",
        avg,
        sessions.len()
    );
    Some(InsightGen {
        text,
        headline,
        reasoning: format!(
            "{} sessions, {:.0} min total, {:.0} min avg",
            sessions.len(),
            total_mins as f64,
            avg
        ),
        category: "productivity".into(),
        confidence: 0.6,
        source: "local_analysis".into(),
    })
}

fn analyze_active_hours(convos: &[Conversation]) -> Option<InsightGen> {
    if convos.is_empty() {
        return None;
    }
    let mut hours = [0u32; 24];
    for c in convos {
        if let Ok(dt) = DateTime::parse_from_rfc3339(&c.started_at) {
            hours[dt.hour() as usize] += 1;
        }
    }
    let peak = hours
        .iter()
        .enumerate()
        .max_by_key(|&(_, &c)| c)
        .map(|(h, _)| h)?;
    let headline = format!("Most active around {:02}:00", peak);
    Some(InsightGen {
        text: format!("Your conversations peak at {:02}:00. Consider scheduling focused work outside this window.", peak),
        headline,
        reasoning: format!("Peak hour {:02}:00 with {} conversations", peak, hours[peak]),
        category: "habits".into(),
        confidence: 0.5,
        source: "local_analysis".into(),
    })
}

/// Store generated insights directly into the DB.
pub fn generate_and_store(memory: &MemoryDb) -> Result<usize, String> {
    let insights = analyze(memory);
    let mut stored = 0usize;
    for i in &insights {
        memory
            .generate_insight(
                &i.text,
                Some(&i.headline),
                Some(&i.reasoning),
                &i.category,
                &i.source,
                i.confidence,
            )
            .map_err(|e| format!("store insight: {e}"))?;
        stored += 1;
    }
    Ok(stored)
}
