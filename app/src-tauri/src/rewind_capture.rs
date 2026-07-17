use chrono::{DateTime, Local};
use image::{imageops::FilterType, ImageFormat};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, SystemTime};

const DEDUPE_ANCHOR: Duration = Duration::from_secs(30);
const DEDUPE_DISTANCE: u32 = 5;

#[derive(Clone, PartialEq, Eq)]
enum FrameFingerprint {
    Perceptual(u64),
    Exact(String),
}

struct CaptureState {
    last_fingerprint: Option<FrameFingerprint>,
    last_persisted_at: Option<SystemTime>,
}

static CAPTURE_STATE: LazyLock<Mutex<CaptureState>> = LazyLock::new(|| {
    Mutex::new(CaptureState {
        last_fingerprint: None,
        last_persisted_at: None,
    })
});

#[derive(Debug, Serialize)]
pub struct RewindCaptureResult {
    pub observation_id: Option<i64>,
    pub screenshot_path: Option<String>,
    pub captured_at: String,
    pub persisted: bool,
}

fn capture_root() -> Result<PathBuf, String> {
    let home = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .ok_or_else(|| "Unable to determine the local Rewind storage path".to_string())?;
    Ok(home.join(".omi-tauri").join("rewind").join("screenshots"))
}

fn frame_path(root: &Path, captured_at: DateTime<Local>) -> PathBuf {
    root.join(captured_at.format("%Y-%m-%d").to_string())
        .join(format!(
            "screenshot_{}.jpg",
            captured_at.format("%H%M%S_%3f")
        ))
}

fn perceptual_fingerprint(bytes: &[u8]) -> FrameFingerprint {
    let image = image::load_from_memory_with_format(bytes, ImageFormat::Jpeg);
    let Ok(image) = image else {
        return FrameFingerprint::Exact(format!("{:x}", Sha256::digest(bytes)));
    };
    let pixels = image
        .resize_exact(9, 8, FilterType::Nearest)
        .grayscale()
        .to_luma8();
    let mut fingerprint = 0_u64;
    for row in 0..8 {
        for column in 0..8 {
            let pixel = pixels.get_pixel(column, row)[0];
            let next = pixels.get_pixel(column + 1, row)[0];
            if pixel > next {
                fingerprint |= 1 << (row * 8 + column);
            }
        }
    }
    FrameFingerprint::Perceptual(fingerprint)
}

fn same_screen(previous: &FrameFingerprint, current: &FrameFingerprint) -> bool {
    match (previous, current) {
        (FrameFingerprint::Perceptual(previous), FrameFingerprint::Perceptual(current)) => {
            (previous ^ current).count_ones() <= DEDUPE_DISTANCE
        }
        (FrameFingerprint::Exact(previous), FrameFingerprint::Exact(current)) => {
            previous == current
        }
        _ => false,
    }
}

fn should_persist(
    last_fingerprint: Option<&FrameFingerprint>,
    last_persisted_at: Option<SystemTime>,
    fingerprint: &FrameFingerprint,
    now: SystemTime,
) -> bool {
    match (last_fingerprint, last_persisted_at) {
        (Some(last), Some(previous)) if same_screen(last, fingerprint) => now
            .duration_since(previous)
            .map(|elapsed| elapsed >= DEDUPE_ANCHOR)
            .unwrap_or(true),
        _ => true,
    }
}

fn prune_expired_days(
    root: &Path,
    retention_days: u32,
    now: DateTime<Local>,
) -> Result<chrono::NaiveDate, String> {
    let cutoff = now.date_naive() - chrono::Days::new(u64::from(retention_days));
    let entries = fs::read_dir(root).map_err(|error| error.to_string())?;
    for entry in entries {
        let entry = entry.map_err(|error| error.to_string())?;
        if !entry
            .file_type()
            .map_err(|error| error.to_string())?
            .is_dir()
        {
            continue;
        }
        let name = entry.file_name();
        let Ok(day) = chrono::NaiveDate::parse_from_str(&name.to_string_lossy(), "%Y-%m-%d") else {
            continue;
        };
        if day < cutoff {
            fs::remove_dir_all(entry.path()).map_err(|error| error.to_string())?;
        }
    }
    Ok(cutoff)
}

#[cfg(target_os = "macos")]
fn recognize_frame_text(path: &Path) -> Result<Option<String>, String> {
    crate::rewind_ocr::recognize_frame_text(path)
}

#[cfg(not(target_os = "macos"))]
fn recognize_frame_text(_: &Path) -> Result<Option<String>, String> {
    Ok(None)
}

fn ocr_text_or_none(result: Result<Option<String>, String>) -> Option<String> {
    result.ok().flatten()
}

