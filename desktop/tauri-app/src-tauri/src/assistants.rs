//! ponytail: one-table SQLite registry for proactive assistants.
//! Each assistant has a name, enabled flag, schedule, and config JSON blob.
//! Matches the native AssistantProtocol pattern but simpler.

use chrono::{DateTime, Local, NaiveDateTime, TimeZone, Timelike, Utc};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};

use crate::insight_engine;
use crate::local_inference;
use crate::memory::{db_path, proactive_briefing_in, MemoryDb};
use crate::scan;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssistantConfig {
    pub name: String,
    pub enabled: bool,
    pub schedule_seconds: Option<i64>,
    pub config_json: Option<String>,
    pub last_run_at: Option<String>,
    pub run_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssistantResult {
    pub assistant: String,
    pub output_json: Option<String>,
    pub error: Option<String>,
    pub duration_ms: i64,
    pub created_at: String,
}

static ASSISTANTS: OnceLock<Mutex<Connection>> = OnceLock::new();
static SCHEDULER_STARTED: AtomicBool = AtomicBool::new(false);
static RUNNING_ASSISTANTS: OnceLock<Mutex<RunLeases>> = OnceLock::new();
const MORNING_BRIEFING_HOUR: u32 = 8;

#[derive(Default)]
struct RunLeases {
    names: HashSet<String>,
}

impl RunLeases {
    fn claim(&mut self, name: &str) -> bool {
        self.names.insert(name.to_string())
    }

    fn release(&mut self, name: &str) {
        self.names.remove(name);
    }
}

enum ScheduleState {
    NotScheduled,
    Due { missed: bool },
}

fn schedule_state(config: &AssistantConfig, now: DateTime<Utc>) -> ScheduleState {
    if config.name == "morning_briefing" {
        return morning_briefing_schedule_state(config, now);
    }
    let Some(seconds) = config.schedule_seconds.filter(|seconds| *seconds > 0) else {
        return ScheduleState::NotScheduled;
    };
    if !config.enabled {
        return ScheduleState::NotScheduled;
    }
    let Some(last_run_at) = config.last_run_at.as_deref() else {
        return ScheduleState::Due { missed: false };
    };
    let Some(last_run_at) = NaiveDateTime::parse_from_str(last_run_at, "%Y-%m-%d %H:%M:%S")
        .ok()
        .map(|value| Utc.from_utc_datetime(&value))
    else {
        return ScheduleState::Due { missed: true };
    };
    let elapsed = now.signed_duration_since(last_run_at).num_seconds();
    if elapsed < seconds {
        ScheduleState::NotScheduled
    } else {
        ScheduleState::Due {
            missed: elapsed >= seconds.saturating_mul(2),
        }
    }
}

fn morning_briefing_schedule_state(config: &AssistantConfig, now: DateTime<Utc>) -> ScheduleState {
    if !config.enabled || now.with_timezone(&Local).hour() < MORNING_BRIEFING_HOUR {
        return ScheduleState::NotScheduled;
    }
    let today = now.with_timezone(&Local).date_naive();
    let last_run_day = config
        .last_run_at
        .as_deref()
        .and_then(|value| NaiveDateTime::parse_from_str(value, "%Y-%m-%d %H:%M:%S").ok())
        .map(|value| {
            Utc.from_utc_datetime(&value)
                .with_timezone(&Local)
                .date_naive()
        });
    if last_run_day == Some(today) {
        ScheduleState::NotScheduled
    } else {
        ScheduleState::Due {
            missed: last_run_day.is_some_and(|day| day < today.pred_opt().unwrap_or(today)),
        }
    }
}

fn running_assistants() -> &'static Mutex<RunLeases> {
    RUNNING_ASSISTANTS.get_or_init(|| Mutex::new(RunLeases::default()))
}

fn focus_summary_output(completed_runs: i64, total_duration_ms: i64, missed: bool) -> String {
    let total_minutes = total_duration_ms / 60_000;
    let action = if completed_runs == 0 {
        "Start a focus session"
    } else {
        "Continue your next focus session"
    };
    serde_json::json!({
        "kind": "focus_summary",
        "completed_runs": completed_runs,
        "total_minutes": total_minutes,
        "missed": missed,
        "action": action,
    })
    .to_string()
}

