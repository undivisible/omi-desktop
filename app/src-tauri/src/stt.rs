//! Live STT via Deepgram WebSocket API.
//! Captures audio from `capture.rs` buffer and streams to Deepgram.
//! Emits transcription events to Tauri frontend.

use tauri::Emitter;

use std::collections::VecDeque;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Mutex,
};

static AUDIO_BUF: Mutex<VecDeque<Vec<f32>>> = Mutex::new(VecDeque::new());
static FINAL_TRANSCRIPT: Mutex<String> = Mutex::new(String::new());
static INTERIM_TRANSCRIPT: Mutex<String> = Mutex::new(String::new());
static STREAMING: AtomicBool = AtomicBool::new(false);
static STOP_REQUESTED: AtomicBool = AtomicBool::new(false);
static ACTIVE_REWIND_OBSERVATION: Mutex<Option<i64>> = Mutex::new(None);
static VAD_GATE: AtomicBool = AtomicBool::new(true);
const MAX_AUDIO_SAMPLES_PER_CHUNK: usize = 16_384;

/// Push audio samples into the STT pipeline.
pub fn push_audio(samples: Vec<f32>) {
    if !should_buffer_audio(&samples, VAD_GATE.load(Ordering::Acquire)) {
        return;
    }
    if let Ok(mut buf) = AUDIO_BUF.lock() {
        buf.push_back(samples);
        if buf.len() > 100 {
            buf.pop_front();
        }
    }
}

pub fn push_mobile_audio(samples: Vec<f32>) -> Result<(), String> {
    if samples.len() > MAX_AUDIO_SAMPLES_PER_CHUNK {
        return Err("Audio chunk exceeds the capture limit".into());
    }
    if samples.iter().any(|sample| !sample.is_finite()) {
        return Err("Audio chunk contains an invalid sample".into());
    }
    push_audio(samples);
    Ok(())
}

pub fn set_vad_gate(enabled: bool) {
    VAD_GATE.store(enabled, Ordering::Release);
    crate::vad::set_enabled(enabled);
}

fn should_buffer_audio(samples: &[f32], vad_gate: bool) -> bool {
    !vad_gate || crate::vad::is_speech(samples)
}

/// Get current interim transcript.
pub fn current_transcript() -> String {
    let final_transcript = FINAL_TRANSCRIPT
        .lock()
        .map(|t| t.clone())
        .unwrap_or_default();
    let interim_transcript = INTERIM_TRANSCRIPT
        .lock()
        .map(|t| t.clone())
        .unwrap_or_default();
    compose_transcript(&final_transcript, &interim_transcript)
}

pub fn active_observation_id() -> Option<i64> {
    ACTIVE_REWIND_OBSERVATION
        .lock()
        .ok()
        .and_then(|observation| *observation)
}

pub fn set_active_observation_id(observation_id: i64) -> Result<(), String> {
    *ACTIVE_REWIND_OBSERVATION
        .lock()
        .map_err(|_| "Transcription storage is unavailable".to_string())? = Some(observation_id);
    Ok(())
}

