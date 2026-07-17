//! Silero voice-activity detection for the dictation and local-STT pipelines.
//!
//! The module downloads and caches the Silero VAD ONNX model on first use and
//! processes incoming f32 audio in 16 kHz windows. If the model fails to load,
//! or if VAD is disabled, it falls back to a simple RMS energy gate so the
//! audio pipeline never stops because of a VAD failure.

use std::path::PathBuf;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    LazyLock, Mutex,
};
use std::time::Duration;

use ndarray::{s, Array1, Array2, ArrayD, IxDyn};
use ort::{ep::CPU, session::Session, value::Tensor};

const TARGET_SAMPLE_RATE: u32 = 16_000;
const VAD_WINDOW_SAMPLES: usize = 512;
const VAD_CONTEXT_SAMPLES: usize = 64;
const RMS_THRESHOLD: f32 = 0.008;
const MODEL_URL: &str =
    "https://github.com/snakers4/silero-vad/raw/master/src/silero_vad/data/silero_vad.onnx";

struct VadIterator {
    threshold: f32,
    neg_threshold: f32,
    min_silence_samples: f64,
    triggered: bool,
    temp_end: Option<usize>,
    current_sample: usize,
}

impl VadIterator {
    fn new(threshold: f32, min_silence_ms: u32) -> Self {
        Self {
            threshold,
            neg_threshold: (threshold - 0.15).max(0.0),
            min_silence_samples: TARGET_SAMPLE_RATE as f64 * min_silence_ms as f64 / 1000.0,
            triggered: false,
            temp_end: None,
            current_sample: 0,
        }
    }

    fn reset(&mut self) {
        self.triggered = false;
        self.temp_end = None;
        self.current_sample = 0;
    }

    /// Process one 16 kHz model window and return whether speech is now active.
    fn process_probability(&mut self, prob: f32, chunk_len: usize) -> bool {
        self.current_sample += chunk_len;

        if prob >= self.threshold {
            self.temp_end = None;
            if !self.triggered {
                self.triggered = true;
            }
        } else if prob < self.neg_threshold && self.triggered {
            if self.temp_end.is_none() {
                self.temp_end = Some(self.current_sample);
            }

            let temp_end = self.temp_end.unwrap();
            let silence_duration = self.current_sample - temp_end;
            if silence_duration as f64 >= self.min_silence_samples {
                self.temp_end = None;
                self.triggered = false;
            }
        }

        self.triggered
    }
}

struct VadState {
    session: Session,
    state: ArrayD<f32>,
    context: Option<Array2<f32>>,
    iterator: VadIterator,
    buffer: Vec<f32>,
}

static VAD_ENABLED: AtomicBool = AtomicBool::new(true);
static VAD: LazyLock<Mutex<Option<VadState>>> = LazyLock::new(|| Mutex::new(None));

pub fn set_enabled(enabled: bool) {
    VAD_ENABLED.store(enabled, Ordering::Release);
}

pub fn is_enabled() -> bool {
    VAD_ENABLED.load(Ordering::Acquire)
}

fn vad_cache_dir() -> PathBuf {
    let base = dirs::cache_dir().unwrap_or_else(|| PathBuf::from("."));
    base.join("omi").join("models").join("vad")
}

fn model_path() -> PathBuf {
    vad_cache_dir().join("silero_vad.onnx")
}

async fn download_model() -> Result<(), String> {
    let cache_dir = vad_cache_dir();
    std::fs::create_dir_all(&cache_dir)
        .map_err(|error| format!("Failed to create VAD cache: {error}"))?;
    let target_path = model_path();
    if target_path.is_file() {
        return Ok(());
    }

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(120))
        .user_agent("omi-desktop/0.1.0")
        .build()
        .map_err(|error| format!("Failed to build HTTP client: {error}"))?;

    let response = client
        .get(MODEL_URL)
        .send()
        .await
        .map_err(|error| format!("Failed to download Silero VAD model: {error}"))?;
    if !response.status().is_success() {
        let status = response.status();
        let body = response.text().await.unwrap_or_default();
        return Err(format!(
            "Silero VAD model download failed ({status}): {body}"
        ));
    }

    let temp_path = cache_dir.join(".silero_vad.onnx.tmp");
    let mut file = tokio::fs::File::create(&temp_path)
        .await
        .map_err(|error| format!("Failed to create temporary VAD model: {error}"))?;

    let mut stream = response.bytes_stream();
    use futures_util::StreamExt;
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|error| format!("VAD model download stream error: {error}"))?;
        tokio::io::AsyncWriteExt::write_all(&mut file, &chunk)
            .await
            .map_err(|error| format!("Failed to write VAD model chunk: {error}"))?;
    }

    tokio::fs::rename(&temp_path, &target_path)
        .await
        .map_err(|error| format!("Failed to finalize VAD model download: {error}"))?;
    Ok(())
}