fn execute_focus_assistant(missed: bool) -> Result<String, String> {
    let conn = db().lock().unwrap_or_else(|e| e.into_inner());
    execute_focus_assistant_in(&conn, missed)
}

fn execute_focus_assistant_in(conn: &Connection, missed: bool) -> Result<String, String> {
    let (completed_runs, total_duration_ms): (i64, i64) = conn
        .query_row(
            "SELECT COUNT(*), COALESCE(SUM(duration_ms), 0) FROM assistant_results WHERE assistant = 'focus' AND output_json IS NOT NULL AND error IS NULL",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .map_err(|error| error.to_string())?;
    Ok(focus_summary_output(
        completed_runs,
        total_duration_ms,
        missed,
    ))
}

fn execute_morning_briefing(app: &AppHandle) -> Result<String, String> {
    let conn = Connection::open(db_path()).map_err(|error| error.to_string())?;
    conn.busy_timeout(Duration::from_secs(1))
        .map_err(|error| error.to_string())?;
    let briefing = proactive_briefing_in(&conn, &Local::now().format("%Y-%m-%d").to_string())?;
    let output = serde_json::to_string(&briefing).map_err(|error| error.to_string())?;
    app.emit("proactive-briefing", ())
        .map_err(|error| error.to_string())?;
    Ok(output)
}

fn execute_dream_cycle(app: &AppHandle) -> Result<String, String> {
    let memory = MemoryDb::open().map_err(|e| format!("dream: memory open: {e}"))?;
    let brain = memory.brain();
    let embedder = gbrain::HashEmbedder;
    let report = gbrain::run_nightly_cycle(brain, &embedder)
        .map_err(|e| format!("dream cycle failed: {e}"))?;
    let output = serde_json::json!({
        "hypothesis_pages": report.hypothesis_pages,
        "links_added": report.links_added,
        "chunks_indexed": report.chunks_indexed,
        "loops_closed": report.loops_closed,
    });
    let _ = app.emit("graph-updated", serde_json::json!({"source": "dream"}));
    Ok(output.to_string())
}

fn execute_scan_assistant(app: &AppHandle) -> Result<String, String> {
    let roots = crate::configured_scan_roots(app);
    let snap = scan::scan_workspace_with_roots(Some(&roots));
    let memory = MemoryDb::open().map_err(|e| format!("scan: memory open: {e}"))?;
    scan::persist_scan(&memory, &snap)?;
    let indexed = scan::index_file_contents(&memory, &roots)?;
    let output = serde_json::json!({
        "file_count": snap.file_count,
        "project_count": snap.project_names.len(),
        "technology_count": snap.technologies.len(),
        "documents_indexed": indexed,
    });
    let _ = app.emit("scan-completed", &snap);
    Ok(output.to_string())
}

/// Run rotary's background review on recent chat history to extract
/// learning signals (user corrections, techniques, skill gaps) and
/// apply them to the skill engine.
fn execute_skill_review_assistant(app: &AppHandle) -> Result<String, String> {
    use rx4::background_review::BackgroundReviewer;
    use rx4::skill_engine::{ConversationTurn, SkillEngine, SkillOutcome};

    let home = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::PathBuf::from("."));
    let skills_dir = home.join(".agents").join("skills");
    let mut engine = SkillEngine::new(skills_dir);
    engine.load().ok();

    let memory = MemoryDb::open().map_err(|e| format!("skill_review: memory: {e}"))?;
    let messages = memory
        .list_chat()
        .map_err(|e| format!("skill_review: list_chat: {e}"))?;
    if messages.is_empty() {
        return Ok(
            serde_json::json!({"kind":"skill_review","reviews":0,"reason":"no recent conversation"})
                .to_string(),
        );
    }

    let turns: Vec<ConversationTurn> = messages
        .iter()
        .map(|msg| ConversationTurn {
            role: msg.sender.clone(),
            content: msg.text.clone(),
            tool_calls: Vec::new(),
        })
        .collect();

    let mut reviewer = BackgroundReviewer::new(&mut engine);
    let reviews = reviewer
        .review_conversation(&turns, SkillOutcome::Success)
        .map_err(|e| format!("skill_review: {e}"))?;

    let signals: Vec<String> = reviews.iter().map(|r| format!("{:?}", r.signal)).collect();
    reviewer
        .apply_review(&reviews)
        .map_err(|e| format!("skill_review apply: {e}"))?;

    let _ = engine.save();
    let _ = app.emit(
        "skills-updated",
        serde_json::json!({"source":"skill_review"}),
    );

    Ok(serde_json::json!({
        "kind": "skill_review",
        "reviews": reviews.len(),
        "signals": signals,
    })
    .to_string())
}

