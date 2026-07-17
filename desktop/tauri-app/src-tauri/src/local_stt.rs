//! Local speech-to-text using whisper.cpp via `whisper-rs`.
//!
//! The model is never downloaded automatically. The user must download a
//! compatible `.bin` / `.gguf` Whisper checkpoint in Settings → Transcription.
//!
//! Speaker diarization is opt-in and uses a tinydiarize-compatible model
//! (e.g. `small.en-tdrz`). When enabled, `FullParams::set_tdrz_enable` is used
//! and segments are grouped by `next_segment_speaker_turn()`.

#[cfg(feature = "local-stt")]
use std::path::Path;
#[cfg(feature = "local-stt")]
use std::sync::{Arc, Mutex};
#[cfg(feature = "local-stt")]
use std::time::{Duration, Instant};

#[cfg(feature = "local-stt")]
use whisper_rs::{
    FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters, WhisperState,
};

#[cfg(feature = "local-stt")]
const CONTEXT_IDLE_TIMEOUT: Duration = Duration::from_secs(300);

#[cfg(feature = "local-stt")]
#[derive(Debug, Clone)]
pub struct LocalSttConfig {
    pub model_path: String,
    pub language: String,
    pub use_gpu: bool,
    pub diarize: bool,
}

#[cfg(not(feature = "local-stt"))]
#[derive(Debug, Clone)]
pub struct LocalSttConfig;

#[cfg(feature = "local-stt")]
impl Default for LocalSttConfig {
    fn default() -> Self {
        Self {
            model_path: String::new(),
            language: "en".to_string(),
            use_gpu: true,
            diarize: false,
        }
    }
}

#[cfg(not(feature = "local-stt"))]
impl Default for LocalSttConfig {
    fn default() -> Self {
        Self
    }
}

#[cfg(feature = "local-stt")]
impl LocalSttConfig {
    pub fn from_settings(settings: &serde_json::Value) -> Self {
        let use_gpu = settings
            .pointer("/localSttUseGpu")
            .and_then(|v| v.as_bool())
            .unwrap_or(true);
        let diarize = settings
            .pointer("/localSttDiarize")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let diarize_model = settings
            .pointer("/localSttDiarizeModel")
            .and_then(|v| v.as_str())
            .filter(|v| !v.is_empty())
            .unwrap_or("small.en-tdrz")
            .to_string();
        let preferred_name = if diarize {
            &diarize_model
        } else {
            settings
                .pointer("/localSttModel")
                .and_then(|v| v.as_str())
                .filter(|v| !v.is_empty())
                .unwrap_or("base.en")
        };
        let model_path =
            crate::local_stt_manager::resolve_active_model_path(settings, preferred_name)
                .map(|path| path.to_string_lossy().to_string())
                .unwrap_or_default();
        let language = settings
            .pointer("/transcriptionLanguage")
            .and_then(|v| v.as_str())
            .unwrap_or("en")
            .to_string();

        Self {
            model_path,
            language,
            use_gpu,
            diarize,
        }
    }
}

