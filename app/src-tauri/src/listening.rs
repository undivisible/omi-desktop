use crate::capture;
use crate::capture_policy::{capture_plan, SystemAudioCaptureMode};
use crate::meeting_detector::{self, MeetingGate};
use crate::stt;
use std::sync::{
    atomic::{AtomicU64, Ordering},
    mpsc, LazyLock, Mutex,
};
use std::time::Duration;
use tauri::Emitter;

type ListeningControl = Option<(u64, mpsc::Sender<()>)>;

static CONTROL: LazyLock<Mutex<ListeningControl>> = LazyLock::new(|| Mutex::new(None));
static NEXT_ID: AtomicU64 = AtomicU64::new(1);

fn start_stream(
    api_key: &str,
    mode: SystemAudioCaptureMode,
    app: &tauri::AppHandle,
) -> Result<(), String> {
    capture::start_meeting_capture(mode)?;
    if let Err(error) = stt::reserve_stream() {
        capture::stop_capture();
        return Err(error);
    }
    let api_key = api_key.to_string();
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        if let Err(error) = stt::start_reserved_streaming(&api_key, app.clone()).await {
            capture::stop_capture();
            let _ = app.emit("stt-error", error);
        }
    });
    Ok(())
}

pub fn start(
    api_key: String,
    mode: SystemAudioCaptureMode,
    vad_gate: bool,
    app: tauri::AppHandle,
) -> Result<(), String> {
    if api_key.trim().is_empty() {
        return Err("Deepgram API key is required".into());
    }
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    let (tx, rx) = mpsc::channel();
    {
        let mut control = CONTROL
            .lock()
            .map_err(|_| "Listening control is unavailable".to_string())?;
        if control.is_some() {
            return Err("Listening is already active".into());
        }
        *control = Some((id, tx));
    }
    stt::set_vad_gate(vad_gate);
    std::thread::Builder::new()
        .name("omi-meeting-gate".into())
        .spawn(move || {
            let mut gate = MeetingGate::default();
            let mut elapsed = Duration::ZERO;
            loop {
                let meeting_active = if mode == SystemAudioCaptureMode::OnlyDuringMeetings {
                    gate.apply(meeting_detector::detect().is_some(), elapsed)
                } else {
                    true
                };
                let plan = capture_plan(
                    mode,
                    mode != SystemAudioCaptureMode::OnlyDuringMeetings || gate.has_observed_state(),
                    meeting_active,
                );
                if plan.microphone {
                    if !capture::is_recording() {
                        if let Err(error) = start_stream(&api_key, mode, &app) {
                            let _ = app.emit("stt-error", error);
                        }
                    }
                } else if capture::is_recording() {
                    capture::stop_capture();
                }
                match rx.recv_timeout(Duration::from_secs(4)) {
                    Ok(()) | Err(mpsc::RecvTimeoutError::Disconnected) => break,
                    Err(mpsc::RecvTimeoutError::Timeout) => elapsed = Duration::from_secs(4),
                }
            }
            capture::stop_capture();
            if let Ok(mut control) = CONTROL.lock() {
                if control
                    .as_ref()
                    .is_some_and(|(active_id, _)| *active_id == id)
                {
                    *control = None;
                }
            }
        })
        .map_err(|error| {
            if let Ok(mut control) = CONTROL.lock() {
                if control
                    .as_ref()
                    .is_some_and(|(active_id, _)| *active_id == id)
                {
                    *control = None;
                }
            }
            error.to_string()
        })?;
    Ok(())
}

pub fn stop() {
    if let Ok(mut control) = CONTROL.lock() {
        if let Some((_, sender)) = control.take() {
            let _ = sender.send(());
        }
    }
    capture::stop_capture();
}

pub fn is_active() -> bool {
    CONTROL
        .lock()
        .map(|control| control.is_some())
        .unwrap_or(false)
}