/// Run rotary's skill curator to audit skill lifecycle and apply
/// suggestions (archive stale skills, mark old ones stale, consolidate).
fn execute_skill_curator_assistant(app: &AppHandle) -> Result<String, String> {
    use rx4::skill_curator::{CuratorConfig, SkillCurator};
    use rx4::skill_engine::SkillEngine;

    let home = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::PathBuf::from("."));
    let skills_dir = home.join(".agents").join("skills");
    let mut engine = SkillEngine::new(skills_dir);
    engine.load().ok();

    let curator = SkillCurator::new(CuratorConfig::default());
    let suggestions = curator.audit(&engine);
    let count = suggestions.len();
    curator
        .apply_suggestions(&mut engine, &suggestions)
        .map_err(|e| format!("skill_curator apply: {e}"))?;

    let _ = engine.save();
    let _ = app.emit(
        "skills-updated",
        serde_json::json!({"source":"skill_curator"}),
    );

    Ok(serde_json::json!({
        "kind": "skill_curator",
        "suggestions": count,
        "details": suggestions.iter().map(|s| {
            serde_json::json!({
                "skill": s.skill_name,
                "kind": format!("{:?}", s.kind),
                "reason": s.reason,
            })
        }).collect::<Vec<_>>(),
    })
    .to_string())
}

fn execute_local_assistant(
    name: &str,
    missed: bool,
    app: &AppHandle,
) -> Option<Result<String, String>> {
    match name {
        "focus" => Some(execute_focus_assistant(missed)),
        "morning_briefing" => Some(execute_morning_briefing(app)),
        "dream" => Some(execute_dream_cycle(app)),
        "scan" => Some(execute_scan_assistant(app)),
        "skill_review" => Some(execute_skill_review_assistant(app)),
        "skill_curator" => Some(execute_skill_curator_assistant(app)),
        _ => None,
    }
}

fn directive<'a>(text: &'a str, prefixes: &[&str]) -> Option<&'a str> {
    let trimmed = text.trim();
    prefixes.iter().find_map(|prefix| {
        trimmed
            .get(..prefix.len())
            .filter(|candidate| candidate.eq_ignore_ascii_case(prefix))
            .map(|_| trimmed[prefix.len()..].trim())
            .filter(|candidate| !candidate.is_empty())
    })
}

fn execute_task_assistant(memory: &MemoryDb, text: &str, source: &str) -> Result<String, String> {
    let Some(title) = directive(text, &["todo:", "task:", "action:", "remind me to "]) else {
        return Ok(serde_json::json!({"kind":"task","created":false}).to_string());
    };
    if memory
        .list_tasks(Some("incomplete"))?
        .iter()
        .any(|task| task.title.eq_ignore_ascii_case(title))
    {
        return Ok(serde_json::json!({"kind":"task","created":false,"duplicate":true}).to_string());
    }
    let task = memory.create_task(title, source, "medium", None, &[])?;
    Ok(serde_json::json!({"kind":"task","created":true,"task_id":task.id}).to_string())
}

fn execute_memory_assistant(memory: &MemoryDb, text: &str, source: &str) -> Result<String, String> {
    let Some(content) = directive(text, &["remember:", "memory:"]) else {
        return Ok(serde_json::json!({"kind":"memory","saved":0}).to_string());
    };
    let saved = memory.import_memories(source, &[content.to_string()])?;
    Ok(serde_json::json!({"kind":"memory","saved":saved}).to_string())
}