fn load_model() -> Result<Session, String> {
    let path = model_path();
    if !path.is_file() {
        return Err("Silero VAD model is not cached".into());
    }

    let session = Session::builder()
        .map_err(|error| format!("Failed to create ONNX session builder: {error}"))?
        .with_execution_providers([CPU::default().build()])
        .map_err(|error| format!("Failed to configure CPU execution provider: {error}"))?
        .with_intra_threads(1)
        .map_err(|error| format!("Failed to set intra threads: {error}"))?
        .commit_from_file(&path)
        .map_err(|error| format!("Failed to load Silero VAD model: {error}"))?;

    Ok(session)
}

/// Download/load the Silero VAD model and keep it resident. Safe to call multiple times.
pub fn warm() {
    if let Ok(guard) = VAD.lock() {
        if guard.is_some() {
            return;
        }
    }

    let result = (|| {
        let rt = tokio::runtime::Handle::try_current()
            .map_err(|_| "No async runtime available".to_string())?;
        rt.block_on(download_model())?;
        let session = load_model()?;
        let state = ArrayD::<f32>::zeros(IxDyn(&[2, 1, 128]));
        let iterator = VadIterator::new(0.5, 100);
        let mut guard = VAD.lock().map_err(|_| "VAD lock poisoned".to_string())?;
        *guard = Some(VadState {
            session,
            state,
            context: None,
            iterator,
            buffer: Vec::with_capacity(VAD_WINDOW_SAMPLES * 2),
        });
        Ok::<(), String>(())
    })();

    if let Err(error) = result {
        eprintln!("Silero VAD warm failed: {error}");
    }
}

/// Reset the VAD state for a new dictation/listening/meeting session.
pub fn reset() {
    if let Ok(mut guard) = VAD.lock() {
        if let Some(state) = guard.as_mut() {
            state.state = ArrayD::<f32>::zeros(IxDyn(&[2, 1, 128]));
            state.context = None;
            state.iterator.reset();
            state.buffer.clear();
        }
    }
}

fn resample_to_16k(source: &[f32], source_rate: u32) -> Vec<f32> {
    if source_rate == 0 || source.is_empty() {
        return Vec::new();
    }
    if source_rate == TARGET_SAMPLE_RATE {
        return source.to_vec();
    }
    let ratio = source_rate as f64 / TARGET_SAMPLE_RATE as f64;
    let out_len = (source.len() as f64 / ratio).floor() as usize;
    let mut out = Vec::with_capacity(out_len);
    for index in 0..out_len {
        let position = index as f64 * ratio;
        let low = position.floor() as usize;
        let high = (low + 1).min(source.len() - 1);
        let fraction = position - low as f64;
        let sample = source[low] as f64 * (1.0 - fraction) + source[high] as f64 * fraction;
        out.push(sample as f32);
    }
    out
}

fn rms_is_speech(samples: &[f32]) -> bool {
    if samples.is_empty() {
        return false;
    }
    let mean_square =
        samples.iter().map(|sample| sample * sample).sum::<f32>() / samples.len() as f32;
    mean_square.sqrt() >= RMS_THRESHOLD
}

