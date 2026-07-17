#![allow(dead_code)]

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use enigo::{Enigo, Mouse, Settings as EnigoSettings};
use tauri::{AppHandle, Emitter, Manager};

const WINDOW_MS: u64 = 300;
const SAMPLE_MS: u64 = 25;
const MIN_SAMPLES: usize = 6;
const JIGGLE_TOTAL_PX: f64 = 120.0;
const JIGGLE_NET_PX: f64 = 30.0;
const COOLDOWN_MS: u64 = 1200;

#[derive(Debug, Clone, Copy)]
struct Sample {
    t: Instant,
    x: i32,
    y: i32,
}

struct Detector {
    running: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
}

static DETECTOR: OnceLock<Mutex<Detector>> = OnceLock::new();

fn detector() -> &'static Mutex<Detector> {
    DETECTOR.get_or_init(|| {
        Mutex::new(Detector {
            running: Arc::new(AtomicBool::new(false)),
            handle: None,
        })
    })
}

fn cursor_jiggle_enabled(app: &AppHandle) -> bool {
    let Ok(config_dir) = app.path().app_config_dir() else {
        return false;
    };
    let raw = std::fs::read_to_string(config_dir.join("settings.json")).unwrap_or_default();
    let json: serde_json::Value =
        serde_json::from_str(&raw).unwrap_or(serde_json::Value::Object(Default::default()));
    json.get("cursorJiggleEnabled")
        .and_then(|v| v.as_bool())
        .unwrap_or(false)
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
fn cursor_position() -> Option<(i32, i32)> {
    let enigo = Enigo::new(&EnigoSettings::default()).ok()?;
    enigo.location().ok()
}

#[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
fn cursor_position() -> Option<(i32, i32)> {
    None
}

fn push_sample(samples: &mut VecDeque<Sample>, sample: Sample) {
    samples.push_back(sample);
    let cutoff = sample
        .t
        .checked_sub(Duration::from_millis(WINDOW_MS))
        .unwrap_or(sample.t);
    while samples.front().is_some_and(|s| s.t < cutoff) {
        samples.pop_front();
    }
}

fn detect_jiggle(samples: &VecDeque<Sample>) -> bool {
    if samples.len() < MIN_SAMPLES {
        return false;
    }
    let first = &samples[0];
    let last = &samples[samples.len() - 1];
    let dx = (last.x - first.x) as f64;
    let dy = (last.y - first.y) as f64;
    let net = (dx * dx + dy * dy).sqrt();
    if net >= JIGGLE_NET_PX {
        return false;
    }

    let mut total = 0.0;
    for i in 0..samples.len() - 1 {
        let a = &samples[i];
        let b = &samples[i + 1];
        let ddx = (b.x - a.x) as f64;
        let ddy = (b.y - a.y) as f64;
        total += (ddx * ddx + ddy * ddy).sqrt();
    }
    total >= JIGGLE_TOTAL_PX
}

#[tauri::command]
pub fn start_cursor_jiggle_detection(app: AppHandle) -> Result<(), String> {
    if !cursor_jiggle_enabled(&app) {
        return Ok(());
    }

    let mut detector = detector()
        .lock()
        .map_err(|_| "cursor jiggle detector lock poisoned".to_string())?;
    if detector.running.load(Ordering::SeqCst) {
        return Ok(());
    }

    let running = Arc::new(AtomicBool::new(true));
    detector.running = running.clone();

    let app_for_thread = app.clone();
    let samples = Arc::new(Mutex::new(VecDeque::<Sample>::new()));
    let samples_for_thread = samples.clone();

    let handle = thread::spawn(move || {
        let mut last_emit = Instant::now()
            .checked_sub(Duration::from_millis(COOLDOWN_MS))
            .unwrap_or_else(Instant::now);
        while running.load(Ordering::SeqCst) {
            thread::sleep(Duration::from_millis(SAMPLE_MS));
            let Some((x, y)) = cursor_position() else {
                continue;
            };
            let now = Instant::now();
            if let Ok(mut buf) = samples_for_thread.try_lock() {
                push_sample(&mut buf, Sample { t: now, x, y });
                if now.duration_since(last_emit).as_millis() as u64 >= COOLDOWN_MS
                    && detect_jiggle(&buf)
                {
                    let _ = app_for_thread.emit("show-floating-command-bar", ());
                    last_emit = now;
                }
            }
        }
    });

    detector.handle = Some(handle);
    Ok(())
}

#[tauri::command]
pub fn stop_cursor_jiggle_detection() -> Result<(), String> {
    let mut detector = detector()
        .lock()
        .map_err(|_| "cursor jiggle detector lock poisoned".to_string())?;
    detector.running.store(false, Ordering::SeqCst);
    detector.handle = None;
    Ok(())
}

#[tauri::command]
pub fn simulate_cursor_jiggle(app: AppHandle) -> Result<(), String> {
    let _ = app.emit("show-floating-command-bar", ());
    Ok(())
}