fn execute_goal_assistant(memory: &MemoryDb, text: &str) -> Result<String, String> {
    let Some(title) = directive(text, &["goal:"]) else {
        return Ok(serde_json::json!({"kind":"goal","created":false}).to_string());
    };
    if memory
        .list_goals(Some("active"))?
        .iter()
        .any(|goal| goal.title.eq_ignore_ascii_case(title))
    {
        return Ok(serde_json::json!({"kind":"goal","created":false,"duplicate":true}).to_string());
    }
    let goal = memory.create_goal(title, "milestone", 1.0, "")?;
    Ok(serde_json::json!({"kind":"goal","created":true,"goal_id":goal.id}).to_string())
}

#[derive(Deserialize)]
struct ProactiveExtraction {
    kind: String,
    text: String,
}

fn local_extraction(name: &str, response: &str) -> Option<String> {
    let extraction: ProactiveExtraction = serde_json::from_str(response.trim()).ok()?;
    let text = extraction.text.trim();
    (extraction.kind == name && !text.is_empty() && text.len() <= 240)
        .then(|| format!("{name}: {text}"))
}

fn local_extractions(response: &str) -> Vec<(String, String)> {
    serde_json::from_str::<Vec<ProactiveExtraction>>(response.trim())
        .unwrap_or_default()
        .into_iter()
        .filter_map(|extraction| {
            let text = extraction.text.trim();
            matches!(extraction.kind.as_str(), "task" | "memory" | "goal")
                .then_some((extraction.kind, text.to_string()))
                .filter(|(_, text)| !text.is_empty() && text.len() <= 240)
        })
        .collect()
}

async fn model_extraction(name: &str, text: &str) -> Option<String> {
    if !local_inference::is_available() {
        return None;
    }
    let prompt = format!(
        "Extract one explicit {name} from this note if present. A task is a concrete commitment, memory is a durable preference or fact, and goal is an intended outcome. Return exactly JSON {{\"kind\":\"{name}\",\"text\":\"...\"}} only when the requested kind is explicit; otherwise return {{\"kind\":\"none\",\"text\":\"\"}}. Note: {text}"
    );
    let response = local_inference::respond(&prompt).await.ok()?;
    local_extraction(name, &response)
}

async fn model_extractions(text: &str) -> Vec<(String, String)> {
    if !local_inference::is_available() {
        return Vec::new();
    }
    let prompt = format!(
        "Extract up to one explicit task, memory, and goal from this note. A task is a concrete commitment, memory is a durable preference or fact, and goal is an intended outcome. Return exactly a JSON array of objects with kind task, memory, or goal and a concise text field. Return [] when none are explicit. Note: {text}"
    );
    local_inference::respond(&prompt)
        .await
        .ok()
        .map(|response| local_extractions(&response))
        .unwrap_or_default()
}

fn execute_insight_assistant(memory: &MemoryDb) -> Result<String, String> {
    let existing = memory
        .list_insights(false, 100)?
        .into_iter()
        .map(|insight| insight.insight_text)
        .collect::<HashSet<_>>();
    let mut stored = 0;
    for insight in insight_engine::analyze(memory) {
        if existing.contains(&insight.text) {
            continue;
        }
        memory.generate_insight(
            &insight.text,
            Some(&insight.headline),
            Some(&insight.reasoning),
            &insight.category,
            &insight.source,
            insight.confidence,
        )?;
        stored += 1;
    }
    Ok(serde_json::json!({"kind":"insight","stored":stored}).to_string())
}

fn execute_proactive_assistant(
    memory: &MemoryDb,
    name: &str,
    text: Option<&str>,
    source: &str,
) -> Result<String, String> {
    match name {
        "task" => execute_task_assistant(memory, text.unwrap_or_default(), source),
        "memory" => execute_memory_assistant(memory, text.unwrap_or_default(), source),
        "goal" => execute_goal_assistant(memory, text.unwrap_or_default()),
        "insight" => execute_insight_assistant(memory),
        "morning_briefing" => serde_json::to_string(
            &memory.proactive_briefing(&chrono::Local::now().format("%Y-%m-%d").to_string())?,
        )
        .map_err(|error| error.to_string()),
        _ => Err(format!("no proactive executor configured for {name}")),
    }
}