fn forward_chunk(state: &mut VadState, chunk: &[f32]) -> Result<f32, String> {
    let input_array = Array2::from_shape_vec((1, chunk.len()), chunk.to_vec())
        .map_err(|error| format!("VAD input shape error: {error}"))?;
    let context = state
        .context
        .get_or_insert_with(|| Array2::<f32>::zeros((1, VAD_CONTEXT_SAMPLES)));

    let mut concatenated = Array2::<f32>::zeros((1, VAD_CONTEXT_SAMPLES + VAD_WINDOW_SAMPLES));
    concatenated
        .slice_mut(s![.., 0..VAD_CONTEXT_SAMPLES])
        .assign(context);
    concatenated
        .slice_mut(s![.., VAD_CONTEXT_SAMPLES..])
        .assign(&input_array);

    let sr_array = Array1::<i64>::from_elem(1, TARGET_SAMPLE_RATE as i64);
    let input_tensor = Tensor::from_array(concatenated)
        .map_err(|error| format!("VAD input tensor error: {error}"))?;
    let state_tensor = Tensor::from_array(state.state.clone())
        .map_err(|error| format!("VAD state tensor error: {error}"))?;
    let sr_tensor =
        Tensor::from_array(sr_array).map_err(|error| format!("VAD sr tensor error: {error}"))?;

    let outputs = state
        .session
        .run(ort::inputs! {
            "input" => input_tensor,
            "state" => state_tensor,
            "sr" => sr_tensor
        })
        .map_err(|error| format!("VAD inference failed: {error}"))?;

    let output_key = if outputs.contains_key("output") {
        "output"
    } else {
        outputs
            .iter()
            .next()
            .map(|(name, _)| name)
            .unwrap_or("output")
    };
    let output_view = outputs[output_key]
        .try_extract_array::<f32>()
        .map_err(|error| format!("VAD output extraction failed: {error}"))?;
    let prob = output_view.iter().copied().next().unwrap_or(0.0);

    let state_key = if outputs.contains_key("stateN") {
        "stateN"
    } else if outputs.contains_key("state") {
        "state"
    } else {
        outputs
            .iter()
            .nth(1)
            .map(|(name, _)| name)
            .unwrap_or("state")
    };
    let (state_shape, state_data) = outputs[state_key]
        .try_extract_tensor::<f32>()
        .map_err(|error| format!("VAD state extraction failed: {error}"))?;
    state.state = ArrayD::from_shape_vec(state_shape.to_ixdyn(), state_data.to_vec())
        .map_err(|error| format!("VAD state shape error: {error}"))?;

    let new_context = input_array
        .slice(s![.., (VAD_WINDOW_SAMPLES - VAD_CONTEXT_SAMPLES)..])
        .to_owned();
    *context = new_context;

    Ok(prob)
}

fn process_samples(state: &mut VadState, samples: &[f32]) -> bool {
    state.buffer.extend_from_slice(samples);
    let mut any_speech = false;
    while state.buffer.len() >= VAD_WINDOW_SAMPLES {
        let chunk: Vec<f32> = state.buffer.drain(..VAD_WINDOW_SAMPLES).collect();
        match forward_chunk(state, &chunk) {
            Ok(prob) => {
                if state.iterator.process_probability(prob, VAD_WINDOW_SAMPLES) {
                    any_speech = true;
                }
            }
            Err(error) => {
                eprintln!("{error}");
                // Keep the audio when the model is uncertain rather than discarding it.
                any_speech = true;
            }
        }
    }
    state.iterator.triggered || any_speech
}

/// Return true if any speech is detected in `samples`. Falls back to an RMS
/// gate if the VAD model is unavailable.
pub fn is_speech_with_rate(samples: &[f32], source_rate: u32) -> bool {
    if !is_enabled() || samples.is_empty() {
        return !samples.is_empty();
    }

    let resampled = resample_to_16k(samples, source_rate);
    if resampled.is_empty() {
        return rms_is_speech(samples);
    }

    let mut guard = match VAD.lock() {
        Ok(guard) => guard,
        Err(_) => return rms_is_speech(samples),
    };

    match guard.as_mut() {
        Some(state) => process_samples(state, &resampled),
        None => rms_is_speech(samples),
    }
}

/// Convenience wrapper that uses the current capture sample rate.
pub fn is_speech(samples: &[f32]) -> bool {
    is_speech_with_rate(samples, crate::capture::sample_rate())
}

/// Convenience wrapper for 16 kHz mono i16 samples (used by meeting audio).
pub fn is_speech_i16(samples: &[i16], source_rate: u32) -> bool {
    let float_samples: Vec<f32> = samples
        .iter()
        .map(|sample| *sample as f32 / i16::MAX as f32)
        .collect();
    is_speech_with_rate(&float_samples, source_rate)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resample_identity_for_16k() {
        let samples = vec![0.0_f32, 0.5, -0.5, 0.0];
        assert_eq!(resample_to_16k(&samples, 16_000), samples);
    }

    #[test]
    fn rms_gate_matches_stt_threshold() {
        assert!(!rms_is_speech(&[0.001, -0.001]));
        assert!(rms_is_speech(&[0.01, -0.01]));
    }

    #[test]
    fn disabled_vad_passes_audio_through() {
        set_enabled(false);
        assert!(is_speech_with_rate(&[0.0, 0.0], 16_000));
        set_enabled(true);
    }
}
