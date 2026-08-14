//! Dedicated system-audio capture for meetings.
//!
//! Captures what is being said in a meeting (system output) via a CoreAudio
//! process tap, resamples to 16 kHz mono 16-bit PCM, and exposes the stream
//! through an [`AudioCapture`] struct plus a channel for live consumers.
//! Transcription is handled by [`transcribe_audio`], which sends WAV bytes to
//! the OpenAI Whisper API and returns the transcript text. The transcript is
//! fed into the existing [`crate::meeting`] insight pipeline so live insights
//! continue to fire during a meeting.
//!
//! On macOS the tap is created with `corti_coreaudio` (already a dependency and
//! proven by [`crate::capture`]); `coreaudio-rs` is intentionally not added to
//! avoid a redundant CoreAudio binding. Other platforms get a stub that reports
//! the feature as unsupported.

use base64::Engine;
use chrono::Utc;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    LazyLock, Mutex,
};
use std::time::Duration;

use tauri::{Emitter, Manager};

/// Target sample rate for the captured PCM (16 kHz mono 16-bit — the Whisper
/// contract).
pub const TARGET_SAMPLE_RATE: u32 = 16_000;

/// Fixed-capacity circular buffer for 16-bit PCM samples.
/// Overwrites old data once full so a forgotten session cannot grow without
/// limit (≈10 min at 16 kHz mono).
pub struct AudioRingBuffer {
    buf: Vec<i16>,
    write: usize,
    len: usize,
    capacity: usize,
}

impl AudioRingBuffer {
    pub fn new(capacity: usize) -> Self {
        Self {
            buf: vec![0; capacity],
            write: 0,
            len: 0,
            capacity,
        }
    }

    pub fn push_samples(&mut self, samples: &[i16]) {
        for &sample in samples {
            self.buf[self.write] = sample;
            self.write = (self.write + 1) % self.capacity;
            if self.len < self.capacity {
                self.len += 1;
            }
        }
    }

    pub fn drain(&mut self) -> Vec<i16> {
        let mut out = Vec::with_capacity(self.len);
        if self.len < self.capacity {
            out.extend_from_slice(&self.buf[..self.len]);
        } else {
            out.extend_from_slice(&self.buf[self.write..]);
            out.extend_from_slice(&self.buf[..self.write]);
        }
        self.write = 0;
        self.len = 0;
        out
    }
}

/// Accumulated transcript for the active meeting-audio session.
static TRANSCRIPT: LazyLock<Mutex<String>> = LazyLock::new(|| Mutex::new(String::new()));

/// Session start timestamp (RFC3339) for the active meeting-audio session.
static STARTED_AT: LazyLock<Mutex<Option<String>>> = LazyLock::new(|| Mutex::new(None));

/// Session stop timestamp (RFC3339) for the active meeting-audio session.
static STOPPED_AT: LazyLock<Mutex<Option<String>>> = LazyLock::new(|| Mutex::new(None));

/// Whether a meeting-audio session is active.
static ACTIVE: AtomicBool = AtomicBool::new(false);

/// The global capture handle. Held in a singleton so the Tauri commands can
/// reach it without threading state through `AppState`.
static CAPTURE: LazyLock<Mutex<Option<AudioCapture>>> = LazyLock::new(|| Mutex::new(None));

// ---------------------------------------------------------------------------
// Platform capture
// ---------------------------------------------------------------------------