fn assistant_enabled(name: &str) -> bool {
    let conn = db().lock().unwrap_or_else(|error| error.into_inner());
    conn.query_row(
        "SELECT enabled FROM assistants WHERE name = ?1",
        [name],
        |row| row.get::<_, bool>(0),
    )
    .unwrap_or(true)
}

fn record_proactive_assistant_run(
    memory: &MemoryDb,
    name: &str,
    text: Option<&str>,
    source: &str,
    model_text: Option<&str>,
) -> Result<Option<String>, String> {
    if !assistant_enabled(name) {
        return Ok(None);
    }
    let started = Instant::now();
    let result = execute_proactive_assistant(memory, name, model_text.or(text), source);
    let record = AssistantResult {
        assistant: name.to_string(),
        output_json: result.as_ref().ok().cloned(),
        error: result.as_ref().err().cloned(),
        duration_ms: started.elapsed().as_millis().try_into().unwrap_or(i64::MAX),
        created_at: Utc::now().format("%Y-%m-%d %H:%M:%S").to_string(),
    };
    record_assistant_run(record)?;
    result.map(Some)
}

pub async fn run_proactive_assistant(
    memory: &MemoryDb,
    name: &str,
    text: Option<&str>,
    source: &str,
    model_enabled: bool,
) -> Result<Option<String>, String> {
    let model_text = match (model_enabled, name) {
        (true, "task" | "memory" | "goal") => {
            model_extraction(name, text.unwrap_or_default()).await
        }
        _ => None,
    };
    record_proactive_assistant_run(memory, name, text, source, model_text.as_deref())
}

pub async fn run_proactive_assistants(
    memory: &MemoryDb,
    text: &str,
    source: &str,
    model_enabled: bool,
) {
    let model_texts = if model_enabled {
        model_extractions(text).await
    } else {
        Vec::new()
    };
    for name in ["task", "memory", "goal", "insight"] {
        let model_text = model_texts
            .iter()
            .find(|(kind, _)| kind == name)
            .map(|(_, text)| format!("{name}: {text}"));
        let _ =
            record_proactive_assistant_run(memory, name, Some(text), source, model_text.as_deref());
    }
}

fn dispatch_due_assistants(app: &AppHandle, now: DateTime<Utc>) {
    for config in list_assistants() {
        let ScheduleState::Due { missed } = schedule_state(&config, now) else {
            continue;
        };
        let claimed = {
            let mut leases = running_assistants()
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            leases.claim(&config.name)
        };
        if !claimed {
            continue;
        }
        let started = Instant::now();
        let execution = execute_local_assistant(&config.name, missed, app);
        let (output_json, error) = match execution {
            Some(Ok(output_json)) => (Some(output_json), None),
            Some(Err(error)) => (None, Some(error)),
            None if missed => (
                None,
                Some("missed scheduled run; no local executor configured".to_string()),
            ),
            None => (None, Some("no local executor configured".to_string())),
        };
        let _ = record_assistant_run(AssistantResult {
            assistant: config.name.clone(),
            output_json,
            error,
            duration_ms: started.elapsed().as_millis().try_into().unwrap_or(i64::MAX),
            created_at: now.format("%Y-%m-%d %H:%M:%S").to_string(),
        });
        let mut leases = running_assistants()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        leases.release(&config.name);
    }
}

pub fn start_scheduler(app: AppHandle) {
    if SCHEDULER_STARTED.swap(true, Ordering::AcqRel) {
        return;
    }
    let _ = std::thread::Builder::new()
        .name("omi-assistant-scheduler".to_string())
        .spawn(move || loop {
            dispatch_due_assistants(&app, Utc::now());
            std::thread::sleep(Duration::from_secs(1));
        });
}

