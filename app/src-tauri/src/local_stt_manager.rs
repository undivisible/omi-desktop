use std::path::PathBuf;
use std::time::{Duration, Instant};

use futures_util::StreamExt;
use tauri::Emitter;

const HUGGINGFACE_BASE_URL: &str = "https://huggingface.co/ggerganov/whisper.cpp/resolve/main";
const TINYDIARIZE_BASE_URL: &str =
    "https://huggingface.co/akashmjn/tinydiarize-whisper.cpp/resolve/main";
const DOWNLOAD_PROGRESS_EMIT_INTERVAL: Duration = Duration::from_millis(100);
#[cfg(feature = "local-stt")]
const DEFAULT_MODEL: &str = "base.en";

pub fn model_cache_dir() -> PathBuf {
    let base = dirs::cache_dir().unwrap_or_else(|| PathBuf::from("."));
    base.join("omi").join("models").join("stt")
}

fn model_file_name(name: &str) -> String {
    format!("ggml-{name}.bin")
}

pub fn model_path(name: &str) -> PathBuf {
    model_cache_dir().join(model_file_name(name))
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct LocalSttModel {
    pub name: String,
    pub size: u64,
    pub downloaded: bool,
}

/// Known Whisper GGML checkpoints. Models ending in `-tdrz` are tinydiarize
/// variants and are fetched from the `akashmjn/tinydiarize-whisper.cpp` repo.
pub fn available_models() -> Vec<LocalSttModel> {
    let cache = model_cache_dir();
    let known = [
        ("tiny.en", 77_964_351_u64),
        ("tiny", 77_964_351_u64),
        ("base.en", 148_121_287_u64),
        ("base", 148_121_287_u64),
        ("small.en", 487_645_953_u64),
        ("small", 487_645_953_u64),
        ("small.en-tdrz", 487_645_953_u64),
        ("medium.en", 1_531_525_201_u64),
        ("medium", 1_531_525_201_u64),
        ("large-v3-turbo", 1_515_302_673_u64),
        ("large-v3", 3_090_157_281_u64),
    ];
    known
        .into_iter()
        .map(|(name, size)| {
            let downloaded = cache.join(model_file_name(name)).is_file();
            LocalSttModel {
                name: name.to_string(),
                size,
                downloaded,
            }
        })
        .collect()
}

fn model_download_url(name: &str) -> String {
    let file_name = model_file_name(name);
    if name.contains("tdrz") {
        format!("{TINYDIARIZE_BASE_URL}/{file_name}")
    } else {
        format!("{HUGGINGFACE_BASE_URL}/{file_name}")
    }
}

pub async fn download_model(name: &str, app: &tauri::AppHandle) -> Result<PathBuf, String> {
    if name.is_empty() {
        return Err("Model name is required".into());
    }
    let cache_dir = model_cache_dir();
    std::fs::create_dir_all(&cache_dir)
        .map_err(|error| format!("Failed to create model cache: {error}"))?;

    let file_name = model_file_name(name);
    let target_path = cache_dir.join(&file_name);
    if target_path.is_file() {
        return Ok(target_path);
    }

    let url = model_download_url(name);
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(600))
        .user_agent("omi-desktop/0.1.0")
        .build()
        .map_err(|error| format!("Failed to build HTTP client: {error}"))?;

    let response = client
        .get(&url)
        .send()
        .await
        .map_err(|error| format!("Failed to start model download: {error}"))?;
    let status = response.status();
    if !status.is_success() {
        let body = response.text().await.unwrap_or_default();
        return Err(format!("Model download failed ({status}): {body}"));
    }

    let total = response.content_length().unwrap_or(0);
    let mut stream = response.bytes_stream();
    let temp_path = cache_dir.join(format!(".{file_name}.tmp"));
    let mut file = tokio::fs::File::create(&temp_path)
        .await
        .map_err(|error| format!("Failed to create temporary model file: {error}"))?;

    let mut downloaded: u64 = 0;
    let mut last_progress_emit: Option<Instant> = None;
    let mut last_progress_percent: Option<u64> = None;
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|error| format!("Model download stream error: {error}"))?;
        tokio::io::AsyncWriteExt::write_all(&mut file, &chunk)
            .await
            .map_err(|error| format!("Failed to write model chunk: {error}"))?;
        downloaded += chunk.len() as u64;
        let now = Instant::now();
        let percent = (total > 0).then(|| downloaded.saturating_mul(100) / total);
        let percent_advanced = match (percent, last_progress_percent) {
            (Some(current), Some(last)) => current >= last.saturating_add(1),
            (Some(_), None) => true,
            _ => false,
        };
        let time_elapsed = match last_progress_emit {
            Some(last) => now.duration_since(last) >= DOWNLOAD_PROGRESS_EMIT_INTERVAL,
            None => true,
        };
        if time_elapsed || percent_advanced {
            let _ = app.emit(
                "local-stt-download-progress",
                serde_json::json!({
                    "name": name,
                    "downloaded": downloaded,
                    "total": total,
                }),
            );
            last_progress_emit = Some(now);
            last_progress_percent = percent;
        }
    }

    let _ = app.emit(
        "local-stt-download-progress",
        serde_json::json!({
            "name": name,
            "downloaded": downloaded,
            "total": total,
        }),
    );

    tokio::fs::rename(&temp_path, &target_path)
        .await
        .map_err(|error| format!("Failed to finalize model download: {error}"))?;

    Ok(target_path)
}

pub fn delete_model(name: &str) -> Result<(), String> {
    let path = model_path(name);
    if !path.is_file() {
        return Err(format!("Model {name} is not downloaded"));
    }
    std::fs::remove_file(&path).map_err(|error| format!("Failed to delete model: {error}"))
}

/// Resolve the effective local STT model path from settings.
/// If `localSttModelPath` is set and points to an existing file, it wins.
/// Otherwise the provided `preferred_name` is looked up in the cache.
#[cfg(feature = "local-stt")]
pub fn resolve_active_model_path(
    settings: &serde_json::Value,
    preferred_name: &str,
) -> Result<PathBuf, String> {
    if let Some(custom_path) = settings
        .pointer("/localSttModelPath")
        .and_then(|value| value.as_str())
        .filter(|value| !value.is_empty())
    {
        let path = PathBuf::from(custom_path);
        if path.is_file() {
            return Ok(path);
        }
    }

    let name = if preferred_name.is_empty() {
        DEFAULT_MODEL
    } else {
        preferred_name
    };

    let path = model_path(name);
    if path.is_file() {
        return Ok(path);
    }

    Err(format!(
        "Local STT model {name} is not downloaded. Download it in Settings → Transcription."
    ))
}

/// Download/prepare the tinydiarize-compatible Whisper model.
#[tauri::command]
pub async fn prepare_local_diarization(
    app: tauri::AppHandle,
    name: Option<String>,
) -> Result<String, String> {
    let name = name.unwrap_or_else(|| "small.en-tdrz".to_string());
    let path = download_model(&name, &app).await?;
    Ok(path.to_string_lossy().into_owned())
}

/// Remove the downloaded tinydiarize model.
#[tauri::command]
pub fn disable_local_diarization(name: Option<String>) -> Result<(), String> {
    let name = name.unwrap_or_else(|| "small.en-tdrz".to_string());
    delete_model(&name)
}

/// Check whether the tinydiarize model is ready to use.
#[tauri::command]
pub fn is_local_diarization_ready(name: Option<String>) -> bool {
    let name = name.unwrap_or_else(|| "small.en-tdrz".to_string());
    model_path(&name).is_file()
}