fn compose_transcript(final_transcript: &str, interim_transcript: &str) -> String {
    [final_transcript.trim(), interim_transcript.trim()]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn should_start_persistence(stop_requested: bool) -> bool {
    !stop_requested
}

fn f32_samples_to_pcm_le_bytes(samples: &[f32]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(samples.len() * 2);
    for &sample in samples {
        let pcm = (sample.clamp(-1.0, 1.0) * i16::MAX as f32) as i16;
        bytes.extend_from_slice(&pcm.to_le_bytes());
    }
    bytes
}

fn record_transcript_chunk(transcript: &str, is_final: bool) -> Result<(), String> {
    if is_final {
        if let Ok(mut final_transcript) = FINAL_TRANSCRIPT.lock() {
            if !final_transcript.is_empty() {
                final_transcript.push(' ');
            }
            final_transcript.push_str(transcript);
        }
        if let Ok(mut interim_transcript) = INTERIM_TRANSCRIPT.lock() {
            interim_transcript.clear();
        }
        if let Ok(observation) = ACTIVE_REWIND_OBSERVATION.lock() {
            if let Some(observation_id) = *observation {
                crate::rewind_core::record_transcription_segment(observation_id, transcript)?;
            }
        }
    } else if let Ok(mut interim_transcript) = INTERIM_TRANSCRIPT.lock() {
        *interim_transcript = transcript.to_string();
    }
    Ok(())
}

pub fn stop_streaming() {
    STOP_REQUESTED.store(true, Ordering::Release);
}

/// Clear all buffered audio and transcript state without touching the stream
/// reservation. Used by emergency erase to wipe sensitive data instantly.
pub fn clear_transcript() {
    if let Ok(mut buffer) = AUDIO_BUF.lock() {
        buffer.clear();
    }
    if let Ok(mut transcript) = FINAL_TRANSCRIPT.lock() {
        transcript.clear();
    }
    if let Ok(mut transcript) = INTERIM_TRANSCRIPT.lock() {
        transcript.clear();
    }
}

pub fn reserve_stream() -> Result<(), String> {
    if STREAMING.swap(true, Ordering::AcqRel) {
        return Err(if STOP_REQUESTED.load(Ordering::Acquire) {
            "Transcription is finalizing".to_string()
        } else {
            "Transcription is already active".to_string()
        });
    }
    STOP_REQUESTED.store(false, Ordering::Release);
    crate::vad::reset();
    Ok(())
}

/// Start the Deepgram WebSocket streaming connection.
/// Spawns a background task that reads audio from the buffer and sends it.
pub async fn start_reserved_streaming(
    api_key: &str,
    app_handle: tauri::AppHandle,
) -> Result<(), String> {
    start_reserved_streaming_with_rate(api_key, app_handle, crate::capture::sample_rate()).await
}

/// Start the Deepgram WebSocket streaming connection with an explicit sample rate.
/// Spawns a background task that reads audio from the buffer and sends it.
pub async fn start_reserved_streaming_with_rate(
    api_key: &str,
    app_handle: tauri::AppHandle,
    sample_rate: u32,
) -> Result<(), String> {
    if api_key.trim().is_empty() {
        STREAMING.store(false, Ordering::Release);
        return Err("Deepgram API key is required".into());
    }
    if STOP_REQUESTED.swap(false, Ordering::AcqRel) {
        STREAMING.store(false, Ordering::Release);
        return Ok(());
    }
    if let Ok(mut buffer) = AUDIO_BUF.lock() {
        buffer.clear();
    }
    if let Ok(mut transcript) = FINAL_TRANSCRIPT.lock() {
        transcript.clear();
    }
    if let Ok(mut transcript) = INTERIM_TRANSCRIPT.lock() {
        transcript.clear();
    }
    struct StreamingGuard(tauri::AppHandle);
    impl Drop for StreamingGuard {
        fn drop(&mut self) {
            STREAMING.store(false, Ordering::Release);
            if let Ok(mut observation) = ACTIVE_REWIND_OBSERVATION.lock() {
                if let Some(observation_id) = observation.take() {
                    if let Err(error) =
                        crate::rewind_core::finish_transcription_observation(observation_id)
                    {
                        let _ = self.0.emit(
                            "stt-error",
                            format!("Transcript close was not saved locally: {error}"),
                        );
                    }
                }
            }
            if let Err(error) = crate::rewind_core::finish_audio_recording() {
                let _ = self.0.emit(
                    "stt-error",
                    format!("Audio recording was not saved locally: {error}"),
                );
            }
        }
    }
    let _streaming_guard = StreamingGuard(app_handle.clone());
    let uri = format!(
        "wss://api.deepgram.com/v1/listen?model=nova-3&encoding=linear16&sample_rate={sample_rate}&channels=1&interim_results=true"
    );

    use tokio_tungstenite::tungstenite::client::IntoClientRequest;
    let mut request = uri
        .into_client_request()
        .map_err(|error| error.to_string())?;
    let authorization = format!("Token {api_key}")
        .parse::<tokio_tungstenite::tungstenite::http::HeaderValue>()
        .map_err(|error| error.to_string())?;
    request.headers_mut().insert("Authorization", authorization);

    let (ws, _) = tokio_tungstenite::connect_async(request)
        .await
        .map_err(|e| format!("Deepgram WS connect: {e}"))?;
    if !should_start_persistence(STOP_REQUESTED.load(Ordering::Acquire)) {
        return Ok(());
    }
    let audio_path = crate::rewind_core::begin_audio_recording(sample_rate)?;
    let observation_id = match active_observation_id() {
        Some(observation_id) => {
            if let Err(error) =
                crate::rewind_core::attach_audio_to_observation(observation_id, &audio_path)
            {
                let _ = crate::rewind_core::finish_audio_recording();
                return Err(error);
            }
            observation_id
        }
        None => match crate::rewind_core::start_transcription_observation(Some(&audio_path)) {
            Ok(observation_id) => {
                set_active_observation_id(observation_id)?;
                observation_id
            }
            Err(error) => {
                let _ = crate::rewind_core::finish_audio_recording();
                return Err(error);
            }
        },
    };
    if crate::meeting::is_active() {
        let _ = crate::rewind_core::name_transcription_observation(
            observation_id,
            &crate::meeting::title(),
        );
    }

    use futures_util::{SinkExt, StreamExt};
    use tokio_tungstenite::tungstenite::Message;
    let (mut write, mut read) = ws.split();

    // Keepalive and audio streaming task
    let mut send_task = tokio::spawn(async move {
        while STREAMING.load(Ordering::Acquire) {
            if STOP_REQUESTED.load(Ordering::Acquire) {
                let _ = write
                    .send(Message::Text(r#"{"type":"CloseStream"}"#.into()))
                    .await;
                return true;
            }
            // Check for audio in buffer
            let chunk = {
                let mut buf = AUDIO_BUF.lock().unwrap_or_else(|e| e.into_inner());
                buf.pop_front()
            };
            if let Some(samples) = chunk {
                // Convert f32 samples to i16 PCM
                let bytes = f32_samples_to_pcm_le_bytes(&samples);
                if let Err(e) = write.send(Message::Binary(bytes)).await {
                    eprintln!("stt send error: {e}");
                    return false;
                }
            } else {
                tokio::time::sleep(std::time::Duration::from_millis(50)).await;
            }
        }
        false
    });

    // Receive transcription results
    let mut recv_task = tokio::spawn(async move {
        while STREAMING.load(Ordering::Acquire) {
            let Some(Ok(msg)) = read.next().await else {
                break;
            };
            match msg {
                Message::Text(text) => {
                    // Parse Deepgram JSON response
                    if let Ok(resp) = serde_json::from_str::<serde_json::Value>(&text) {
                        let is_final = resp["is_final"].as_bool().unwrap_or(false);
                        let channel = &resp["channel"]["alternatives"][0];
                        let transcript = channel["transcript"].as_str().unwrap_or("").to_string();
                        if !transcript.is_empty() {
                            if let Err(error) = record_transcript_chunk(&transcript, is_final) {
                                let _ = app_handle.emit(
                                    "stt-error",
                                    format!("Transcript was not saved locally: {error}"),
                                );
                            }
                            // Emit to Tauri frontend
                            let _ = app_handle.emit(
                                "stt-transcript",
                                serde_json::json!({
                                    "transcript": transcript,
                                    "is_final": is_final,
                                }),
                            );
                            if is_final && crate::meeting::is_active() {
                                let meeting_app_handle = app_handle.clone();
                                tokio::spawn(async move {
                                    if let Some(insight) =
                                        crate::meeting::next_insight_with_local_inference(
                                            &transcript,
                                        )
                                        .await
                                    {
                                        if crate::meeting::is_active() {
                                            let _ =
                                                meeting_app_handle.emit("meeting-insight", insight);
                                        }
                                    }
                                });
                            }
                        }
                    }
                }
                Message::Close(_) => break,
                _ => {}
            }
        }
    });

    // Wait for either task to finish
    let send_result = tokio::select! {
        result = &mut send_task => Some(result),
        _ = &mut recv_task => None,
    };
    match send_result {
        Some(Ok(true)) => {
            let _ = tokio::time::timeout(std::time::Duration::from_secs(3), &mut recv_task).await;
            recv_task.abort();
        }
        Some(_) => recv_task.abort(),
        None => send_task.abort(),
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{
        compose_transcript, f32_samples_to_pcm_le_bytes, push_mobile_audio,
        record_transcript_chunk, reserve_stream, set_active_observation_id, should_buffer_audio,
        should_start_persistence, stop_streaming, ACTIVE_REWIND_OBSERVATION, FINAL_TRANSCRIPT,
        INTERIM_TRANSCRIPT, STOP_REQUESTED, STREAMING,
    };
    use std::sync::atomic::Ordering;

    #[test]
    fn stop_requests_stream_finalization() {
        STREAMING.store(true, Ordering::Release);
        STOP_REQUESTED.store(false, Ordering::Release);
        stop_streaming();
        assert!(STREAMING.load(Ordering::Acquire));
        assert!(STOP_REQUESTED.load(Ordering::Acquire));
        STREAMING.store(false, Ordering::Release);
        STOP_REQUESTED.store(false, Ordering::Release);
    }

    #[test]
    fn reserve_rejects_a_finalizing_stream() {
        STREAMING.store(true, Ordering::Release);
        STOP_REQUESTED.store(true, Ordering::Release);
        assert_eq!(reserve_stream().unwrap_err(), "Transcription is finalizing");
        STREAMING.store(false, Ordering::Release);
        STOP_REQUESTED.store(false, Ordering::Release);
    }

    #[test]
    fn composes_final_and_interim_transcripts() {
        assert_eq!(
            compose_transcript("first phrase", "second phrase"),
            "first phrase second phrase"
        );
        assert_eq!(compose_transcript("first phrase", ""), "first phrase");
    }

    #[test]
    fn encodes_f32_samples_as_little_endian_pcm() {
        assert_eq!(
            f32_samples_to_pcm_le_bytes(&[-2.0, 0.0, 1.0]),
            vec![1, 128, 0, 0, 255, 127]
        );
    }

    #[test]
    fn final_chunks_survive_interim_replacements() {
        FINAL_TRANSCRIPT.lock().unwrap().clear();
        INTERIM_TRANSCRIPT.lock().unwrap().clear();
        record_transcript_chunk("first phrase", true).unwrap();
        record_transcript_chunk("second", false).unwrap();
        record_transcript_chunk("second phrase", false).unwrap();
        assert_eq!(super::current_transcript(), "first phrase second phrase");
        record_transcript_chunk("second phrase", true).unwrap();
        assert_eq!(super::current_transcript(), "first phrase second phrase");
    }

    #[test]
    fn skips_persistence_for_a_session_stopped_during_connect() {
        assert!(!should_start_persistence(true));
        assert!(should_start_persistence(false));
    }

    #[test]
    fn preserves_a_meeting_observation_before_transcription_starts() {
        set_active_observation_id(42).unwrap();
        assert_eq!(super::active_observation_id(), Some(42));
        *ACTIVE_REWIND_OBSERVATION.lock().unwrap() = None;
    }

    #[test]
    fn vad_gate_drops_silent_audio() {
        assert!(!should_buffer_audio(&[0.001, -0.001], true));
    }

    #[test]
    fn vad_gate_keeps_voice_and_can_be_disabled() {
        assert!(should_buffer_audio(&[0.01, -0.01], true));
        assert!(should_buffer_audio(&[0.0], false));
    }

    #[test]
    fn mobile_audio_rejects_invalid_samples() {
        assert_eq!(
            push_mobile_audio(vec![f32::NAN]).unwrap_err(),
            "Audio chunk contains an invalid sample"
        );
    }
}
