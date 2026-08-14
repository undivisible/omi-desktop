//! ponytail: Rewind Core — SQLite-backed timeline of user activity.
//! Stores observations (app usage, OCR screenshots, audio segments),
//! supports timeline queries, and indexes for search.
//! Matches native RewindDatabase + RewindModels + RewindIndexer.

use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::io::{Seek, SeekFrom, Write};
use std::sync::{LazyLock, Mutex, OnceLock};

const MAX_FRAME_BYTES: u64 = 8 * 1024 * 1024;
const MAX_AUDIO_BYTES: u64 = 32 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Observation {
    pub id: Option<i64>,
    pub app_bundle_id: Option<String>,
    pub app_name: Option<String>,
    pub window_title: Option<String>,
    pub ocr_text: Option<String>,
    pub screenshot_path: Option<String>,
    pub audio_segment_id: Option<i64>,
    pub start_timestamp: String,
    pub end_timestamp: Option<String>,
    pub duration_seconds: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimelineSegment {
    pub id: i64,
    pub app_name: Option<String>,
    pub preview_text: Option<String>,
    pub start_timestamp: String,
    pub end_timestamp: Option<String>,
    pub duration_seconds: f64,
    pub segment_type: String, // "app", "ocr", "audio"
    pub has_frame: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TranscriptionEntry {
    pub id: Option<i64>,
    pub observation_id: Option<i64>,
    pub text: String,
    pub speaker_label: Option<String>,
    pub confidence: Option<f64>,
    pub language: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActionItem {
    pub id: Option<i64>,
    pub observation_id: Option<i64>,
    pub text: String,
    pub completed: bool,
    pub priority: Option<String>,
    pub source: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MeetingRecord {
    pub id: Option<i64>,
    pub observation_id: i64,
    pub kind: String,
    pub text: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GoalRecord {
    pub id: Option<i64>,
    pub name: String,
    pub target: Option<f64>,
    pub current: f64,
    pub unit: Option<String>,
    pub deadline: Option<String>,
    pub completed: bool,
    pub created_at: String,
}

static REWIND: OnceLock<Mutex<Connection>> = OnceLock::new();

struct AudioRecording {
    path: std::path::PathBuf,
    file: std::fs::File,
    sample_rate: u32,
    data_bytes: u32,
}

static AUDIO_RECORDING: LazyLock<Mutex<Option<AudioRecording>>> =
    LazyLock::new(|| Mutex::new(None));

fn db() -> &'static Mutex<Connection> {
    REWIND.get_or_init(|| {
        let dir = dirs_rewind();
        let path = dir.join("rewind.db");
        let conn = Connection::open(&path).expect("rewind db open");
        initialize_schema(&conn).expect("rewind schema");
        Mutex::new(conn)
    })
}

fn initialize_schema(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS observations (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                app_bundle_id TEXT,
                app_name TEXT,
                window_title TEXT,
                ocr_text TEXT,
                screenshot_path TEXT,
                audio_segment_id INTEGER,
                start_timestamp TEXT NOT NULL DEFAULT (datetime('now')),
                end_timestamp TEXT,
                duration_seconds REAL NOT NULL DEFAULT 0
            );
            CREATE TABLE IF NOT EXISTS transcriptions (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                observation_id INTEGER,
                text TEXT NOT NULL DEFAULT '',
                speaker_label TEXT,
                confidence REAL,
                language TEXT,
                created_at TEXT NOT NULL DEFAULT (datetime('now'))
            );
            CREATE TABLE IF NOT EXISTS action_items (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                observation_id INTEGER,
                text TEXT NOT NULL DEFAULT '',
                completed INTEGER NOT NULL DEFAULT 0,
                priority TEXT,
                source TEXT,
                created_at TEXT NOT NULL DEFAULT (datetime('now'))
            );
            CREATE TABLE IF NOT EXISTS meeting_records (id INTEGER PRIMARY KEY AUTOINCREMENT, observation_id INTEGER NOT NULL, kind TEXT NOT NULL CHECK(kind IN ('note', 'decision')), text TEXT NOT NULL, created_at TEXT NOT NULL DEFAULT (datetime('now')));
            CREATE TABLE IF NOT EXISTS goals (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                name TEXT NOT NULL,
                target REAL,
                current REAL NOT NULL DEFAULT 0,
                unit TEXT,
                deadline TEXT,
                completed INTEGER NOT NULL DEFAULT 0,
                created_at TEXT NOT NULL DEFAULT (datetime('now'))
            );
            CREATE INDEX IF NOT EXISTS idx_obs_start ON observations(start_timestamp);
            CREATE INDEX IF NOT EXISTS idx_obs_app ON observations(app_name);
            CREATE INDEX IF NOT EXISTS idx_trans_obs ON transcriptions(observation_id);
            CREATE INDEX IF NOT EXISTS idx_meeting_records_obs ON meeting_records(observation_id);
            CREATE TABLE IF NOT EXISTS rewind_metadata (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );
            CREATE VIRTUAL TABLE IF NOT EXISTS observations_fts USING fts5(
                ocr_text,
                window_title,
                app_name,
                content='observations',
                content_rowid='id',
                tokenize='unicode61'
            );
            CREATE TRIGGER IF NOT EXISTS observations_fts_ai AFTER INSERT ON observations BEGIN
                INSERT INTO observations_fts(rowid, ocr_text, window_title, app_name)
                VALUES (new.id, new.ocr_text, new.window_title, new.app_name);
            END;
            CREATE TRIGGER IF NOT EXISTS observations_fts_ad AFTER DELETE ON observations BEGIN
                INSERT INTO observations_fts(observations_fts, rowid, ocr_text, window_title, app_name)
                VALUES ('delete', old.id, old.ocr_text, old.window_title, old.app_name);
            END;
            CREATE TRIGGER IF NOT EXISTS observations_fts_au AFTER UPDATE OF ocr_text, window_title, app_name ON observations BEGIN
                INSERT INTO observations_fts(observations_fts, rowid, ocr_text, window_title, app_name)
                VALUES ('delete', old.id, old.ocr_text, old.window_title, old.app_name);
                INSERT INTO observations_fts(rowid, ocr_text, window_title, app_name)
                VALUES (new.id, new.ocr_text, new.window_title, new.app_name);
            END;",
        )?;
    let has_audio_path = conn
        .prepare("PRAGMA table_info(observations)")?
        .query_map([], |row| row.get::<_, String>(1))?
        .collect::<Result<Vec<_>, _>>()?
        .iter()
        .any(|column| column == "audio_path");
    if !has_audio_path {
        conn.execute("ALTER TABLE observations ADD COLUMN audio_path TEXT", [])?;
    }
    let indexed: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM rewind_metadata WHERE key = 'observations_fts_v1')",
        [],
        |row| row.get(0),
    )?;
    if !indexed {
        conn.execute(
            "INSERT INTO observations_fts(observations_fts) VALUES ('rebuild')",
            [],
        )?;
        conn.execute(
            "INSERT INTO rewind_metadata(key, value) VALUES ('observations_fts_v1', '1')",
            [],
        )?;
    }
    Ok(())
}

fn dirs_rewind() -> std::path::PathBuf {
    let home = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::PathBuf::from("."));
    let dir = home.join(".omi-tauri");
    std::fs::create_dir_all(&dir).ok();
    if crate::memory::structs::verify_omi_dir_within_home(&dir).is_err() {
        return home.join(".omi-tauri");
    }
    dir
}