fn db() -> &'static Mutex<Connection> {
    ASSISTANTS.get_or_init(|| {
        let dir = dirs_next();
        let path = dir.join("assistants.db");
        let conn = Connection::open(&path).expect("assistants db open");
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS assistants (
                name TEXT PRIMARY KEY,
                enabled INTEGER NOT NULL DEFAULT 1,
                schedule_seconds INTEGER,
                config_json TEXT,
                last_run_at TEXT,
                run_count INTEGER NOT NULL DEFAULT 0
            );
            CREATE TABLE IF NOT EXISTS assistant_results (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                assistant TEXT NOT NULL,
                output_json TEXT,
                error TEXT,
                duration_ms INTEGER NOT NULL DEFAULT 0,
                created_at TEXT NOT NULL DEFAULT (datetime('now'))
            );
            INSERT OR IGNORE INTO assistants (name, enabled, schedule_seconds) VALUES
                ('focus', 1, 3600),
                ('task', 1, NULL),
                ('memory', 1, NULL),
                ('goal', 1, NULL),
                ('insight', 1, NULL),
                ('morning_briefing', 1, 86400),
                ('dream', 1, 14400),
                ('scan', 1, 1800),
                ('skill_review', 1, 7200),
                ('skill_curator', 1, 21600);
            UPDATE assistants SET schedule_seconds = 86400 WHERE name = 'morning_briefing' AND schedule_seconds IS NULL;",
        )
        .expect("assistants schema");
        Mutex::new(conn)
    })
}

fn dirs_next() -> std::path::PathBuf {
    let home = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::PathBuf::from("."));
    let dir = home.join(".omi-tauri");
    std::fs::create_dir_all(&dir).ok();
    dir
}

#[tauri::command]
pub fn list_assistants() -> Vec<AssistantConfig> {
    let conn = db().lock().unwrap_or_else(|e| e.into_inner());
    let mut stmt = conn
        .prepare("SELECT name, enabled, schedule_seconds, config_json, last_run_at, run_count FROM assistants ORDER BY name")
        .unwrap();
    stmt.query_map([], |row| {
        Ok(AssistantConfig {
            name: row.get(0)?,
            enabled: row.get::<_, bool>(1)?,
            schedule_seconds: row.get(2)?,
            config_json: row.get(3)?,
            last_run_at: row.get(4)?,
            run_count: row.get(5)?,
        })
    })
    .unwrap()
    .filter_map(|r| r.ok())
    .collect()
}

