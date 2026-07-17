use crate::auth_session;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Manager};

static WAL_MAINTENANCE_RUNNING: AtomicBool = AtomicBool::new(false);
static WAL_MAINTENANCE_STARTED: AtomicBool = AtomicBool::new(false);
const WAL_RETRY_INTERVAL: Duration = Duration::from_secs(60);

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct SyncJobStatus {
    pub job_id: String,
    pub status: String,
    pub total_segments: u32,
    pub processed_segments: u32,
    pub successful_segments: u32,
    pub failed_segments: u32,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TranscriptWalStatus {
    Pending,
    Synced,
    Failed,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct TranscriptWalEntry {
    pub id: String,
    pub conversation_id: Option<String>,
    pub title: String,
    pub transcript: String,
    pub segments: String,
    pub segment_count: u32,
    pub source: String,
    pub status: TranscriptWalStatus,
    pub job_id: Option<String>,
    pub created_at: i64,
    pub synced_at: Option<i64>,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
struct TranscriptWalManifest {
    version: u8,
    entries: Vec<TranscriptWalEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum JobFetch {
    Status(SyncJobStatus),
    NotFound,
    Forbidden,
    Transient,
}

fn valid_job_id(job_id: &str) -> bool {
    !job_id.is_empty()
        && job_id.len() <= 128
        && job_id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
}

fn base_url() -> String {
    let base = std::env::var("OMI_DESKTOP_API_URL")
        .unwrap_or_else(|_| "https://desktop-api.omi.me".to_string());
    base.trim_end_matches('/').to_string()
}

fn wal_directory() -> PathBuf {
    crate::tauri_data_dir().join("wal")
}

fn manifest_path(root: &Path) -> PathBuf {
    root.join("transcript-manifest.json")
}

fn load_manifest(root: &Path) -> Result<TranscriptWalManifest, String> {
    let path = manifest_path(root);
    if !path.exists() {
        return Ok(TranscriptWalManifest {
            version: 1,
            entries: Vec::new(),
        });
    }
    let data = fs::read(&path).map_err(|error| format!("read WAL manifest: {error}"))?;
    let manifest = serde_json::from_slice::<TranscriptWalManifest>(&data)
        .map_err(|error| format!("decode WAL manifest: {error}"))?;
    if manifest.version != 1 {
        return Err("Unsupported WAL manifest version".into());
    }
    Ok(manifest)
}

fn save_manifest(root: &Path, manifest: &TranscriptWalManifest) -> Result<(), String> {
    fs::create_dir_all(root).map_err(|error| format!("create WAL directory: {error}"))?;
    let data =
        serde_json::to_vec(manifest).map_err(|error| format!("encode WAL manifest: {error}"))?;
    let path = manifest_path(root);
    let temporary = path.with_extension("json.tmp");
    fs::write(&temporary, data).map_err(|error| format!("write WAL manifest: {error}"))?;
    fs::rename(&temporary, &path).map_err(|error| format!("commit WAL manifest: {error}"))
}

fn now_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or_default()
}

fn unique_suffix() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or_default()
}

pub fn stage_transcript(
    conversation_id: Option<String>,
    title: &str,
    transcript: &str,
    segments: &str,
    segment_count: u32,
) -> Result<TranscriptWalEntry, String> {
    let root = wal_directory();
    let mut manifest = load_manifest(&root)?;
    let entry = TranscriptWalEntry {
        id: format!("{:x}", unique_suffix()),
        conversation_id: conversation_id.filter(|value| !value.trim().is_empty()),
        title: title.to_string(),
        transcript: transcript.to_string(),
        segments: segments.to_string(),
        segment_count,
        source: "local".to_string(),
        status: TranscriptWalStatus::Pending,
        job_id: None,
        created_at: now_secs(),
        synced_at: None,
    };
    manifest.entries.push(entry.clone());
    save_manifest(&root, &manifest)?;
    Ok(entry)
}

pub fn list_wal_entries() -> Result<Vec<TranscriptWalEntry>, String> {
    Ok(load_manifest(&wal_directory())?.entries)
}

fn has_pending_entries(entries: &[TranscriptWalEntry]) -> bool {
    entries
        .iter()
        .any(|entry| entry.status == TranscriptWalStatus::Pending)
}

struct WalMaintenanceLease;

impl Drop for WalMaintenanceLease {
    fn drop(&mut self) {
        WAL_MAINTENANCE_RUNNING.store(false, Ordering::Release);
    }
}

fn claim_wal_maintenance() -> Result<WalMaintenanceLease, String> {
    if WAL_MAINTENANCE_RUNNING.swap(true, Ordering::AcqRel) {
        return Err("Cloud sync is already running".into());
    }
    Ok(WalMaintenanceLease)
}

fn apply_upload(
    entry: &mut TranscriptWalEntry,
    status: u16,
    job_id: Option<String>,
    now: i64,
) -> bool {
    match status {
        200 => {
            entry.status = TranscriptWalStatus::Synced;
            entry.job_id = None;
            entry.synced_at = Some(now);
            true
        }
        201 if job_id.as_deref().is_some_and(valid_job_id) => {
            entry.status = TranscriptWalStatus::Synced;
            entry.job_id = job_id;
            entry.synced_at = Some(now);
            true
        }
        _ => false,
    }
}

fn apply_reconcile(entry: &mut TranscriptWalEntry, fetch: &JobFetch) -> bool {
    let terminal_failure = matches!(fetch, JobFetch::NotFound | JobFetch::Forbidden)
        || matches!(fetch, JobFetch::Status(status) if status.status == "failed" || status.status == "partial_failure");
    if matches!(fetch, JobFetch::Status(status) if status.status == "completed") {
        entry.status = TranscriptWalStatus::Synced;
        entry.job_id = None;
        return true;
    }
    if terminal_failure {
        entry.status = TranscriptWalStatus::Failed;
        entry.job_id = None;
        return true;
    }
    false
}

async fn current_firebase_token(app: &AppHandle) -> Result<String, String> {
    let session = auth_session::restore(app.clone()).await;
    if session.phase != auth_session::AuthSessionPhase::Authenticated {
        return Err("Cloud sync requires a current Firebase session".into());
    }
    auth_session::current_token().ok_or("Cloud sync requires a current Firebase session".into())
}

async fn upload_transcript(
    entry: &TranscriptWalEntry,
    token: &str,
) -> Result<(u16, Option<String>), String> {
    let url = format!("{}/v2/sync-local-files", base_url());
    let segments_value =
        serde_json::from_str::<serde_json::Value>(&entry.segments).unwrap_or_default();
    let body = serde_json::json!({
        "conversation_id": entry.conversation_id,
        "title": entry.title,
        "transcript": entry.transcript,
        "segments": segments_value,
        "source": entry.source,
    });
    let response = reqwest::Client::new()
        .post(&url)
        .bearer_auth(token)
        .header("Content-Type", "application/json")
        .header("X-App-Platform", "macos")
        .header("X-App-Version", env!("CARGO_PKG_VERSION"))
        .json(&body)
        .timeout(Duration::from_secs(30))
        .send()
        .await
        .map_err(|e| format!("Transcript sync request failed: {e}"))?;
    let status = response.status().as_u16();
    let body = response
        .text()
        .await
        .map_err(|error| format!("Transcript sync response failed: {error}"))?;
    match status {
        200 => {
            serde_json::from_str::<serde_json::Value>(&body)
                .map_err(|error| format!("Transcript sync response invalid: {error}"))?;
            Ok((status, None))
        }
        201 => {
            let job_id = serde_json::from_str::<serde_json::Value>(&body)
                .ok()
                .and_then(|value| value.get("job_id")?.as_str().map(str::to_owned));
            if job_id.as_deref().is_none_or(|value| !valid_job_id(value)) {
                return Err("Transcript sync accepted without a valid job id".into());
            }
            Ok((status, job_id))
        }
        401 => Err("Cloud sync session expired; sign in again".into()),
        403 => Err("Cloud sync is not available to this account".into()),
        429 => Err("Cloud sync is rate limited; transcript remains pending".into()),
        400 => Err("Transcript could not be processed by the server".into()),
        status if status >= 500 => Err("Cloud sync server is temporarily unavailable".into()),
        status => Err(format!("Cloud sync upload failed with status {status}")),
    }
}

async fn fetch_job_status(job_id: &str, auth_token: &str) -> Result<JobFetch, String> {
    if !valid_job_id(job_id) {
        return Err("Invalid cloud sync job id".into());
    }
    let response = reqwest::Client::new()
        .get(format!("{}/v2/sync-local-files/{job_id}", base_url()))
        .bearer_auth(auth_token)
        .header("X-App-Platform", "macos")
        .header("X-App-Version", env!("CARGO_PKG_VERSION"))
        .send()
        .await
        .map_err(|error| format!("Cloud sync request failed: {error}"))?;
    let status = response.status();
    let body = response
        .text()
        .await
        .map_err(|error| format!("Cloud sync response failed: {error}"))?;
    match status.as_u16() {
        200 => serde_json::from_str(&body)
            .map(JobFetch::Status)
            .map_err(|error| format!("Cloud sync response invalid: {error}")),
        403 => Ok(JobFetch::Forbidden),
        404 => Ok(JobFetch::NotFound),
        401 => Err("Cloud sync session expired; sign in again".into()),
        _ => Ok(JobFetch::Transient),
    }
}

pub async fn get_sync_job_status(job_id: &str, auth_token: &str) -> Result<SyncJobStatus, String> {
    if auth_session::validate_token(auth_token).phase
        != auth_session::AuthSessionPhase::Authenticated
    {
        return Err("Cloud sync requires a current Firebase session".into());
    }
    match fetch_job_status(job_id, auth_token).await? {
        JobFetch::Status(status) => Ok(status),
        JobFetch::Forbidden => Err("Cloud sync job is not available to this account".into()),
        JobFetch::NotFound => Err("Cloud sync job was not found or has expired".into()),
        JobFetch::Transient => Err("Cloud sync status is temporarily unavailable".into()),
    }
}

async fn sync_staged_wal_inner(app: AppHandle) -> Result<Vec<TranscriptWalEntry>, String> {
    let root = wal_directory();
    let mut manifest = load_manifest(&root)?;
    if !manifest
        .entries
        .iter()
        .any(|entry| entry.status == TranscriptWalStatus::Pending)
    {
        return Ok(manifest.entries);
    }
    let token = current_firebase_token(&app).await?;
    let now = now_secs();
    let mut changed = false;
    for entry in &mut manifest.entries {
        if entry.status != TranscriptWalStatus::Pending {
            continue;
        }
        if let Ok((status, job_id)) = upload_transcript(entry, &token).await {
            changed |= apply_upload(entry, status, job_id, now);
        }
    }
    if changed {
        save_manifest(&root, &manifest)?;
    }
    Ok(manifest.entries)
}

async fn reconcile_staged_wal_inner(app: AppHandle) -> Result<Vec<TranscriptWalEntry>, String> {
    let root = wal_directory();
    let mut manifest = load_manifest(&root)?;
    let jobs: HashSet<String> = manifest
        .entries
        .iter()
        .filter(|entry| entry.status == TranscriptWalStatus::Synced)
        .filter_map(|entry| entry.job_id.clone())
        .collect();
    if jobs.is_empty() {
        return Ok(manifest.entries);
    }
    let token = current_firebase_token(&app).await?;
    let mut changed = false;
    for job_id in jobs {
        let fetch = fetch_job_status(&job_id, &token).await?;
        for entry in manifest.entries.iter_mut().filter(|entry| {
            entry.status == TranscriptWalStatus::Synced && entry.job_id.as_deref() == Some(&job_id)
        }) {
            changed |= apply_reconcile(entry, &fetch);
        }
    }
    if changed {
        save_manifest(&root, &manifest)?;
    }
    Ok(manifest.entries)
}

fn cloud_sync_enabled(app: &AppHandle) -> bool {
    let settings_path = match app.path().app_config_dir() {
        Ok(dir) => dir.join("settings.json"),
        Err(_) => return true,
    };
    let raw = fs::read_to_string(settings_path).unwrap_or_default();
    let settings: serde_json::Value = serde_json::from_str(&raw).unwrap_or_default();
    settings
        .pointer("/cloudMemorySyncEnabled")
        .and_then(|value| value.as_bool())
        .unwrap_or(true)
}

pub async fn sync_staged_wal(app: AppHandle) -> Result<Vec<TranscriptWalEntry>, String> {
    if !cloud_sync_enabled(&app) {
        return Ok(Vec::new());
    }
    let _lease = claim_wal_maintenance()?;
    sync_staged_wal_inner(app).await
}

pub async fn reconcile_staged_wal(app: AppHandle) -> Result<Vec<TranscriptWalEntry>, String> {
    if !cloud_sync_enabled(&app) {
        return Ok(Vec::new());
    }
    let _lease = claim_wal_maintenance()?;
    reconcile_staged_wal_inner(app).await
}

async fn maintain_staged_wal(app: AppHandle) -> Result<(), String> {
    if !cloud_sync_enabled(&app) {
        return Ok(());
    }
    let _lease = claim_wal_maintenance()?;
    reconcile_staged_wal_inner(app.clone()).await?;
    sync_staged_wal_inner(app).await?;
    Ok(())
}

pub fn start_wal_maintenance(app: AppHandle) {
    if WAL_MAINTENANCE_STARTED.swap(true, Ordering::AcqRel) {
        return;
    }
    tauri::async_runtime::spawn(async move {
        loop {
            let pending = load_manifest(&wal_directory())
                .map(|manifest| has_pending_entries(&manifest.entries))
                .unwrap_or(false);
            if pending {
                let _ = maintain_staged_wal(app.clone()).await;
            }
            tokio::time::sleep(WAL_RETRY_INTERVAL).await;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::{
        apply_reconcile, apply_upload, has_pending_entries, JobFetch, SyncJobStatus,
        TranscriptWalStatus,
    };
    use tempfile::tempdir;

    fn entry() -> super::TranscriptWalEntry {
        super::TranscriptWalEntry {
            id: "entry".into(),
            conversation_id: None,
            title: "Test".into(),
            transcript: "Hello world".into(),
            segments: "[]".into(),
            segment_count: 0,
            source: "local".into(),
            status: TranscriptWalStatus::Pending,
            job_id: None,
            created_at: 0,
            synced_at: None,
        }
    }

    #[test]
    fn upload_acknowledgements_are_the_only_sync_transition() {
        let mut entry = entry();
        assert!(!apply_upload(&mut entry, 500, None, 1));
        assert_eq!(entry.status, TranscriptWalStatus::Pending);
        assert!(apply_upload(&mut entry, 201, Some("job-1".into()), 2));
        assert_eq!(entry.status, TranscriptWalStatus::Synced);
        assert_eq!(entry.job_id.as_deref(), Some("job-1"));
        assert!(apply_upload(&mut entry, 200, None, 3));
        assert_eq!(entry.status, TranscriptWalStatus::Synced);
        assert_eq!(entry.job_id, None);
    }

    #[test]
    fn terminal_job_results_reconcile_to_synced_or_failed() {
        let mut entry = entry();
        entry.status = TranscriptWalStatus::Synced;
        entry.job_id = Some("job-1".into());
        let completed = JobFetch::Status(SyncJobStatus {
            job_id: "job-1".into(),
            status: "completed".into(),
            total_segments: 1,
            processed_segments: 1,
            successful_segments: 1,
            failed_segments: 0,
            error: None,
        });
        assert!(apply_reconcile(&mut entry, &completed));
        assert_eq!(entry.status, TranscriptWalStatus::Synced);
        assert_eq!(entry.job_id, None);
        entry.status = TranscriptWalStatus::Synced;
        entry.job_id = Some("job-1".into());
        assert!(apply_reconcile(&mut entry, &JobFetch::Forbidden));
        assert_eq!(entry.status, TranscriptWalStatus::Failed);
    }

    #[test]
    fn staging_a_transcript_adds_it_to_the_manifest_without_files() {
        let dir = tempdir().expect("manifest tempdir");
        let root = dir.path();
        let manifest_path = super::manifest_path(root);
        assert!(!manifest_path.exists());
        let entry = stage_transcript_in_dir(root, None, "Title", "text", "[]", 0).expect("stage");
        assert!(manifest_path.is_file());
        assert_eq!(entry.status, TranscriptWalStatus::Pending);
        assert_eq!(entry.source, "local");
        assert_eq!(entry.title, "Title");
        assert_eq!(entry.transcript, "text");
        assert!(!root.join("files").exists());
        let manifest = super::load_manifest(root).expect("load");
        assert_eq!(manifest.entries.len(), 1);
        assert_eq!(manifest.entries[0].id, entry.id);
    }

    #[test]
    fn maintenance_only_runs_for_pending_entries() {
        let mut pending = entry();
        assert!(has_pending_entries(&[pending.clone()]));
        pending.status = TranscriptWalStatus::Synced;
        assert!(!has_pending_entries(&[pending.clone()]));
        pending.status = TranscriptWalStatus::Failed;
        assert!(!has_pending_entries(&[pending]));
    }

    /// Stage a transcript into a specific directory (test helper that mirrors
    /// the public `stage_transcript` but uses a caller-provided root).
    fn stage_transcript_in_dir(
        root: &std::path::Path,
        conversation_id: Option<String>,
        title: &str,
        transcript: &str,
        segments: &str,
        segment_count: u32,
    ) -> Result<super::TranscriptWalEntry, String> {
        let mut manifest = super::load_manifest(root)?;
        let entry = super::TranscriptWalEntry {
            id: format!("{:x}", super::unique_suffix()),
            conversation_id: conversation_id.filter(|value| !value.trim().is_empty()),
            title: title.to_string(),
            transcript: transcript.to_string(),
            segments: segments.to_string(),
            segment_count,
            source: "local".to_string(),
            status: TranscriptWalStatus::Pending,
            job_id: None,
            created_at: super::now_secs(),
            synced_at: None,
        };
        manifest.entries.push(entry.clone());
        super::save_manifest(root, &manifest)?;
        Ok(entry)
    }
}