fn frame_root() -> std::path::PathBuf {
    dirs_rewind().join("rewind").join("screenshots")
}

fn audio_root() -> std::path::PathBuf {
    dirs_rewind().join("rewind").join("audio")
}

fn is_valid_frame_path(root: &std::path::Path, path: &std::path::Path) -> bool {
    path.starts_with(root)
        && path
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("jpg"))
}

fn canonicalize_if_exists(path: &std::path::Path) -> Result<Option<std::path::PathBuf>, String> {
    match path.canonicalize() {
        Ok(path) => Ok(Some(path)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.to_string()),
    }
}

fn is_valid_audio_path(root: &std::path::Path, path: &std::path::Path) -> bool {
    path.starts_with(root)
        && path
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("wav"))
}

fn wav_header(sample_rate: u32, data_bytes: u32) -> [u8; 44] {
    let byte_rate = sample_rate.saturating_mul(2);
    let mut header = [0; 44];
    header[0..4].copy_from_slice(b"RIFF");
    header[4..8].copy_from_slice(&(36u32.saturating_add(data_bytes)).to_le_bytes());
    header[8..12].copy_from_slice(b"WAVE");
    header[12..16].copy_from_slice(b"fmt ");
    header[16..20].copy_from_slice(&16u32.to_le_bytes());
    header[20..22].copy_from_slice(&1u16.to_le_bytes());
    header[22..24].copy_from_slice(&1u16.to_le_bytes());
    header[24..28].copy_from_slice(&sample_rate.to_le_bytes());
    header[28..32].copy_from_slice(&byte_rate.to_le_bytes());
    header[32..34].copy_from_slice(&2u16.to_le_bytes());
    header[34..36].copy_from_slice(&16u16.to_le_bytes());
    header[36..40].copy_from_slice(b"data");
    header[40..44].copy_from_slice(&data_bytes.to_le_bytes());
    header
}