#[cfg(target_os = "macos")]
mod platform {
    use super::{pcm_to_mono_i16, resample_to_target, AudioRingBuffer, TARGET_SAMPLE_RATE};
    use corti_coreaudio::{CaptureSession, OutputLayout, TapTarget};
    use std::fs::File;
    use std::io::{Read, Seek, SeekFrom};
    use std::path::PathBuf;
    use std::sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc,
    };
    use std::thread::JoinHandle;
    use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

    /// A running system-audio capture. Dropping it stops the tap.
    pub struct AudioCapture {
        thread: Option<JoinHandle<()>>,
        buffer: Arc<std::sync::Mutex<AudioRingBuffer>>,
        running: Arc<AtomicBool>,
    }

    impl AudioCapture {
        /// Begin capturing system audio. Returns once the tap has started and
        /// the reader thread is draining PCM into the buffer.
        pub fn start() -> Result<Self, String> {
            let path = capture_path();
            let (ready_tx, ready_rx) = mpsc::sync_channel(1);
            const MAX_SAMPLES: usize = 16_000 * 60 * 10;
            let buffer: Arc<std::sync::Mutex<AudioRingBuffer>> =
                Arc::new(std::sync::Mutex::new(AudioRingBuffer::new(MAX_SAMPLES)));
            let running = Arc::new(AtomicBool::new(true));

            let thread = std::thread::Builder::new()
                .name("omi-meeting-audio".into())
                .spawn({
                    let buffer = buffer.clone();
                    let running = running.clone();
                    let path = path.clone();
                    move || {
                        let session = match CaptureSession::start_tap_only_recording(
                            TapTarget::Global,
                            path.clone(),
                            OutputLayout::TapOnlyMono,
                        ) {
                            Ok(session) => session,
                            Err(error) => {
                                let _ = ready_tx.send(Err(format!(
                                    "Unable to start the system audio tap: {error}"
                                )));
                                return;
                            }
                        };
                        let sample_rate = match wait_for_wav_sample_rate(&path) {
                            Ok(rate) => rate,
                            Err(error) => {
                                let _ = session.stop();
                                let _ = std::fs::remove_file(&path);
                                let _ = ready_tx.send(Err(error));
                                return;
                            }
                        };
                        let _ = ready_tx.send(Ok(sample_rate));
                        stream_pcm(path.clone(), sample_rate, buffer, running);
                        let _ = session.stop();
                        let _ = std::fs::remove_file(&path);
                    }
                })
                .map_err(|error| error.to_string())?;

            let _ = ready_rx
                .recv()
                .map_err(|_| "System audio capture exited before it started".to_string())??;

            Ok(Self {
                thread: Some(thread),
                buffer,
                running,
            })
        }

        /// Stop capturing and join the reader thread.
        pub fn stop(&mut self) {
            self.running.store(false, Ordering::Release);
            if let Some(thread) = self.thread.take() {
                let _ = thread.join();
            }
        }

        /// Drain and return the accumulated 16 kHz mono 16-bit PCM samples.
        pub fn get_buffer(&self) -> Vec<i16> {
            self.buffer
                .lock()
                .map(|mut buffer| buffer.drain())
                .unwrap_or_default()
        }
    }

    impl Drop for AudioCapture {
        fn drop(&mut self) {
            self.stop();
        }
    }

    fn capture_path() -> PathBuf {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        std::env::temp_dir().join(format!(
            "omi-meeting-audio-{}-{stamp}.wav",
            std::process::id()
        ))
    }

    fn wav_sample_rate(path: &PathBuf) -> Result<u32, String> {
        let mut header = [0u8; 28];
        let mut file = File::open(path).map_err(|error| error.to_string())?;
        file.read_exact(&mut header)
            .map_err(|error| error.to_string())?;
        if &header[0..4] != b"RIFF" || &header[8..12] != b"WAVE" {
            return Err("System audio stream has an invalid WAV header".to_string());
        }
        Ok(u32::from_le_bytes(
            header[24..28].try_into().unwrap_or_default(),
        ))
    }

    fn wait_for_wav_sample_rate(path: &PathBuf) -> Result<u32, String> {
        let deadline = Instant::now() + Duration::from_secs(2);
        loop {
            if let Ok(sample_rate) = wav_sample_rate(path) {
                if sample_rate > 0 {
                    return Ok(sample_rate);
                }
            }
            if Instant::now() >= deadline {
                return Err(
                    "System audio permission was not granted or the audio tap did not start"
                        .to_string(),
                );
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// Read 16-bit PCM frames from the WAV (past the 44-byte header), resample
    /// to 16 kHz mono, and append to the shared ring buffer.
    fn stream_pcm(
        path: PathBuf,
        source_rate: u32,
        buffer: Arc<std::sync::Mutex<AudioRingBuffer>>,
        running: Arc<AtomicBool>,
    ) {
        let Ok(mut file) = File::open(path) else {
            return;
        };
        if file.seek(SeekFrom::Start(44)).is_err() {
            return;
        }
        let mut bytes = [0u8; 16_384];
        while running.load(Ordering::Acquire) {
            match file.read(&mut bytes) {
                Ok(0) => std::thread::sleep(Duration::from_millis(20)),
                Ok(read) => {
                    let mono = pcm_to_mono_i16(&bytes[..read]);
                    let resampled = resample_to_target(&mono, source_rate, TARGET_SAMPLE_RATE);
                    if let Ok(mut buf) = buffer.lock() {
                        buf.push_samples(&resampled);
                    }
                }
                Err(_) => break,
            }
        }
    }
}

#[cfg(not(target_os = "macos"))]
mod platform {
    use super::AudioRingBuffer;
    use std::sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    };

    pub struct AudioCapture {
        buffer: Arc<std::sync::Mutex<AudioRingBuffer>>,
        running: Arc<AtomicBool>,
    }

    impl AudioCapture {
        pub fn start() -> Result<Self, String> {
            Err("System audio capture is only supported on macOS".to_string())
        }

        pub fn stop(&mut self) {
            self.running.store(false, Ordering::Release);
        }

        pub fn get_buffer(&self) -> Vec<i16> {
            self.buffer
                .lock()
                .map(|mut buffer| buffer.drain())
                .unwrap_or_default()
        }
    }
}

pub use platform::AudioCapture;

// ---------------------------------------------------------------------------
// DSP helpers
// ---------------------------------------------------------------------------

/// Decode a run of little-endian 16-bit PCM bytes into mono `i16` samples.
fn pcm_to_mono_i16(bytes: &[u8]) -> Vec<i16> {
    bytes
        .chunks_exact(2)
        .map(|frame| i16::from_le_bytes([frame[0], frame[1]]))
        .collect()
}

fn pcm_i16_to_le_bytes(samples: &[i16]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(samples.len() * 2);
    for &sample in samples {
        bytes.extend_from_slice(&sample.to_le_bytes());
    }
    bytes
}

/// Linear-interpolate `source` (at `source_rate`) to `target_rate`. Mono.
fn resample_to_target(source: &[i16], source_rate: u32, target_rate: u32) -> Vec<i16> {
    if source.is_empty() || source_rate == 0 {
        return Vec::new();
    }
    if source_rate == target_rate {
        return source.to_vec();
    }
    let ratio = source_rate as f64 / target_rate as f64;
    let out_len = (source.len() as f64 / ratio).floor() as usize;
    let mut out = Vec::with_capacity(out_len);
    for index in 0..out_len {
        let position = index as f64 * ratio;
        let low = position.floor() as usize;
        let high = (low + 1).min(source.len() - 1);
        let fraction = position - low as f64;
        let sample = source[low] as f64 * (1.0 - fraction) + source[high] as f64 * fraction;
        out.push(sample.round().clamp(i16::MIN as f64, i16::MAX as f64) as i16);
    }
    out
}

/// Wrap raw 16-bit mono PCM bytes in a minimal WAV header at `sample_rate`.
fn wav_header(data_len: usize, sample_rate: u32, channels: u16, bit_depth: u16) -> Vec<u8> {
    let byte_rate = sample_rate * channels as u32 * (bit_depth / 8) as u32;
    let block_align = channels * (bit_depth / 8);
    let mut header = Vec::with_capacity(44);
    header.extend_from_slice(b"RIFF");
    header.extend_from_slice(&(36 + data_len as u32).to_le_bytes());
    header.extend_from_slice(b"WAVE");
    header.extend_from_slice(b"fmt ");
    header.extend_from_slice(&16u32.to_le_bytes());
    header.extend_from_slice(&1u16.to_le_bytes()); // PCM
    header.extend_from_slice(&channels.to_le_bytes());
    header.extend_from_slice(&sample_rate.to_le_bytes());
    header.extend_from_slice(&byte_rate.to_le_bytes());
    header.extend_from_slice(&block_align.to_le_bytes());
    header.extend_from_slice(&bit_depth.to_le_bytes());
    header.extend_from_slice(b"data");
    header.extend_from_slice(&(data_len as u32).to_le_bytes());
    header
}

/// Build a complete WAV (header + PCM) from raw little-endian 16-bit mono
/// samples at `sample_rate`.
pub fn wav_from_pcm(pcm_bytes: &[u8], sample_rate: u32) -> Vec<u8> {
    let mut wav = wav_header(pcm_bytes.len(), sample_rate, 1, 16);
    wav.extend_from_slice(pcm_bytes);
    wav
}

fn has_wav_header(bytes: &[u8]) -> bool {
    bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WAVE"
}

// ---------------------------------------------------------------------------
// Transcription
// ---------------------------------------------------------------------------

use crate::local_stt::{LocalSttConfig, TranscriptionProvider};

/// Provider-specific configuration for meeting-audio transcription.
pub struct TranscriptionConfig {
    pub provider: TranscriptionProvider,
    pub deepgram_api_key: String,
    pub auth_token: String,
    pub openai_api_key: String,
    pub local_stt_config: LocalSttConfig,
}

/// Convert 16-bit mono PCM samples to the f32 range Deepgram / whisper.cpp expect.
fn pcm_i16_to_f32(samples: &[i16]) -> Vec<f32> {
    samples
        .iter()
        .map(|sample| *sample as f32 / i16::MAX as f32)
        .collect()
}

/// Group Deepgram word-level results by speaker into `[Speaker N]: ...` lines.
fn diarized_transcript_from_words(words: &[serde_json::Value]) -> Option<String> {
    let mut groups: Vec<(usize, Vec<&str>)> = Vec::new();
    for word in words {
        let speaker = word["speaker"].as_i64()? as usize;
        let text = word["word"].as_str()?.trim();
        if text.is_empty() {
            continue;
        }
        if groups.last().is_some_and(|group| group.0 == speaker) {
            groups.last_mut().unwrap().1.push(text);
        } else {
            groups.push((speaker, vec![text]));
        }
    }
    if groups.is_empty() {
        return None;
    }
    Some(
        groups
            .into_iter()
            .map(|(speaker, words)| format!("[Speaker {speaker}]: {}", words.join(" ")))
            .collect::<Vec<_>>()
            .join("\n"),
    )
}

/// Parse a Deepgram streaming WebSocket response into `(transcript, is_final)`,
/// grouping words by speaker when Deepgram diarization is enabled.
fn parse_deepgram_stream_response(text: &str) -> Option<(String, bool)> {
    let resp: serde_json::Value = serde_json::from_str(text).ok()?;
    let is_final = resp["is_final"].as_bool().unwrap_or(false);
    let transcript = if let Some(words) = resp["channel"]["alternatives"][0]["words"].as_array() {
        diarized_transcript_from_words(words)?
    } else {
        resp["channel"]["alternatives"][0]["transcript"]
            .as_str()?
            .to_string()
    };
    if transcript.is_empty() {
        return None;
    }
    Some((transcript, is_final))
}

/// Decode base64 audio into 16 kHz mono 16-bit PCM samples.
/// Supports complete WAV files or raw little-endian PCM.
pub fn decode_base64_audio_to_i16(audio_base64: &str) -> Result<Vec<i16>, String> {
    let decoded = base64::engine::general_purpose::STANDARD
        .decode(audio_base64.trim().as_bytes())
        .map_err(|error| format!("Audio payload is not valid base64: {error}"))?;
    if has_wav_header(&decoded) {
        parse_wav_pcm(&decoded)
    } else {
        Ok(decoded
            .chunks_exact(2)
            .map(|chunk| i16::from_le_bytes([chunk[0], chunk[1]]))
            .collect())
    }
}

/// Extract 16-bit mono PCM samples from a WAV payload.
fn parse_wav_pcm(wav: &[u8]) -> Result<Vec<i16>, String> {
    if wav.len() < 44 {
        return Err("WAV file too short".into());
    }
    let channels = u16::from_le_bytes([wav[22], wav[23]]) as usize;
    let sample_rate = u32::from_le_bytes([wav[24], wav[25], wav[26], wav[27]]);
    let bits_per_sample = u16::from_le_bytes([wav[34], wav[35]]) as usize;
    if bits_per_sample != 16 {
        return Err(format!("Unsupported WAV bit depth: {bits_per_sample}"));
    }
    let data_offset = 44; // standard header size, no extra chunks
    let data_size = u32::from_le_bytes([wav[40], wav[41], wav[42], wav[43]]) as usize;
    let data_end = (data_offset + data_size).min(wav.len());
    let raw: Vec<i16> = wav[data_offset..data_end]
        .chunks_exact(2)
        .map(|chunk| i16::from_le_bytes([chunk[0], chunk[1]]))
        .collect();
    if channels == 1 && sample_rate == TARGET_SAMPLE_RATE {
        return Ok(raw);
    }
    let mono: Vec<i16> = if channels == 1 {
        raw
    } else {
        raw.chunks(channels)
            .map(|frame| {
                let sum: i32 = frame.iter().map(|&sample| sample as i32).sum();
                (sum / channels as i32) as i16
            })
            .collect()
    };
    if sample_rate == TARGET_SAMPLE_RATE {
        return Ok(mono);
    }
    Ok(resample_to_target(&mono, sample_rate, TARGET_SAMPLE_RATE))
}

/// Transcribe a chunk of 16 kHz mono 16-bit PCM with the configured provider.
async fn transcribe_pcm(config: &TranscriptionConfig, samples: &[i16]) -> Result<String, String> {
    match config.provider {
        TranscriptionProvider::Deepgram => {
            let bytes: Vec<u8> = samples
                .iter()
                .flat_map(|sample| sample.to_le_bytes())
                .collect();
            let wav = wav_from_pcm(&bytes, TARGET_SAMPLE_RATE);
            let encoded = base64::engine::general_purpose::STANDARD.encode(&wav);
            transcribe_audio_deepgram(&config.deepgram_api_key, &encoded).await
        }
        TranscriptionProvider::Mimo => {
            let bytes: Vec<u8> = samples
                .iter()
                .flat_map(|sample| sample.to_le_bytes())
                .collect();
            let wav = wav_from_pcm(&bytes, TARGET_SAMPLE_RATE);
            let encoded = base64::engine::general_purpose::STANDARD.encode(&wav);
            transcribe_audio_mimo(&config.auth_token, &encoded).await
        }
        TranscriptionProvider::WhisperOpenAi => {
            let bytes: Vec<u8> = samples
                .iter()
                .flat_map(|sample| sample.to_le_bytes())
                .collect();
            let wav = wav_from_pcm(&bytes, TARGET_SAMPLE_RATE);
            let encoded = base64::engine::general_purpose::STANDARD.encode(&wav);
            transcribe_audio_openai(&config.openai_api_key, &encoded).await
        }
        TranscriptionProvider::WhisperCoreML => {
            let f32_samples = pcm_i16_to_f32(samples);
            crate::local_stt::transcribe_samples(&config.local_stt_config, &f32_samples)
        }
    }
}

pub async fn transcribe_audio_mimo(auth_token: &str, audio_base64: &str) -> Result<String, String> {
    if auth_token.trim().is_empty() {
        return Err("Sign in with an active Pro plan to use MiMo transcription".into());
    }
    let base = std::env::var("OMI_DESKTOP_API_URL")
        .unwrap_or_else(|_| "https://desktop-api.omi.me".to_string());
    let response = reqwest::Client::new()
        .post(format!("{}/v1/mimo/transcribe", base.trim_end_matches('/')))
        .bearer_auth(auth_token)
        .json(&serde_json::json!({ "audio_base64": audio_base64, "mime_type": "audio/wav", "language": "auto" }))
        .timeout(Duration::from_secs(60))
        .send()
        .await
        .map_err(|error| format!("MiMo request failed: {error}"))?;
    let status = response.status();
    let body = response
        .text()
        .await
        .map_err(|error| format!("MiMo response was not readable: {error}"))?;
    if !status.is_success() {
        return Err(format!("MiMo transcription failed ({status}): {body}"));
    }
    serde_json::from_str::<serde_json::Value>(&body)
        .ok()
        .and_then(|value| {
            value
                .get("transcript")
                .and_then(|value| value.as_str())
                .map(str::to_string)
        })
        .filter(|transcript| !transcript.trim().is_empty())
        .ok_or_else(|| "MiMo response did not contain a transcript".into())
}

/// Transcribe base64-encoded audio via the Deepgram REST API.
pub async fn transcribe_audio_deepgram(
    api_key: &str,
    audio_base64: &str,
) -> Result<String, String> {
    if api_key.trim().is_empty() {
        return Err("Deepgram API key is required".into());
    }
    let decoded = base64::engine::general_purpose::STANDARD
        .decode(audio_base64.trim().as_bytes())
        .map_err(|error| format!("Audio payload is not valid base64: {error}"))?;
    let wav = if has_wav_header(&decoded) {
        decoded
    } else {
        wav_from_pcm(&decoded, TARGET_SAMPLE_RATE)
    };
    let response = reqwest::Client::new()
        .post("https://api.deepgram.com/v1/listen?model=nova-3&diarize=true&utterances=true")
        .header("Authorization", format!("Token {api_key}"))
        .header("Content-Type", "audio/wav")
        .body(wav)
        .timeout(Duration::from_secs(60))
        .send()
        .await
        .map_err(|error| format!("Deepgram request failed: {error}"))?;
    if !response.status().is_success() {
        let status = response.status();
        let body = response.text().await.unwrap_or_default();
        return Err(format!("Deepgram transcription failed ({status}): {body}"));
    }
    let body = response
        .json::<serde_json::Value>()
        .await
        .map_err(|error| format!("Deepgram response invalid: {error}"))?;
    if let Some(utterances) = body["results"]["utterances"].as_array() {
        let lines: Vec<String> = utterances
            .iter()
            .filter_map(|utterance| {
                let speaker = utterance["speaker"].as_i64()? as usize;
                let text = utterance["transcript"].as_str()?.trim();
                if text.is_empty() {
                    return None;
                }
                Some(format!("[Speaker {speaker}]: {text}"))
            })
            .collect();
        if !lines.is_empty() {
            return Ok(lines.join("\n"));
        }
    }
    if let Some(words) = body["results"]["channels"][0]["alternatives"][0]["words"].as_array() {
        if let Some(transcript) = diarized_transcript_from_words(words) {
            return Ok(transcript);
        }
    }
    body["results"]["channels"][0]["alternatives"][0]["transcript"]
        .as_str()
        .map(str::to_string)
        .ok_or_else(|| "Deepgram response did not contain a transcript".into())
}

/// Transcribe base64-encoded audio via the OpenAI Whisper API.
pub async fn transcribe_audio_openai(api_key: &str, audio_base64: &str) -> Result<String, String> {
    if api_key.trim().is_empty() {
        return Err("OpenAI API key is required".into());
    }
    let decoded = base64::engine::general_purpose::STANDARD
        .decode(audio_base64.trim().as_bytes())
        .map_err(|error| format!("Audio payload is not valid base64: {error}"))?;
    let wav = if has_wav_header(&decoded) {
        decoded
    } else {
        wav_from_pcm(&decoded, TARGET_SAMPLE_RATE)
    };
    let form = reqwest::multipart::Form::new()
        .text("model", "whisper-1")
        .text("response_format", "text")
        .part(
            "file",
            reqwest::multipart::Part::bytes(wav)
                .file_name("meeting.wav")
                .mime_str("audio/wav")
                .map_err(|error| error.to_string())?,
        );
    let response = reqwest::Client::new()
        .post("https://api.openai.com/v1/audio/transcriptions")
        .bearer_auth(api_key)
        .multipart(form)
        .timeout(Duration::from_secs(60))
        .send()
        .await
        .map_err(|error| format!("Whisper request failed: {error}"))?;
    if !response.status().is_success() {
        let status = response.status();
        let body = response.text().await.unwrap_or_default();
        return Err(format!("Whisper transcription failed ({status}): {body}"));
    }
    let text = response
        .text()
        .await
        .map_err(|error| format!("Whisper response was not readable: {error}"))?;
    Ok(text.trim().to_string())
}

// ---------------------------------------------------------------------------
// Session helpers (used by the Tauri commands in lib.rs)
// ---------------------------------------------------------------------------

/// Begin a meeting-audio capture session.
pub fn start_session() -> Result<(), String> {
    if ACTIVE.load(Ordering::Acquire) {
        return Err("Meeting audio capture is already active".into());
    }
    let capture = AudioCapture::start()?;
    if let Ok(mut slot) = CAPTURE.lock() {
        *slot = Some(capture);
    }
    ACTIVE.store(true, Ordering::Release);
    if let Ok(mut transcript) = TRANSCRIPT.lock() {
        transcript.clear();
    }
    if let Ok(mut started) = STARTED_AT.lock() {
        *started = Some(Utc::now().to_rfc3339());
    }
    if let Ok(mut stopped) = STOPPED_AT.lock() {
        *stopped = None;
    }
    Ok(())
}

/// Stop the active meeting-audio capture session.
pub fn stop_session() {
    ACTIVE.store(false, Ordering::Release);
    if let Ok(mut stopped) = STOPPED_AT.lock() {
        *stopped = Some(Utc::now().to_rfc3339());
    }
    if let Ok(mut slot) = CAPTURE.lock() {
        if let Some(mut capture) = slot.take() {
            capture.stop();
        }
    }
}

/// Drain and return the accumulated 16 kHz mono 16-bit PCM samples.
pub fn drain_buffer() -> Vec<i16> {
    CAPTURE
        .lock()
        .ok()
        .and_then(|slot| slot.as_ref().map(|capture| capture.get_buffer()))
        .unwrap_or_default()
}

/// Append a finalized transcript chunk to the session transcript.
pub fn append_transcript(chunk: &str) {
    if chunk.trim().is_empty() {
        return;
    }
    if let Ok(mut transcript) = TRANSCRIPT.lock() {
        if !transcript.is_empty() {
            transcript.push(' ');
        }
        transcript.push_str(chunk.trim());
    }
}

/// The full transcript for the active (or most recent) session.
pub fn current_transcript() -> String {
    TRANSCRIPT.lock().map(|t| t.clone()).unwrap_or_default()
}

/// Whether a meeting-audio session is active.
pub fn is_active() -> bool {
    ACTIVE.load(Ordering::Acquire)
}

/// Minimum PCM samples (≈30 s at 16 kHz) before a batch transcription is sent.
const TRANSCRIPTION_BATCH_SAMPLES: usize = 16_000 * 30;

/// Dispatch to the provider-specific transcription loop.
pub async fn run_transcription_loop(config: TranscriptionConfig, app: tauri::AppHandle) {
    match config.provider {
        TranscriptionProvider::Deepgram => {
            run_deepgram_transcription_loop(config, app.clone()).await
        }
        TranscriptionProvider::Mimo => run_batch_transcription_loop(config, app.clone()).await,
        TranscriptionProvider::WhisperOpenAi | TranscriptionProvider::WhisperCoreML => {
            run_batch_transcription_loop(config, app.clone()).await
        }
    }
    finish_meeting_session(app).await;
}

/// Persist the just-finished meeting-audio session as a Conversation, generate a
/// summary/action list, and emit `meeting-conversation-ready`.
async fn finish_meeting_session(app: tauri::AppHandle) {
    let (started_at, stopped_at) = {
        let started = STARTED_AT.lock().ok().and_then(|m| m.clone());
        let stopped = STOPPED_AT.lock().ok().and_then(|m| m.clone());
        (started, stopped)
    };
    let transcript = if let Ok(mut transcript) = TRANSCRIPT.lock() {
        std::mem::take(&mut *transcript)
    } else {
        String::new()
    };
    if let Ok(mut m) = STARTED_AT.lock() {
        *m = None;
    }
    if let Ok(mut m) = STOPPED_AT.lock() {
        *m = None;
    }

    let Some(started_at) = started_at else {
        return;
    };
    let ended_at = stopped_at.unwrap_or_else(|| Utc::now().to_rfc3339());
    if transcript.trim().is_empty() {
        return;
    }

    let title = crate::meeting::title().trim().to_string();
    let title = if title.is_empty() {
        "Meeting".to_string()
    } else {
        title
    };
    let id = format!(
        "conv-meeting-{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    );

    let memory = app.state::<crate::AppState>().memory.clone();
    let conversation_id = id.clone();
    let transcript_for_create = transcript.clone();
    let create_result = tauri::async_runtime::spawn_blocking(move || {
        memory.create_meeting_conversation(
            &conversation_id,
            &title,
            &started_at,
            &ended_at,
            &transcript_for_create,
        )
    })
    .await;

    let conversation = match create_result {
        Ok(Ok(conversation)) => conversation,
        Ok(Err(error)) => {
            let _ = app.emit("meeting-conversation-error", error);
            return;
        }
        Err(error) => {
            let _ = app.emit("meeting-conversation-error", error.to_string());
            return;
        }
    };
    let conversation_id = conversation.id;

    // Generate meeting summary/actions in the background, then mark finalized.
    let memory = app.state::<crate::AppState>().memory.clone();
    let app_for_summary = app.clone();
    let transcript_for_summary = transcript.clone();
    let (provider, api_key, endpoint, model) = crate::current_llm_config(&app, "memory");
    tauri::async_runtime::spawn(async move {
        if !provider.is_empty() && !api_key.is_empty() {
            let _ = tokio::time::timeout(
                std::time::Duration::from_secs(60),
                memory.generate_meeting_summary(
                    &conversation_id,
                    &transcript_for_summary,
                    &provider,
                    &api_key,
                    endpoint.as_deref(),
                    &model,
                ),
            )
            .await;
        }
        let finalize_memory = app_for_summary.state::<crate::AppState>().memory.clone();
        let finalize_id = conversation_id.clone();
        let _ = tauri::async_runtime::spawn_blocking(move || {
            finalize_memory.set_meeting_conversation_finalized(&finalize_id)
        })
        .await;
        let _ = app_for_summary.emit(
            "meeting-conversation-ready",
            serde_json::json!({ "conversationId": conversation_id }),
        );
    });
}

async fn emit_meeting_transcript(app: &tauri::AppHandle, transcript: &str, is_final: bool) {
    if is_final {
        append_transcript(transcript);
    }
    let _ = app.emit(
        "meeting-audio-transcript",
        serde_json::json!({ "transcript": transcript, "is_final": is_final }),
    );
    if is_final && crate::meeting::is_active() {
        let insight_app = app.clone();
        let transcript = transcript.to_string();
        tokio::spawn(async move {
            if let Some(insight) =
                crate::meeting::next_insight_with_local_inference(&transcript).await
            {
                if crate::meeting::is_active() {
                    let _ = insight_app.emit("meeting-insight", insight);
                }
            }
        });
    }
}

/// Batch loop: drain the capture buffer in chunks, transcribe each chunk,
/// and emit transcript / insight events.
async fn run_batch_transcription_loop(config: TranscriptionConfig, app: tauri::AppHandle) {
    while is_active() {
        tokio::time::sleep(Duration::from_secs(2)).await;
        let samples = drain_buffer();
        if samples.len() < TRANSCRIPTION_BATCH_SAMPLES {
            continue;
        }
        if !crate::vad::is_speech_i16(&samples, TARGET_SAMPLE_RATE) {
            continue;
        }
        match transcribe_pcm(&config, &samples).await {
            Ok(transcript) => {
                emit_meeting_transcript(&app, &transcript, true).await;
            }
            Err(error) => {
                let _ = app.emit("meeting-audio-error", error);
            }
        }
    }
    stop_session();
}

/// Real-time streaming loop for Deepgram.
async fn run_deepgram_transcription_loop(config: TranscriptionConfig, app: tauri::AppHandle) {
    let api_key = config.deepgram_api_key;
    if api_key.trim().is_empty() {
        let _ = app.emit("meeting-audio-error", "Deepgram API key is required");
        stop_session();
        return;
    }

    let uri = format!(
        "wss://api.deepgram.com/v1/listen?model=nova-3&encoding=linear16&sample_rate={}&channels=1&interim_results=true&diarize=true&utterances=true",
        TARGET_SAMPLE_RATE
    );

    use tokio_tungstenite::tungstenite::client::IntoClientRequest;
    let mut request = match uri.into_client_request() {
        Ok(request) => request,
        Err(error) => {
            let _ = app.emit("meeting-audio-error", format!("Deepgram request: {error}"));
            stop_session();
            return;
        }
    };
    let authorization = match format!("Token {api_key}")
        .parse::<tokio_tungstenite::tungstenite::http::HeaderValue>()
    {
        Ok(value) => value,
        Err(error) => {
            let _ = app.emit(
                "meeting-audio-error",
                format!("Deepgram auth header: {error}"),
            );
            stop_session();
            return;
        }
    };
    request.headers_mut().insert("Authorization", authorization);

    let (ws, _) = match tokio_tungstenite::connect_async(request).await {
        Ok(result) => result,
        Err(error) => {
            let _ = app.emit("meeting-audio-error", format!("Deepgram connect: {error}"));
            stop_session();
            return;
        }
    };

    use futures_util::{SinkExt, StreamExt};
    use tokio_tungstenite::tungstenite::Message;

    let (mut write, mut read) = ws.split();
    let send_app = app.clone();

    let send_task = tokio::spawn(async move {
        while is_active() {
            let samples = drain_buffer();
            if samples.is_empty() {
                tokio::time::sleep(Duration::from_millis(50)).await;
                continue;
            }
            let bytes = pcm_i16_to_le_bytes(&samples);
            if let Err(error) = write.send(Message::Binary(bytes)).await {
                let _ = send_app.emit("meeting-audio-error", format!("Deepgram send: {error}"));
                return false;
            }
        }
        let _ = write
            .send(Message::Text(r#"{"type":"CloseStream"}"#.into()))
            .await;
        true
    });

    while is_active() {
        match tokio::time::timeout(Duration::from_secs(1), read.next()).await {
            Ok(Some(Ok(Message::Text(text)))) => {
                if let Some((transcript, is_final)) = parse_deepgram_stream_response(&text) {
                    emit_meeting_transcript(&app, &transcript, is_final).await;
                }
            }
            Ok(Some(Ok(Message::Close(_)))) | Ok(None) => break,
            Ok(Some(Err(error))) => {
                let _ = app.emit("meeting-audio-error", format!("Deepgram stream: {error}"));
                break;
            }
            Ok(Some(Ok(_))) => {}
            Err(_) => {}
        }
    }

    send_task.abort();
    stop_session();
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::{
        append_transcript, current_transcript, has_wav_header, pcm_i16_to_le_bytes,
        pcm_to_mono_i16, resample_to_target, wav_from_pcm, wav_header, TARGET_SAMPLE_RATE,
    };

    #[test]
    fn decodes_little_endian_pcm_samples() {
        assert_eq!(pcm_to_mono_i16(&[0, 0, 1, 0, 0, 1]), vec![0, 1, 256]);
    }

    #[test]
    fn encodes_i16_samples_as_little_endian_pcm() {
        assert_eq!(
            pcm_i16_to_le_bytes(&[-32768, 0, 32767]),
            vec![0, 128, 0, 0, 255, 127]
        );
    }

    #[test]
    fn resample_is_identity_when_rates_match() {
        let samples = vec![100, -100, 50, -50];
        assert_eq!(
            resample_to_target(&samples, TARGET_SAMPLE_RATE, TARGET_SAMPLE_RATE),
            samples
        );
    }

    #[test]
    fn resample_halves_a_stream_at_half_the_target_rate() {
        // 8 kHz -> 16 kHz doubles the samples; verify length and endpoints.
        let source = vec![0, 100, 200];
        let out = resample_to_target(&source, 8_000, 16_000);
        assert!(out.len() >= source.len());
        assert_eq!(out.first(), Some(&0));
    }

    #[test]
    fn resample_downsamples_to_target_rate() {
        // 48 kHz -> 16 kHz keeps one third of the samples.
        let source: Vec<i16> = (0..48).map(|value| value as i16).collect();
        let out = resample_to_target(&source, 48_000, 16_000);
        assert_eq!(out.len(), 16);
    }

    #[test]
    fn wav_header_has_valid_riff_chunks() {
        let header = wav_header(100, 16_000, 1, 16);
        assert_eq!(&header[0..4], b"RIFF");
        assert_eq!(&header[8..12], b"WAVE");
        assert_eq!(&header[12..16], b"fmt ");
        assert_eq!(&header[36..40], b"data");
    }

    #[test]
    fn wav_from_pcm_wraps_raw_samples() {
        let pcm: Vec<u8> = vec![0x00, 0x01, 0x64, 0xFF];
        let wav = wav_from_pcm(&pcm, 16_000);
        assert!(has_wav_header(&wav));
        assert_eq!(wav.len(), 44 + pcm.len());
        assert_eq!(&wav[44..], &pcm[..]);
    }

    #[test]
    fn detects_wav_header_only_for_riff_wave() {
        assert!(has_wav_header(b"RIFF\x00\x00\x00\x00WAVEfmt "));
        assert!(!has_wav_header(b"NOTRIFF\x00\x00\x00\x00WAVE"));
        assert!(!has_wav_header(b"short"));
    }

    #[test]
    fn append_transcript_joins_chunks_with_spaces() {
        // Use a fresh transcript by clearing first.
        if let Ok(mut transcript) = super::TRANSCRIPT.lock() {
            transcript.clear();
        }
        append_transcript("hello");
        append_transcript("world");
        assert_eq!(current_transcript(), "hello world");
        append_transcript("");
        assert_eq!(current_transcript(), "hello world");
    }
}