#[tauri::command]
pub fn upsert_assistant(config: AssistantConfig) -> Result<(), String> {
    let conn = db().lock().unwrap_or_else(|e| e.into_inner());
    conn.execute(
        "INSERT INTO assistants (name, enabled, schedule_seconds, config_json) VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT(name) DO UPDATE SET enabled=excluded.enabled, schedule_seconds=excluded.schedule_seconds, config_json=excluded.config_json",
        rusqlite::params![config.name, config.enabled as i32, config.schedule_seconds, config.config_json],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub fn delete_assistant(name: String) -> Result<(), String> {
    let conn = db().lock().unwrap_or_else(|e| e.into_inner());
    conn.execute(
        "DELETE FROM assistants WHERE name = ?1",
        rusqlite::params![name],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub fn list_assistant_results(limit: Option<i64>) -> Vec<AssistantResult> {
    let conn = db().lock().unwrap_or_else(|e| e.into_inner());
    let limit = limit.unwrap_or(50);
    let mut stmt = conn
        .prepare(
            "SELECT assistant, output_json, error, duration_ms, created_at FROM assistant_results ORDER BY id DESC LIMIT ?1",
        )
        .unwrap();
    stmt.query_map(rusqlite::params![limit], |row| {
        Ok(AssistantResult {
            assistant: row.get(0)?,
            output_json: row.get(1)?,
            error: row.get(2)?,
            duration_ms: row.get(3)?,
            created_at: row.get(4)?,
        })
    })
    .unwrap()
    .filter_map(|r| r.ok())
    .collect()
}

#[tauri::command]
pub fn record_assistant_run(result: AssistantResult) -> Result<(), String> {
    let conn = db().lock().unwrap_or_else(|e| e.into_inner());
    record_assistant_run_in(&conn, &result)
}

fn record_assistant_run_in(conn: &Connection, result: &AssistantResult) -> Result<(), String> {
    conn.execute(
        "INSERT INTO assistant_results (assistant, output_json, error, duration_ms, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
        rusqlite::params![result.assistant, result.output_json, result.error, result.duration_ms, result.created_at],
    )
    .map_err(|e| e.to_string())?;
    conn.execute(
        "UPDATE assistants SET last_run_at = datetime('now'), run_count = run_count + 1 WHERE name = ?1",
        rusqlite::params![result.assistant],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub fn get_focus_summary() -> Result<serde_json::Value, String> {
    let conn = db().lock().unwrap_or_else(|e| e.into_inner());
    let total: i64 = conn
        .query_row(
            "SELECT COALESCE(SUM(duration_ms),0) FROM assistant_results WHERE assistant='focus'",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0);
    let sessions: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM assistant_results WHERE assistant='focus'",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0);
    Ok(serde_json::json!({
        "total_focus_ms": total,
        "total_sessions": sessions,
        "avg_session_s": if sessions > 0 { total / sessions / 1000 } else { 0 },
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use gbrain::BrainEngine;
    use tempfile::TempDir;

    fn memory_db() -> (TempDir, MemoryDb) {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("memory.db");
        let db = MemoryDb {
            brain: BrainEngine::open_scoped(&path, "default").unwrap(),
            conn: Mutex::new(Connection::open(&path).unwrap()),
        };
        db.conn
            .lock()
            .unwrap()
            .execute_batch(
                "CREATE TABLE tasks (
                id TEXT PRIMARY KEY,
                title TEXT NOT NULL,
                description TEXT NOT NULL DEFAULT '',
                category TEXT NOT NULL DEFAULT '',
                status TEXT NOT NULL DEFAULT 'incomplete',
                priority TEXT NOT NULL DEFAULT 'medium',
                due_date TEXT,
                tags TEXT NOT NULL DEFAULT '[]',
                created_at TEXT NOT NULL DEFAULT '',
                updated_at TEXT NOT NULL DEFAULT ''
            );
            CREATE TABLE goals (
                id TEXT PRIMARY KEY,
                title TEXT NOT NULL,
                description TEXT NOT NULL DEFAULT '',
                goal_type TEXT NOT NULL,
                target REAL NOT NULL DEFAULT 1,
                min_val REAL,
                max_val REAL,
                progress REAL NOT NULL DEFAULT 0,
                status TEXT NOT NULL DEFAULT 'active',
                linked_task_ids TEXT NOT NULL DEFAULT '[]',
                reasoning TEXT,
                created_at TEXT NOT NULL DEFAULT '',
                updated_at TEXT NOT NULL DEFAULT ''
            );",
            )
            .unwrap();
        (dir, db)
    }

    fn config(last_run_at: Option<&str>) -> AssistantConfig {
        AssistantConfig {
            name: "focus".to_string(),
            enabled: true,
            schedule_seconds: Some(60),
            config_json: None,
            last_run_at: last_run_at.map(str::to_string),
            run_count: 0,
        }
    }

    fn morning_config(last_run_at: Option<&str>) -> AssistantConfig {
        AssistantConfig {
            name: "morning_briefing".to_string(),
            enabled: true,
            schedule_seconds: Some(86_400),
            config_json: None,
            last_run_at: last_run_at.map(str::to_string),
            run_count: 0,
        }
    }

    #[test]
    fn schedule_state_is_due_for_an_assistant_that_has_never_run() {
        let now = Utc.with_ymd_and_hms(2026, 7, 10, 12, 0, 0).unwrap();

        assert!(matches!(
            schedule_state(&config(None), now),
            ScheduleState::Due { missed: false }
        ));
    }

    #[test]
    fn schedule_state_marks_overdue_assistant_as_missed() {
        let now = Utc.with_ymd_and_hms(2026, 7, 10, 12, 3, 0).unwrap();

        assert!(matches!(
            schedule_state(&config(Some("2026-07-10 12:00:00")), now),
            ScheduleState::Due { missed: true }
        ));
    }

    #[test]
    fn morning_briefing_is_due_once_after_its_local_start_hour() {
        let now = Local
            .with_ymd_and_hms(2026, 7, 10, MORNING_BRIEFING_HOUR, 0, 0)
            .single()
            .unwrap()
            .with_timezone(&Utc);

        assert!(matches!(
            schedule_state(&morning_config(None), now),
            ScheduleState::Due { missed: false }
        ));
    }

    #[test]
    fn morning_briefing_waits_until_its_local_start_hour() {
        let now = Local
            .with_ymd_and_hms(2026, 7, 10, MORNING_BRIEFING_HOUR - 1, 0, 0)
            .single()
            .unwrap()
            .with_timezone(&Utc);

        assert!(matches!(
            schedule_state(&morning_config(None), now),
            ScheduleState::NotScheduled
        ));
    }

    #[test]
    fn run_leases_reject_a_second_concurrent_claim() {
        let mut leases = RunLeases::default();

        assert!(leases.claim("focus"));
        assert!(!leases.claim("focus"));
    }

    #[test]
    fn focus_executor_returns_a_start_action_without_prior_runs() {
        let output = focus_summary_output(0, 0, false);

        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&output)
                .unwrap()
                .get("action")
                .and_then(serde_json::Value::as_str),
            Some("Start a focus session")
        );
    }

    #[test]
    fn focus_executor_reports_completed_time_and_missed_state() {
        let output = focus_summary_output(3, 150_000, true);

        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&output)
                .unwrap()
                .get("total_minutes")
                .and_then(serde_json::Value::as_i64),
            Some(2)
        );
    }

    #[test]
    fn focus_executor_records_and_summarizes_local_runs() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE assistants (name TEXT PRIMARY KEY, last_run_at TEXT, run_count INTEGER NOT NULL DEFAULT 0);
             CREATE TABLE assistant_results (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                assistant TEXT NOT NULL,
                output_json TEXT,
                error TEXT,
                duration_ms INTEGER NOT NULL DEFAULT 0,
                created_at TEXT NOT NULL
             );",
        )
        .unwrap();
        conn.execute("INSERT INTO assistants (name) VALUES ('focus')", [])
            .unwrap();
        let result = AssistantResult {
            assistant: "focus".to_string(),
            output_json: Some("{\"kind\":\"focus_summary\"}".to_string()),
            error: None,
            duration_ms: 150_000,
            created_at: "2026-07-10 12:00:00".to_string(),
        };

        record_assistant_run_in(&conn, &result).unwrap();
        let output = execute_focus_assistant_in(&conn, true).unwrap();

        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&output)
                .unwrap()
                .get("completed_runs")
                .and_then(serde_json::Value::as_i64),
            Some(1)
        );
    }

    #[test]
    fn task_directive_accepts_explicit_action_text() {
        assert_eq!(
            directive("Action: send the recap", &["action:"]),
            Some("send the recap")
        );
    }

    #[test]
    fn directives_ignore_ordinary_notes() {
        assert_eq!(
            directive("We should send the recap", &["action:", "todo:"]),
            None
        );
    }

    #[test]
    fn task_executor_creates_an_explicit_action_once() {
        let (_dir, memory) = memory_db();

        let created = execute_task_assistant(&memory, "Action: send the recap", "meeting").unwrap();
        let duplicate =
            execute_task_assistant(&memory, "Action: send the recap", "meeting").unwrap();

        assert!(created.contains("\"created\":true"));
        assert!(duplicate.contains("\"duplicate\":true"));
    }

    #[test]
    fn goal_executor_creates_an_explicit_goal_once() {
        let (_dir, memory) = memory_db();

        let created = execute_goal_assistant(&memory, "Goal: ship the Tauri desktop app").unwrap();
        let duplicate =
            execute_goal_assistant(&memory, "Goal: ship the Tauri desktop app").unwrap();

        assert!(created.contains("\"created\":true"));
        assert!(duplicate.contains("\"duplicate\":true"));
    }

    #[test]
    fn local_extraction_accepts_only_the_requested_bounded_contract() {
        assert_eq!(
            local_extraction("task", r#"{"kind":"task","text":"send the recap"}"#),
            Some("task: send the recap".to_string())
        );
        assert!(local_extraction("task", r#"{"kind":"memory","text":"prefers email"}"#).is_none());
    }

    #[test]
    fn local_extractions_filter_unknown_and_empty_model_results() {
        assert_eq!(
            local_extractions(
                r#"[{"kind":"task","text":"send the recap"},{"kind":"unknown","text":"ignore"},{"kind":"goal","text":""}]"#
            ),
            vec![("task".to_string(), "send the recap".to_string())]
        );
    }
}