pub fn begin_audio_recording(sample_rate: u32) -> Result<String, String> {
    let mut recording = AUDIO_RECORDING
        .lock()
        .map_err(|_| "Rewind audio storage is unavailable".to_string())?;
    if recording.is_some() {
        return Err("Rewind audio recording is already active".to_string());
    }
    let root = audio_root();
    std::fs::create_dir_all(&root).map_err(|error| error.to_string())?;
    let path = root.join(format!(
        "recording_{}.wav",
        chrono::Utc::now().timestamp_nanos_opt().unwrap_or_default()
    ));
    let mut file = std::fs::File::create(&path).map_err(|error| error.to_string())?;
    file.write_all(&wav_header(sample_rate, 0))
        .map_err(|error| error.to_string())?;
    *recording = Some(AudioRecording {
        path: path.clone(),
        file,
        sample_rate,
        data_bytes: 0,
    });
    Ok(path.to_string_lossy().into_owned())
}

pub fn append_audio_samples(samples: &[f32]) {
    let Ok(mut recording) = AUDIO_RECORDING.lock() else {
        return;
    };
    let Some(recording) = recording.as_mut() else {
        return;
    };
    let remaining = MAX_AUDIO_BYTES.saturating_sub(u64::from(recording.data_bytes));
    let sample_count = samples.len().min((remaining / 2) as usize);
    if sample_count == 0 {
        return;
    }
    let bytes: Vec<u8> = samples[..sample_count]
        .iter()
        .map(|sample| (sample.clamp(-1.0, 1.0) * i16::MAX as f32).round() as i16)
        .flat_map(i16::to_le_bytes)
        .collect();
    if recording.file.write_all(&bytes).is_ok() {
        recording.data_bytes = recording.data_bytes.saturating_add(bytes.len() as u32);
    }
}

pub fn finish_audio_recording() -> Result<(), String> {
    let Some(mut recording) = AUDIO_RECORDING
        .lock()
        .map_err(|_| "Rewind audio storage is unavailable".to_string())?
        .take()
    else {
        return Ok(());
    };
    recording
        .file
        .seek(SeekFrom::Start(0))
        .and_then(|_| {
            recording
                .file
                .write_all(&wav_header(recording.sample_rate, recording.data_bytes))
        })
        .and_then(|_| recording.file.flush())
        .map_err(|error| error.to_string())?;
    if recording.data_bytes == 0 {
        std::fs::remove_file(recording.path).map_err(|error| error.to_string())?;
    }
    Ok(())
}

fn timeline_search_pattern(query: &str) -> String {
    format!(
        "%{}%",
        query
            .replace('\\', "\\\\")
            .replace('%', "\\%")
            .replace('_', "\\_")
    )
}

fn timeline_fts_query(query: &str) -> Option<String> {
    let terms: Vec<_> = query
        .split(|character: char| !character.is_alphanumeric())
        .filter(|term| !term.is_empty())
        .map(|term| format!("\"{}\"", term.replace('"', "\"\"")))
        .collect();
    (!terms.is_empty()).then(|| terms.join(" AND "))
}

fn timeline_segment(row: &rusqlite::Row<'_>) -> rusqlite::Result<TimelineSegment> {
    Ok(TimelineSegment {
        id: row.get(0)?,
        app_name: row.get(1)?,
        preview_text: row.get(2)?,
        start_timestamp: row.get(3)?,
        end_timestamp: row.get(4)?,
        duration_seconds: row.get(5)?,
        segment_type: row.get(6)?,
        has_frame: row.get(7)?,
    })
}

// --- observation CRUD ---

#[tauri::command]
pub fn insert_observation(obs: Observation) -> Result<i64, String> {
    let conn = db().lock().unwrap_or_else(|e| e.into_inner());
    conn.execute(
        "INSERT INTO observations (app_bundle_id, app_name, window_title, ocr_text, screenshot_path, audio_segment_id, start_timestamp, end_timestamp, duration_seconds)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        rusqlite::params![
            obs.app_bundle_id, obs.app_name, obs.window_title, obs.ocr_text,
            obs.screenshot_path, obs.audio_segment_id,
            obs.start_timestamp, obs.end_timestamp, obs.duration_seconds
        ],
    )
    .map_err(|e| e.to_string())?;
    Ok(conn.last_insert_rowid())
}

pub fn record_captured_observation(
    app_name: Option<&str>,
    app_bundle_id: Option<&str>,
    window_title: Option<&str>,
    screenshot_path: &str,
    timestamp: &str,
    ocr_text: Option<&str>,
) -> Result<i64, String> {
    let conn = db().lock().unwrap_or_else(|e| e.into_inner());
    conn.execute(
        "INSERT INTO observations (app_bundle_id, app_name, window_title, ocr_text, screenshot_path, start_timestamp, duration_seconds)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, 0)",
        rusqlite::params![app_bundle_id, app_name, window_title, ocr_text, screenshot_path, timestamp],
    )
    .map_err(|e| e.to_string())?;
    Ok(conn.last_insert_rowid())
}