#[tauri::command]
pub fn capture_rewind_frame(
    app_name: Option<String>,
    app_bundle_id: Option<String>,
    window_title: Option<String>,
    retention_days: Option<u32>,
) -> Result<RewindCaptureResult, String> {
    if !crate::capture::check_screen_permission() {
        return Err("Screen Recording permission is required to capture Rewind frames".to_string());
    }
    let mut state = CAPTURE_STATE
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    let captured_at = Local::now();
    let root = capture_root()?;
    let path = frame_path(&root, captured_at);
    let directory = path
        .parent()
        .ok_or_else(|| "Invalid Rewind capture path".to_string())?;
    fs::create_dir_all(directory).map_err(|error| error.to_string())?;
    let status = Command::new("/usr/sbin/screencapture")
        .args(["-x", "-t", "jpg"])
        .arg(&path)
        .status()
        .map_err(|error| error.to_string())?;
    if !status.success() {
        let _ = fs::remove_file(&path);
        return Err(format!("Screen capture failed with exit status {status}"));
    }
    let bytes = fs::read(&path).map_err(|error| error.to_string())?;
    let fingerprint = perceptual_fingerprint(&bytes);
    drop(bytes);
    let now = SystemTime::now();
    if !should_persist(
        state.last_fingerprint.as_ref(),
        state.last_persisted_at,
        &fingerprint,
        now,
    ) {
        fs::remove_file(&path).map_err(|error| error.to_string())?;
        return Ok(RewindCaptureResult {
            observation_id: None,
            screenshot_path: None,
            captured_at: captured_at.to_rfc3339(),
            persisted: false,
        });
    }
    let ocr_text = ocr_text_or_none(recognize_frame_text(&path));
    let screenshot_path = path.to_string_lossy().into_owned();
    let observation_id = match crate::rewind_core::record_captured_observation(
        app_name.as_deref(),
        app_bundle_id.as_deref(),
        window_title.as_deref(),
        &screenshot_path,
        &captured_at.to_rfc3339(),
        ocr_text.as_deref(),
    ) {
        Ok(observation_id) => observation_id,
        Err(error) => {
            let _ = fs::remove_file(&path);
            return Err(error);
        }
    };
    state.last_fingerprint = Some(fingerprint);
    state.last_persisted_at = Some(now);
    if let Some(retention_days) = retention_days.filter(|days| *days > 0) {
        let cutoff = prune_expired_days(&root, retention_days.clamp(1, 3650), captured_at)?;
        crate::rewind_core::delete_expired_capture_observations(cutoff)?;
    }
    Ok(RewindCaptureResult {
        observation_id: Some(observation_id),
        screenshot_path: Some(screenshot_path),
        captured_at: captured_at.to_rfc3339(),
        persisted: true,
    })
}

#[cfg(test)]
mod tests {
    use super::{
        frame_path, ocr_text_or_none, perceptual_fingerprint, prune_expired_days, same_screen,
        should_persist, FrameFingerprint, DEDUPE_ANCHOR,
    };
    use chrono::{Local, TimeZone};
    use std::path::Path;
    use std::time::{Duration, SystemTime};

    #[test]
    fn retains_identical_frame_after_anchor_interval() {
        let now = SystemTime::UNIX_EPOCH + DEDUPE_ANCHOR;
        assert!(should_persist(
            Some(&FrameFingerprint::Perceptual(0)),
            Some(SystemTime::UNIX_EPOCH),
            &FrameFingerprint::Perceptual(0),
            now
        ));
    }

    #[test]
    fn drops_identical_frame_before_anchor_interval() {
        let now = SystemTime::UNIX_EPOCH + Duration::from_secs(29);
        assert!(!should_persist(
            Some(&FrameFingerprint::Perceptual(0)),
            Some(SystemTime::UNIX_EPOCH),
            &FrameFingerprint::Perceptual(0),
            now
        ));
    }

    #[test]
    fn stores_frames_under_capture_day() {
        let captured_at = Local.with_ymd_and_hms(2026, 7, 10, 9, 8, 7).unwrap();
        assert_eq!(
            frame_path(Path::new("/tmp/rewind"), captured_at),
            Path::new("/tmp/rewind/2026-07-10/screenshot_090807_000.jpg")
        );
    }

    #[test]
    fn keeps_retention_disabled_for_never() {
        assert_eq!(Some(0).filter(|days| *days > 0), None);
    }

    #[test]
    fn retention_cutoff_uses_the_capture_day() {
        let root = tempfile::tempdir().unwrap();
        let captured_at = Local.with_ymd_and_hms(2026, 7, 10, 9, 8, 7).unwrap();
        assert_eq!(
            prune_expired_days(root.path(), 7, captured_at)
                .unwrap()
                .to_string(),
            "2026-07-03"
        );
    }

    #[test]
    fn preserves_frame_persistence_when_ocr_fails() {
        assert_eq!(
            ocr_text_or_none(Err("Vision unavailable".to_string())),
            None
        );
    }

    #[test]
    fn skips_small_perceptual_changes() {
        assert!(same_screen(
            &FrameFingerprint::Perceptual(0),
            &FrameFingerprint::Perceptual(0b1_1111),
        ));
    }

    #[test]
    fn persists_large_perceptual_changes() {
        assert!(!same_screen(
            &FrameFingerprint::Perceptual(0),
            &FrameFingerprint::Perceptual(0b11_1111),
        ));
    }

    #[test]
    fn falls_back_to_exact_hash_for_invalid_jpeg() {
        assert!(matches!(
            perceptual_fingerprint(b"not-a-jpeg"),
            FrameFingerprint::Exact(_)
        ));
    }
}