#[cfg(not(feature = "local-stt"))]
impl LocalSttConfig {
    pub fn from_settings(_settings: &serde_json::Value) -> Self {
        Self
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TranscriptionProvider {
    Deepgram,
    Mimo,
    WhisperOpenAi,
    WhisperCoreML,
}

impl TranscriptionProvider {
    pub fn from_settings(settings: &serde_json::Value) -> Self {
        match settings
            .pointer("/transcriptionProvider")
            .and_then(|v| v.as_str())
            .unwrap_or("deepgram")
        {
            "mimo" => Self::Mimo,
            "whisper-openai" => Self::WhisperOpenAi,
            "whisper-coreml" => Self::WhisperCoreML,
            _ => Self::Deepgram,
        }
    }
}

/// Convert 16-bit mono PCM samples to 32-bit float for whisper.cpp.
pub fn pcm_i16_to_f32(samples: &[i16]) -> Vec<f32> {
    samples
        .iter()
        .map(|sample| *sample as f32 / i16::MAX as f32)
        .collect()
}

#[cfg(feature = "local-stt")]
struct WhisperCache {
    ctx: Arc<WhisperContext>,
    config: LocalSttConfig,
    last_used: Instant,
}

#[cfg(feature = "local-stt")]
static WHISPER_CACHE: std::sync::OnceLock<Mutex<Option<WhisperCache>>> = std::sync::OnceLock::new();

#[cfg(feature = "local-stt")]
fn get_or_load_context(config: &LocalSttConfig) -> Result<Arc<WhisperContext>, String> {
    let cache = WHISPER_CACHE.get_or_init(|| Mutex::new(None));
    let mut guard = cache.lock().map_err(|_| "Local STT cache is poisoned")?;

    let now = Instant::now();
    let should_evict = guard.as_ref().is_some_and(|entry| {
        entry.config.model_path != config.model_path
            || entry.config.use_gpu != config.use_gpu
            || entry.config.language != config.language
            || entry.config.diarize != config.diarize
            || now.duration_since(entry.last_used) > CONTEXT_IDLE_TIMEOUT
    });

    if should_evict {
        *guard = None;
    }

    if let Some(entry) = guard.as_mut() {
        entry.last_used = now;
        return Ok(entry.ctx.clone());
    }

    if config.model_path.is_empty() {
        return Err("Local STT model path is not configured".into());
    }
    if !Path::new(&config.model_path).is_file() {
        return Err(format!(
            "Local STT model not found at {}",
            config.model_path
        ));
    }

    let ctx_params = WhisperContextParameters {
        use_gpu: config.use_gpu,
        ..Default::default()
    };
    let ctx = Arc::new(
        WhisperContext::new_with_params(&config.model_path, ctx_params)
            .map_err(|error| format!("Failed to load local STT model: {error}"))?,
    );
    *guard = Some(WhisperCache {
        ctx: ctx.clone(),
        config: config.clone(),
        last_used: now,
    });
    Ok(ctx)
}

/// Transcribe 16 kHz mono f32 PCM using a local Whisper model.
#[cfg(feature = "local-stt")]
pub fn transcribe_samples(config: &LocalSttConfig, samples: &[f32]) -> Result<String, String> {
    let ctx = get_or_load_context(config)?;
    let mut state = ctx
        .create_state()
        .map_err(|error| format!("Failed to create STT state: {error}"))?;

    let mut params = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
    params.set_language(Some(&config.language));
    params.set_n_threads(1);
    params.set_print_special(false);
    params.set_print_progress(false);
    params.set_print_realtime(false);
    params.set_print_timestamps(false);
    params.set_token_timestamps(true);
    if config.diarize {
        params.set_tdrz_enable(true);
    }

    state
        .full(params, samples)
        .map_err(|error| format!("Local STT inference failed: {error}"))?;

    if config.diarize {
        format_diarized_transcript(&state)
    } else {
        format_plain_transcript(&state)
    }
}

#[cfg(feature = "local-stt")]
fn format_plain_transcript(state: &WhisperState) -> Result<String, String> {
    let mut text = String::new();
    for segment in state.as_iter() {
        let segment_text = segment
            .to_str_lossy()
            .map_err(|error| format!("Failed to read segment text: {error}"))?;
        let segment_text = segment_text.trim();
        if segment_text.is_empty() {
            continue;
        }
        if !text.is_empty() {
            text.push(' ');
        }
        text.push_str(segment_text);
    }
    Ok(text)
}

#[cfg(feature = "local-stt")]
fn format_diarized_transcript(state: &WhisperState) -> Result<String, String> {
    let mut lines = Vec::new();
    let mut speaker_index = 0usize;
    let mut current_words = Vec::new();

    for segment in state.as_iter() {
        let text = segment
            .to_str_lossy()
            .map_err(|error| format!("Failed to read segment text: {error}"))?;
        let text = text.trim();
        if text.is_empty() {
            continue;
        }

        if !current_words.is_empty() && segment.next_segment_speaker_turn() {
            lines.push(format!(
                "[Speaker {speaker_index}]: {}",
                current_words.join(" ")
            ));
            speaker_index += 1;
            current_words.clear();
        }
        current_words.push(text.to_string());
    }

    if !current_words.is_empty() {
        lines.push(format!(
            "[Speaker {speaker_index}]: {}",
            current_words.join(" ")
        ));
    }

    Ok(lines.join("\n"))
}

#[cfg(not(feature = "local-stt"))]
pub fn transcribe_samples(_config: &LocalSttConfig, _samples: &[f32]) -> Result<String, String> {
    Err("Local STT is not enabled in this build (enable the `local-stt` Cargo feature)".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pcm_i16_to_f32_scales_to_float_range() {
        let samples = vec![i16::MIN, 0, i16::MAX];
        let float = pcm_i16_to_f32(&samples);
        assert!((float[0] - -1.0).abs() < 0.01);
        assert_eq!(float[1], 0.0);
        assert!((float[2] - 1.0).abs() < 0.01);
    }

    #[test]
    fn provider_defaults_to_deepgram() {
        let settings = serde_json::json!({});
        assert_eq!(
            TranscriptionProvider::from_settings(&settings),
            TranscriptionProvider::Deepgram
        );
    }

    #[test]
    fn provider_parses_whisper_variants() {
        assert_eq!(
            TranscriptionProvider::from_settings(
                &serde_json::json!({"transcriptionProvider": "whisper-openai"})
            ),
            TranscriptionProvider::WhisperOpenAi
        );
        assert_eq!(
            TranscriptionProvider::from_settings(
                &serde_json::json!({"transcriptionProvider": "whisper-coreml"})
            ),
            TranscriptionProvider::WhisperCoreML
        );
    }
}