pub fn delete_expired_capture_observations(cutoff: chrono::NaiveDate) -> Result<(), String> {
    let mut conn = db().lock().unwrap_or_else(|e| e.into_inner());
    let transaction = conn.transaction().map_err(|error| error.to_string())?;
    transaction
        .execute(
            "DELETE FROM transcriptions
             WHERE observation_id IN (
                SELECT id FROM observations
                WHERE screenshot_path IS NOT NULL AND substr(start_timestamp, 1, 10) < ?1
             )",
            rusqlite::params![cutoff.to_string()],
        )
        .map_err(|error| error.to_string())?;
    transaction
        .execute(
            "DELETE FROM observations
             WHERE screenshot_path IS NOT NULL AND substr(start_timestamp, 1, 10) < ?1",
            rusqlite::params![cutoff.to_string()],
        )
        .map_err(|error| error.to_string())?;
    transaction.commit().map_err(|error| error.to_string())?;
    Ok(())
}

#[tauri::command]
pub fn get_timeline(
    limit: Option<i64>,
    offset: Option<i64>,
) -> Result<Vec<TimelineSegment>, String> {
    let conn = db().lock().unwrap_or_else(|e| e.into_inner());
    let limit = limit.unwrap_or(50);
    let offset = offset.unwrap_or(0);
    let mut stmt = conn
        .prepare(
            "SELECT id, app_name, COALESCE(ocr_text, window_title) as preview_text,
                    start_timestamp, end_timestamp, duration_seconds,
                    CASE WHEN ocr_text IS NOT NULL THEN 'ocr'
                         WHEN screenshot_path IS NOT NULL THEN 'screen'
                         WHEN EXISTS (SELECT 1 FROM transcriptions WHERE observation_id = observations.id) THEN 'audio'
                         WHEN audio_segment_id IS NOT NULL THEN 'audio'
                         ELSE 'app' END as segment_type,
                    screenshot_path IS NOT NULL AS has_frame
             FROM observations
             ORDER BY start_timestamp DESC
             LIMIT ?1 OFFSET ?2",
        )
        .map_err(|error| error.to_string())?;
    let rows = stmt
        .query_map(rusqlite::params![limit, offset], timeline_segment)
        .map_err(|error| error.to_string())?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub fn search_timeline(query: String) -> Result<Vec<TimelineSegment>, String> {
    let conn = db().lock().unwrap_or_else(|e| e.into_inner());
    let Some(fts_query) = timeline_fts_query(&query) else {
        return Ok(Vec::new());
    };
    let mut stmt = conn
        .prepare(
            "SELECT id, app_name, COALESCE(ocr_text, window_title) as preview_text,
                    start_timestamp, end_timestamp, duration_seconds,
                    CASE WHEN ocr_text IS NOT NULL THEN 'ocr'
                         WHEN screenshot_path IS NOT NULL THEN 'screen'
                         WHEN EXISTS (SELECT 1 FROM transcriptions WHERE observation_id = observations.id) THEN 'audio'
                         WHEN audio_segment_id IS NOT NULL THEN 'audio'
                         ELSE 'app' END as segment_type,
                    screenshot_path IS NOT NULL AS has_frame
             FROM observations
             WHERE id IN (SELECT rowid FROM observations_fts WHERE observations_fts MATCH ?1)
                   OR ocr_text LIKE ?2 ESCAPE '\\' OR window_title LIKE ?2 ESCAPE '\\' OR app_name LIKE ?2 ESCAPE '\\'
                   OR EXISTS (SELECT 1 FROM transcriptions WHERE observation_id = observations.id AND text LIKE ?2 ESCAPE '\\')
             ORDER BY CASE WHEN id IN (SELECT rowid FROM observations_fts WHERE observations_fts MATCH ?1) THEN 0 ELSE 1 END,
                      start_timestamp DESC
             LIMIT 100",
        )
        .map_err(|error| error.to_string())?;
    let rows = stmt
        .query_map(
            rusqlite::params![fts_query, timeline_search_pattern(&query)],
            timeline_segment,
        )
        .map_err(|error| error.to_string())?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|error| error.to_string())
}

// --- transcription CRUD ---

#[tauri::command]
pub fn save_transcription(entry: TranscriptionEntry) -> Result<i64, String> {
    let conn = db().lock().unwrap_or_else(|e| e.into_inner());
    conn.execute(
        "INSERT INTO transcriptions (observation_id, text, speaker_label, confidence, language)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        rusqlite::params![
            entry.observation_id,
            entry.text,
            entry.speaker_label,
            entry.confidence,
            entry.language
        ],
    )
    .map_err(|e| e.to_string())?;
    Ok(conn.last_insert_rowid())
}

