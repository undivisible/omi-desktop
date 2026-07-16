use crate::auth_session;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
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
pub enum WalStatus {
    Staged,
    Uploaded,
    Synced,
    Corrupted,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct WalEntry {
    pub id: String,
    pub file_name: String,
    pub conversation_id: Option<String>,
    pub status: WalStatus,
    pub job_id: Option<String>,
    pub uploaded_at: Option<i64>,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
struct WalManifest {
    version: u8,
    entries: Vec<WalEntry>,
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
    let base =
        std::env::var("OMI_PYTHON_API_URL").unwrap_or_else(|_| "https://api.omi.me/".to_string());
    if base.ends_with('/') {
        base
    } else {
        format!("{base}/")
    }
}

fn wal_directory() -> PathBuf {
    crate::tauri_data_dir().join("wal")
}

fn manifest_path(root: &Path) -> PathBuf {
    root.join("manifest.json")
}

fn files_directory(root: &Path) -> PathBuf {
    root.join("files")
}

fn load_manifest(root: &Path) -> Result<WalManifest, String> {
    let path = manifest_path(root);
    if !path.exists() {
        return Ok(WalManifest {
            version: 1,
            entries: Vec::new(),
        });
    }
    let data = fs::read(&path).map_err(|error| format!("read WAL manifest: {error}"))?;
    let manifest = serde_json::from_slice::<WalManifest>(&data)
        .map_err(|error| format!("decode WAL manifest: {error}"))?;
    if manifest.version != 1 {
        return Err("Unsupported WAL manifest version".into());
    }
    Ok(manifest)
}

fn save_manifest(root: &Path, manifest: &WalManifest) -> Result<(), String> {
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

fn stage_file(
    root: &Path,
    source: &Path,
    conversation_id: Option<String>,
) -> Result<WalEntry, String> {
    let source = source
        .canonicalize()
        .map_err(|error| format!("open local audio file: {error}"))?;
    let metadata =
        fs::metadata(&source).map_err(|error| format!("inspect local audio file: {error}"))?;
    if !metadata.is_file() || metadata.len() == 0 {
        return Err("A non-empty local audio file is required".into());
    }
    let bytes = fs::read(&source).map_err(|error| format!("read local audio file: {error}"))?;
    let digest = Sha256::digest(&bytes);
    let id = format!("{:x}-{}", digest, unique_suffix());
    let extension = source
        .extension()
        .and_then(|value| value.to_str())
        .filter(|value| !value.is_empty())
        .unwrap_or("bin");
    let file_name = format!("{id}.{extension}");
    let files = files_directory(root);
    fs::create_dir_all(&files).map_err(|error| format!("create WAL files directory: {error}"))?;
    fs::write(files.join(&file_name), bytes)
        .map_err(|error| format!("stage local audio file: {error}"))?;
    Ok(WalEntry {
        id,
        file_name,
        conversation_id: conversation_id.filter(|value| !value.trim().is_empty()),
        status: WalStatus::Staged,
        job_id: None,
        uploaded_at: None,
    })
}

pub fn stage_local_audio_file(
    file_path: String,
    conversation_id: Option<String>,
) -> Result<WalEntry, String> {
    let root = wal_directory();
    let mut manifest = load_manifest(&root)?;
    let entry = stage_file(&root, Path::new(&file_path), conversation_id)?;
    manifest.entries.push(entry.clone());
    save_manifest(&root, &manifest)?;
    Ok(entry)
}

pub fn list_wal_entries() -> Result<Vec<WalEntry>, String> {
    Ok(load_manifest(&wal_directory())?.entries)
}

fn entry_path(root: &Path, entry: &WalEntry) -> Option<PathBuf> {
    let name = Path::new(&entry.file_name);
    (name
        .file_name()
        .is_some_and(|value| value == entry.file_name.as_str())
        && !entry.file_name.starts_with('.'))
    .then(|| files_directory(root).join(&entry.file_name))
}

fn has_pending_entries(entries: &[WalEntry]) -> bool {
    entries
        .iter()
        .any(|entry| matches!(entry.status, WalStatus::Staged | WalStatus::Uploaded))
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

fn apply_upload(entry: &mut WalEntry, status: u16, job_id: Option<String>, now: i64) -> bool {
    match status {
        200 => {
            entry.status = WalStatus::Synced;
            entry.job_id = None;
            entry.uploaded_at = None;
            true
        }
        202 if job_id.as_deref().is_some_and(valid_job_id) => {
            entry.status = WalStatus::Uploaded;
            entry.job_id = job_id;
            entry.uploaded_at = Some(now);
            true
        }
        _ => false,
    }
}

fn apply_reconcile(entry: &mut WalEntry, fetch: &JobFetch, file_exists: bool) -> bool {
    let terminal_failure = matches!(fetch, JobFetch::NotFound | JobFetch::Forbidden)
        || matches!(fetch, JobFetch::Status(status) if status.status == "failed" || status.status == "partial_failure");
    if matches!(fetch, JobFetch::Status(status) if status.status == "completed") {
        entry.status = WalStatus::Synced;
        entry.job_id = None;
        entry.uploaded_at = None;
        return true;
    }
    if terminal_failure {
        entry.status = if file_exists {
            WalStatus::Staged
        } else {
            WalStatus::Corrupted
        };
        entry.job_id = None;
        entry.uploaded_at = None;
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

async fn upload_file(
    entry: &WalEntry,
    file: &Path,
    token: &str,
) -> Result<(u16, Option<String>), String> {
    let bytes = fs::read(file).map_err(|error| format!("read staged WAL audio: {error}"))?;
    let mut url = reqwest::Url::parse(&format!("{}v2/sync-local-files", base_url()))
        .map_err(|error| format!("build cloud sync URL: {error}"))?;
    if let Some(conversation_id) = entry.conversation_id.as_deref() {
        url.query_pairs_mut()
            .append_pair("conversation_id", conversation_id);
    }
    let part = reqwest::multipart::Part::bytes(bytes)
        .file_name(entry.file_name.clone())
        .mime_str("application/octet-stream")
        .map_err(|error| format!("prepare WAL upload: {error}"))?;
    let response = reqwest::Client::new()
        .post(url)
        .bearer_auth(token)
        .header("X-App-Platform", "macos")
        .header("X-App-Version", env!("CARGO_PKG_VERSION"))
        .multipart(reqwest::multipart::Form::new().part("files", part))
        .send()
        .await
        .map_err(|error| format!("WAL upload request failed: {error}"))?;
    let status = response.status().as_u16();
    let body = response
        .text()
        .await
        .map_err(|error| format!("WAL upload response failed: {error}"))?;
    match status {
        200 => {
            serde_json::from_str::<serde_json::Value>(&body)
                .map_err(|error| format!("WAL upload response invalid: {error}"))?;
            Ok((status, None))
        }
        202 => {
            let job_id = serde_json::from_str::<serde_json::Value>(&body)
                .ok()
                .and_then(|value| value.get("job_id")?.as_str().map(str::to_owned));
            if job_id.as_deref().is_none_or(|value| !valid_job_id(value)) {
                return Err("WAL upload accepted without a valid job id".into());
            }
            Ok((status, job_id))
        }
        401 => Err("Cloud sync session expired; sign in again".into()),
        403 => Err("Cloud sync is not available to this account".into()),
        429 => Err("Cloud sync is rate limited; WAL remains staged".into()),
        400 | 413 => Err("Staged audio could not be processed by the server".into()),
        status if status >= 500 => Err("Cloud sync server is temporarily unavailable".into()),
        status => Err(format!("Cloud sync upload failed with status {status}")),
    }
}

async fn fetch_job_status(job_id: &str, auth_token: &str) -> Result<JobFetch, String> {
    if !valid_job_id(job_id) {
        return Err("Invalid cloud sync job id".into());
    }
    let response = reqwest::Client::new()
        .get(format!("{}v2/sync-local-files/{job_id}", base_url()))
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

async fn sync_staged_wal_inner(app: AppHandle) -> Result<Vec<WalEntry>, String> {
    let root = wal_directory();
    let mut manifest = load_manifest(&root)?;
    if !manifest
        .entries
        .iter()
        .any(|entry| entry.status == WalStatus::Staged)
    {
        return Ok(manifest.entries);
    }
    let token = current_firebase_token(&app).await?;
    let now = now_secs();
    let mut changed = false;
    for entry in &mut manifest.entries {
        if entry.status != WalStatus::Staged {
            continue;
        }
        let Some(path) = entry_path(&root, entry) else {
            entry.status = WalStatus::Corrupted;
            changed = true;
            continue;
        };
        if !path.is_file() {
            entry.status = WalStatus::Corrupted;
            changed = true;
            continue;
        }
        if let Ok((status, job_id)) = upload_file(entry, &path, &token).await {
            changed |= apply_upload(entry, status, job_id, now);
        }
    }
    if changed {
        save_manifest(&root, &manifest)?;
    }
    Ok(manifest.entries)
}

async fn reconcile_staged_wal_inner(app: AppHandle) -> Result<Vec<WalEntry>, String> {
    let root = wal_directory();
    let mut manifest = load_manifest(&root)?;
    let jobs: HashSet<String> = manifest
        .entries
        .iter()
        .filter(|entry| entry.status == WalStatus::Uploaded)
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
            entry.status == WalStatus::Uploaded && entry.job_id.as_deref() == Some(&job_id)
        }) {
            let file_exists = entry_path(&root, entry).is_some_and(|path| path.is_file());
            changed |= apply_reconcile(entry, &fetch, file_exists);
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

pub async fn sync_staged_wal(app: AppHandle) -> Result<Vec<WalEntry>, String> {
    if !cloud_sync_enabled(&app) {
        return Ok(Vec::new());
    }
    let _lease = claim_wal_maintenance()?;
    sync_staged_wal_inner(app).await
}

pub async fn reconcile_staged_wal(app: AppHandle) -> Result<Vec<WalEntry>, String> {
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
        apply_reconcile, apply_upload, entry_path, has_pending_entries, stage_file, JobFetch,
        SyncJobStatus, WalStatus,
    };
    use tempfile::tempdir;

    fn entry() -> super::WalEntry {
        super::WalEntry {
            id: "entry".into(),
            file_name: "entry.bin".into(),
            conversation_id: None,
            status: WalStatus::Staged,
            job_id: None,
            uploaded_at: None,
        }
    }

    #[test]
    fn upload_acknowledgements_are_the_only_sync_transition() {
        let mut entry = entry();
        assert!(!apply_upload(&mut entry, 500, None, 1));
        assert_eq!(entry.status, WalStatus::Staged);
        assert!(apply_upload(&mut entry, 202, Some("job-1".into()), 2));
        assert_eq!(entry.status, WalStatus::Uploaded);
        assert_eq!(entry.job_id.as_deref(), Some("job-1"));
        assert!(apply_upload(&mut entry, 200, None, 3));
        assert_eq!(entry.status, WalStatus::Synced);
    }

    #[test]
    fn terminal_job_results_reconcile_to_sync_or_retry() {
        let mut entry = entry();
        entry.status = WalStatus::Uploaded;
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
        assert!(apply_reconcile(&mut entry, &completed, true));
        assert_eq!(entry.status, WalStatus::Synced);
        entry.status = WalStatus::Uploaded;
        entry.job_id = Some("job-1".into());
        assert!(apply_reconcile(&mut entry, &JobFetch::Forbidden, true));
        assert_eq!(entry.status, WalStatus::Staged);
    }

    #[test]
    fn staging_copies_local_audio_into_the_manifest_directory() {
        let source = tempdir().expect("source tempdir");
        let root = tempdir().expect("manifest tempdir");
        let audio = source.path().join("audio.bin");
        std::fs::write(&audio, [1, 2, 3]).expect("audio");
        let entry = stage_file(root.path(), &audio, None).expect("stage");
        assert!(root.path().join("files").join(entry.file_name).is_file());
    }

    #[test]
    fn rejects_manifest_file_paths_outside_the_wal_files_directory() {
        let root = tempdir().expect("manifest tempdir");
        let mut unsafe_entry = entry();
        unsafe_entry.file_name = "../audio.wav".into();
        assert!(entry_path(root.path(), &unsafe_entry).is_none());
    }

    #[test]
    fn maintenance_only_runs_for_staged_or_uploaded_entries() {
        let mut staged = entry();
        assert!(has_pending_entries(&[staged.clone()]));
        staged.status = WalStatus::Uploaded;
        assert!(has_pending_entries(&[staged.clone()]));
        staged.status = WalStatus::Synced;
        assert!(!has_pending_entries(&[staged]));
    }
}