pub fn start_transcription_observation(audio_path: Option<&str>) -> Result<i64, String> {
    let conn = db().lock().unwrap_or_else(|e| e.into_inner());
    conn.execute(
        "INSERT INTO observations (app_name, window_title, audio_path, start_timestamp, duration_seconds)
         VALUES ('Microphone', 'Chat transcription', ?1, datetime('now'), 0)",
        rusqlite::params![audio_path],
    )
    .map_err(|error| error.to_string())?;
    Ok(conn.last_insert_rowid())
}

pub fn start_meeting_observation(title: &str) -> Result<i64, String> {
    let conn = db().lock().unwrap_or_else(|e| e.into_inner());
    insert_meeting_observation(&conn, title).map_err(|error| error.to_string())
}

fn insert_meeting_observation(conn: &Connection, title: &str) -> rusqlite::Result<i64> {
    conn.execute(
        "INSERT INTO observations (app_name, window_title, start_timestamp, duration_seconds)
         VALUES ('Meeting', ?1, datetime('now'), 0)",
        rusqlite::params![title.trim()],
    )?;
    Ok(conn.last_insert_rowid())
}

pub fn attach_audio_to_observation(observation_id: i64, audio_path: &str) -> Result<(), String> {
    let conn = db().lock().unwrap_or_else(|e| e.into_inner());
    conn.execute(
        "UPDATE observations SET audio_path = ?1 WHERE id = ?2",
        rusqlite::params![audio_path, observation_id],
    )
    .map_err(|error| error.to_string())?;
    Ok(())
}

pub fn name_transcription_observation(observation_id: i64, title: &str) -> Result<(), String> {
    if title.trim().is_empty() {
        return Ok(());
    }
    let conn = db().lock().unwrap_or_else(|e| e.into_inner());
    conn.execute(
        "UPDATE observations SET app_name = 'Meeting', window_title = ?1 WHERE id = ?2",
        rusqlite::params![title.trim(), observation_id],
    )
    .map_err(|error| error.to_string())?;
    Ok(())
}

pub fn record_transcription_segment(observation_id: i64, text: &str) -> Result<(), String> {
    let conn = db().lock().unwrap_or_else(|e| e.into_inner());
    conn.execute(
        "INSERT INTO transcriptions (observation_id, text) VALUES (?1, ?2)",
        rusqlite::params![observation_id, text],
    )
    .map_err(|error| error.to_string())?;
    Ok(())
}

pub fn finish_transcription_observation(observation_id: i64) -> Result<(), String> {
    let conn = db().lock().unwrap_or_else(|e| e.into_inner());
    conn.execute(
        "UPDATE observations
         SET end_timestamp = datetime('now'),
             duration_seconds = MAX(0, (julianday('now') - julianday(start_timestamp)) * 86400)
         WHERE id = ?1",
        rusqlite::params![observation_id],
    )
    .map_err(|error| error.to_string())?;
    Ok(())
}

#[tauri::command]
pub fn get_transcriptions(observation_id: i64) -> Result<Vec<TranscriptionEntry>, String> {
    let conn = db().lock().unwrap_or_else(|e| e.into_inner());
    let mut stmt = conn
        .prepare("SELECT id, observation_id, text, speaker_label, confidence, language, created_at FROM transcriptions WHERE observation_id = ?1 ORDER BY id")
        .map_err(|error| error.to_string())?;
    let entries = stmt
        .query_map(rusqlite::params![observation_id], |row| {
            Ok(TranscriptionEntry {
                id: Some(row.get(0)?),
                observation_id: row.get(1)?,
                text: row.get(2)?,
                speaker_label: row.get(3)?,
                confidence: row.get(4)?,
                language: row.get(5)?,
                created_at: row.get(6)?,
            })
        })
        .map_err(|error| error.to_string())?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|error| error.to_string())?;
    Ok(entries)
}

#[tauri::command]
pub fn get_rewind_frame(observation_id: i64) -> Result<Option<String>, String> {
    let screenshot_path = {
        let conn = db().lock().unwrap_or_else(|e| e.into_inner());
        conn.query_row(
            "SELECT screenshot_path FROM observations WHERE id = ?1",
            rusqlite::params![observation_id],
            |row| row.get::<_, Option<String>>(0),
        )
        .optional()
        .map_err(|error| error.to_string())?
        .flatten()
    };
    let Some(screenshot_path) = screenshot_path else {
        return Ok(None);
    };
    let configured_root = frame_root();
    let configured_path = std::path::PathBuf::from(screenshot_path);
    if !is_valid_frame_path(&configured_root, &configured_path) {
        return Err("Invalid Rewind frame path".to_string());
    }
    let Some(root) = canonicalize_if_exists(&configured_root)? else {
        return Ok(None);
    };
    let Some(path) = canonicalize_if_exists(&configured_path)? else {
        return Ok(None);
    };
    if !is_valid_frame_path(&root, &path) {
        return Err("Invalid Rewind frame path".to_string());
    }
    let metadata = std::fs::metadata(&path).map_err(|error| error.to_string())?;
    if metadata.len() > MAX_FRAME_BYTES {
        return Err("Rewind frame exceeds the preview size limit".to_string());
    }
    use base64::Engine;
    let bytes = std::fs::read(&path).map_err(|error| error.to_string())?;
    Ok(Some(format!(
        "data:image/jpeg;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(bytes)
    )))
}

#[tauri::command]
pub fn get_rewind_audio(observation_id: i64) -> Result<Option<String>, String> {
    let audio_path = {
        let conn = db().lock().unwrap_or_else(|e| e.into_inner());
        conn.query_row(
            "SELECT audio_path FROM observations WHERE id = ?1",
            rusqlite::params![observation_id],
            |row| row.get::<_, Option<String>>(0),
        )
        .optional()
        .map_err(|error| error.to_string())?
        .flatten()
    };
    let Some(audio_path) = audio_path else {
        return Ok(None);
    };
    let root = audio_root()
        .canonicalize()
        .map_err(|error| error.to_string())?;
    let path = std::path::PathBuf::from(audio_path)
        .canonicalize()
        .map_err(|error| error.to_string())?;
    if !is_valid_audio_path(&root, &path) {
        return Err("Invalid Rewind audio path".to_string());
    }
    let metadata = std::fs::metadata(&path).map_err(|error| error.to_string())?;
    if metadata.len() > MAX_AUDIO_BYTES + 44 {
        return Err("Rewind audio exceeds the playback size limit".to_string());
    }
    use base64::Engine;
    let bytes = std::fs::read(&path).map_err(|error| error.to_string())?;
    Ok(Some(format!(
        "data:audio/wav;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(bytes)
    )))
}

// --- action items ---

#[tauri::command]
pub fn create_action_item(item: ActionItem) -> Result<i64, String> {
    let conn = db().lock().unwrap_or_else(|e| e.into_inner());
    conn.execute(
        "INSERT INTO action_items (observation_id, text, completed, priority, source)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        rusqlite::params![
            item.observation_id,
            item.text,
            item.completed as i32,
            item.priority,
            item.source
        ],
    )
    .map_err(|e| e.to_string())?;
    Ok(conn.last_insert_rowid())
}

#[tauri::command]
pub fn list_action_items(completed: Option<bool>) -> Result<Vec<ActionItem>, String> {
    let conn = db().lock().unwrap_or_else(|e| e.into_inner());
    let sql = match completed {
        Some(true) => "SELECT id, observation_id, text, completed, priority, source, created_at FROM action_items WHERE completed = 1 ORDER BY created_at DESC",
        Some(false) => "SELECT id, observation_id, text, completed, priority, source, created_at FROM action_items WHERE completed = 0 ORDER BY priority DESC, created_at DESC",
        None => "SELECT id, observation_id, text, completed, priority, source, created_at FROM action_items ORDER BY completed ASC, created_at DESC",
    };
    let mut stmt = conn.prepare(sql).map_err(|error| error.to_string())?;
    let items = stmt
        .query_map([], |row| {
            Ok(ActionItem {
                id: Some(row.get(0)?),
                observation_id: row.get(1)?,
                text: row.get(2)?,
                completed: row.get::<_, bool>(3)?,
                priority: row.get(4)?,
                source: row.get(5)?,
                created_at: row.get(6)?,
            })
        })
        .map_err(|error| error.to_string())?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|error| error.to_string())?;
    Ok(items)
}

#[tauri::command]
pub fn toggle_action_item(id: i64) -> Result<(), String> {
    let conn = db().lock().unwrap_or_else(|e| e.into_inner());
    conn.execute(
        "UPDATE action_items SET completed = CASE WHEN completed = 1 THEN 0 ELSE 1 END WHERE id = ?1",
        rusqlite::params![id],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

pub fn create_meeting_record(observation_id: i64, kind: &str, text: &str) -> Result<i64, String> {
    if text.trim().is_empty() {
        return Err("Meeting note cannot be empty".to_string());
    }
    if !matches!(kind, "note" | "decision") {
        return Err("Meeting record must be a note or decision".to_string());
    }
    let conn = db().lock().unwrap_or_else(|e| e.into_inner());
    conn.execute(
        "INSERT INTO meeting_records (observation_id, kind, text) VALUES (?1, ?2, ?3)",
        rusqlite::params![observation_id, kind, text.trim()],
    )
    .map_err(|error| error.to_string())?;
    Ok(conn.last_insert_rowid())
}

#[tauri::command]
pub fn list_meeting_records(observation_id: i64) -> Result<Vec<MeetingRecord>, String> {
    let conn = db().lock().unwrap_or_else(|e| e.into_inner());
    let mut statement = conn.prepare("SELECT id, observation_id, kind, text, created_at FROM meeting_records WHERE observation_id = ?1 ORDER BY id")
        .map_err(|error| error.to_string())?;
    let records = statement
        .query_map(rusqlite::params![observation_id], |row| {
            Ok(MeetingRecord {
                id: Some(row.get(0)?),
                observation_id: row.get(1)?,
                kind: row.get(2)?,
                text: row.get(3)?,
                created_at: row.get(4)?,
            })
        })
        .map_err(|error| error.to_string())?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|error| error.to_string())?;
    Ok(records)
}

// --- rewind goals ---

#[tauri::command]
pub fn create_rewind_goal(goal: GoalRecord) -> Result<i64, String> {
    let conn = db().lock().unwrap_or_else(|e| e.into_inner());
    conn.execute(
        "INSERT INTO goals (name, target, current, unit, deadline, completed)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        rusqlite::params![
            goal.name,
            goal.target,
            goal.current,
            goal.unit,
            goal.deadline,
            goal.completed as i32
        ],
    )
    .map_err(|e| e.to_string())?;
    Ok(conn.last_insert_rowid())
}

#[tauri::command]
pub fn list_rewind_goals() -> Result<Vec<GoalRecord>, String> {
    let conn = db().lock().unwrap_or_else(|e| e.into_inner());
    let mut stmt = conn
        .prepare("SELECT id, name, target, current, unit, deadline, completed, created_at FROM goals ORDER BY completed ASC, created_at DESC")
        .map_err(|error| error.to_string())?;
    let goals = stmt
        .query_map([], |row| {
            Ok(GoalRecord {
                id: Some(row.get(0)?),
                name: row.get(1)?,
                target: row.get(2)?,
                current: row.get(3)?,
                unit: row.get(4)?,
                deadline: row.get(5)?,
                completed: row.get::<_, bool>(6)?,
                created_at: row.get(7)?,
            })
        })
        .map_err(|error| error.to_string())?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|error| error.to_string())?;
    Ok(goals)
}

#[tauri::command]
pub fn update_rewind_goal_progress(
    id: i64,
    current: f64,
    completed: Option<bool>,
) -> Result<(), String> {
    let conn = db().lock().unwrap_or_else(|e| e.into_inner());
    let comp = completed.unwrap_or(false);
    conn.execute(
        "UPDATE goals SET current = ?1, completed = ?2 WHERE id = ?3",
        rusqlite::params![current, comp as i32, id],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub fn get_rewind_stats() -> serde_json::Value {
    let conn = db().lock().unwrap_or_else(|e| e.into_inner());
    let total_obs: i64 = conn
        .query_row("SELECT COUNT(*) FROM observations", [], |r| r.get(0))
        .unwrap_or(0);
    let total_actions: i64 = conn
        .query_row("SELECT COUNT(*) FROM action_items", [], |r| r.get(0))
        .unwrap_or(0);
    let done_actions: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM action_items WHERE completed = 1",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0);
    let total_goals: i64 = conn
        .query_row("SELECT COUNT(*) FROM goals", [], |r| r.get(0))
        .unwrap_or(0);
    let done_goals: i64 = conn
        .query_row("SELECT COUNT(*) FROM goals WHERE completed = 1", [], |r| {
            r.get(0)
        })
        .unwrap_or(0);
    let metadata_indexed_observations: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM observations WHERE screenshot_path IS NOT NULL",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0);
    let ocr_indexed_observations: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM observations WHERE ocr_text IS NOT NULL AND ocr_text != ''",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0);
    serde_json::json!({
        "total_observations": total_obs,
        "metadata_indexed_observations": metadata_indexed_observations,
        "ocr_indexed_observations": ocr_indexed_observations,
        "total_action_items": total_actions,
        "completed_action_items": done_actions,
        "total_goals": total_goals,
        "completed_goals": done_goals
    })
}

#[cfg(test)]
mod tests {
    use super::{
        canonicalize_if_exists, initialize_schema, insert_meeting_observation, is_valid_audio_path,
        is_valid_frame_path, timeline_fts_query, timeline_search_pattern, timeline_segment,
        wav_header,
    };
    use rusqlite::Connection;
    use std::path::Path;

    #[test]
    fn meeting_notes_and_actions_share_the_initial_observation() {
        let conn = Connection::open_in_memory().unwrap();
        initialize_schema(&conn).unwrap();
        let observation_id = insert_meeting_observation(&conn, "Weekly sync").unwrap();
        conn.execute("INSERT INTO meeting_records (observation_id, kind, text) VALUES (?1, 'decision', 'Ship it')", [observation_id]).unwrap();
        conn.execute("INSERT INTO action_items (observation_id, text, completed) VALUES (?1, 'Send recap', 0)", [observation_id]).unwrap();
        assert_eq!(
            conn.query_row(
                "SELECT text FROM meeting_records WHERE observation_id = ?1",
                [observation_id],
                |row| row.get::<_, String>(0)
            )
            .unwrap(),
            "Ship it"
        );
        assert_eq!(
            conn.query_row("SELECT observation_id FROM action_items", [], |row| row
                .get::<_, i64>(0))
                .unwrap(),
            observation_id
        );
    }

    #[test]
    fn accepts_only_jpegs_within_the_rewind_root() {
        let root = Path::new("/tmp/rewind/screenshots");
        assert!(is_valid_frame_path(
            root,
            Path::new("/tmp/rewind/screenshots/2026-07-10/frame.jpg")
        ));
        assert!(!is_valid_frame_path(
            root,
            Path::new("/tmp/rewind/other/frame.jpg")
        ));
        assert!(!is_valid_frame_path(
            root,
            Path::new("/tmp/rewind/screenshots/frame.png")
        ));
    }

    #[test]
    fn treats_pruned_frame_paths_as_absent() {
        let root = tempfile::tempdir().unwrap();
        let missing = root.path().join("pruned.jpg");
        assert_eq!(canonicalize_if_exists(&missing).unwrap(), None);
    }

    #[test]
    fn accepts_only_wav_within_the_rewind_audio_root() {
        let root = Path::new("/tmp/rewind/audio");
        assert!(is_valid_audio_path(
            root,
            Path::new("/tmp/rewind/audio/recording.wav")
        ));
        assert!(!is_valid_audio_path(
            root,
            Path::new("/tmp/rewind/other/recording.wav")
        ));
        assert!(!is_valid_audio_path(
            root,
            Path::new("/tmp/rewind/audio/recording.mp3")
        ));
    }

    #[test]
    fn writes_a_pcm_wav_header() {
        let header = wav_header(16_000, 320);
        assert_eq!(&header[0..4], b"RIFF");
        assert_eq!(u32::from_le_bytes(header[4..8].try_into().unwrap()), 356);
        assert_eq!(&header[8..12], b"WAVE");
        assert_eq!(
            u32::from_le_bytes(header[24..28].try_into().unwrap()),
            16_000
        );
        assert_eq!(u32::from_le_bytes(header[40..44].try_into().unwrap()), 320);
    }

    #[test]
    fn timeline_search_escapes_sql_like_wildcards() {
        assert_eq!(timeline_search_pattern(r"100%_\done"), r"%100\%\_\\done%");
    }

    #[test]
    fn timeline_fts_searches_existing_and_new_observations() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE observations (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                app_bundle_id TEXT,
                app_name TEXT,
                window_title TEXT,
                ocr_text TEXT,
                screenshot_path TEXT,
                audio_segment_id INTEGER,
                start_timestamp TEXT NOT NULL,
                end_timestamp TEXT,
                duration_seconds REAL NOT NULL DEFAULT 0
            );
            INSERT INTO observations(app_name, window_title, ocr_text, start_timestamp, duration_seconds)
            VALUES ('Safari', 'Launch notes', 'Ship the rewind index today', '2026-07-11T00:00:00Z', 0);",
        )
        .unwrap();
        initialize_schema(&conn).unwrap();
        conn.execute(
            "INSERT INTO observations(app_name, window_title, ocr_text, start_timestamp, duration_seconds)
             VALUES ('Mail', 'Roadmap', 'Review the parity plan', '2026-07-11T00:01:00Z', 0)",
            [],
        )
        .unwrap();
        let query = timeline_fts_query("rewind index").unwrap();
        let id: i64 = conn
            .query_row(
                "SELECT rowid FROM observations_fts WHERE observations_fts MATCH ?1",
                [query],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(id, 1);
        let query = timeline_fts_query("parity plan").unwrap();
        let id: i64 = conn
            .query_row(
                "SELECT rowid FROM observations_fts WHERE observations_fts MATCH ?1",
                [query],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(id, 2);
    }

    #[test]
    fn timeline_segment_marks_a_persisted_frame() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE observations (
                id INTEGER PRIMARY KEY,
                app_name TEXT,
                window_title TEXT,
                ocr_text TEXT,
                screenshot_path TEXT,
                start_timestamp TEXT,
                end_timestamp TEXT,
                duration_seconds REAL
            );
            INSERT INTO observations VALUES (1, 'Safari', 'Roadmap', 'Ship playback', '/tmp/frame.jpg', '2026-07-11T00:00:00Z', NULL, 0);",
        )
        .unwrap();
        let segment = conn
            .query_row(
                "SELECT id, app_name, COALESCE(ocr_text, window_title), start_timestamp, end_timestamp,
                        duration_seconds, 'screen', screenshot_path IS NOT NULL FROM observations",
                [],
                timeline_segment,
            )
            .unwrap();
        assert!(segment.has_frame);
    }
}
