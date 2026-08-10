//! Speech profile — one-shot recording, 16 kHz mono WAV, authenticated upload.
//! Records microphone via cpal, resamples to 16 kHz, writes WAV to temp dir,
//! then POSTs to `POST /v3/upload-audio`.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Record microphone for `duration_secs`, save as 16 kHz mono WAV.
/// Returns path to the temporary WAV file.
pub fn record_audio(duration_secs: f64) -> Result<PathBuf, String> {
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

    if !duration_secs.is_finite() || !(0.0..=60.0).contains(&duration_secs) {
        return Err("Recording duration must be between 0 and 60 seconds".to_string());
    }

    let host = cpal::default_host();
    let device = host
        .default_input_device()
        .ok_or_else(|| "No microphone available".to_string())?;
    let config = device.default_input_config().map_err(|e| e.to_string())?;
    let input_rate = config.sample_rate().0;
    let buf = Arc::new(Mutex::new(Vec::new()));
    let capture = buf.clone();
    let err_flag = Arc::new(Mutex::new(Option::<String>::None));
    let err_cap = err_flag.clone();

    let stream = match config.sample_format() {
        cpal::SampleFormat::F32 => device
            .build_input_stream(
                &config.config(),
                move |data: &[f32], _| {
                    if let Ok(mut b) = capture.lock() {
                        b.extend_from_slice(data);
                    }
                },
                move |err| {
                    if let Ok(mut e) = err_cap.lock() {
                        *e = Some(err.to_string());
                    }
                },
                None,
            )
            .map_err(|e| e.to_string())?,
        cpal::SampleFormat::I16 => device
            .build_input_stream(
                &config.config(),
                move |data: &[i16], _| {
                    if let Ok(mut b) = capture.lock() {
                        b.extend(data.iter().map(|&s| s as f32 / i16::MAX as f32));
                    }
                },
                move |err| {
                    if let Ok(mut e) = err_cap.lock() {
                        *e = Some(err.to_string());
                    }
                },
                None,
            )
            .map_err(|e| e.to_string())?,
        fmt => return Err(format!("Unsupported input sample format: {fmt:?}")),
    };

    stream.play().map_err(|e| e.to_string())?;
    std::thread::sleep(Duration::from_secs_f64(duration_secs));
    drop(stream);

    // Check for capture errors
    if let Ok(e) = err_flag.lock() {
        if let Some(msg) = e.as_ref() {
            return Err(format!("Microphone error during recording: {msg}"));
        }
    }

    let samples_f32 = buf.lock().map_err(|e| format!("Buffer lock: {e}"))?.clone();

    if samples_f32.len() < 100 {
        return Err("Recorded audio is too short (less than 100 samples)".to_string());
    }

    // Convert f32 → i16 PCM
    let pcm = samples_f32
        .iter()
        .map(|&s| (s.clamp(-1.0, 1.0) * i16::MAX as f32) as i16)
        .collect::<Vec<_>>();

    // Resample to 16 kHz if needed
    let target_rate: u32 = 16_000;
    let pcm_16k = if input_rate == target_rate {
        pcm
    } else {
        resample_linear(&pcm, input_rate, target_rate)
    };

    let path = std::env::temp_dir().join(format!("omi-speech-profile-{}.wav", std::process::id()));
    write_wav(&path, &pcm_16k, target_rate)?;
    Ok(path)
}

/// Linear interpolation resample.
fn resample_linear(input: &[i16], input_rate: u32, target_rate: u32) -> Vec<i16> {
    let ratio = input_rate as f64 / target_rate as f64;
    let out_len = (input.len() as f64 / ratio).ceil() as usize;
    let mut out = Vec::with_capacity(out_len);
    for i in 0..out_len {
        let src = i as f64 * ratio;
        let idx = src as usize;
        let frac = src - idx as f64;
        if idx + 1 < input.len() {
            let a = input[idx] as f64;
            let b = input[idx + 1] as f64;
            out.push((a + (b - a) * frac) as i16);
        } else {
            out.push(*input.last().unwrap_or(&0));
        }
    }
    out
}

/// Write 16-bit mono PCM to WAV file.
fn write_wav(path: &PathBuf, pcm: &[i16], sample_rate: u32) -> Result<(), String> {
    let channels: u16 = 1;
    let bits_per_sample: u16 = 16;
    let bytes_per_sample = bits_per_sample as u32 / 8;
    let block_align = bytes_per_sample as u16 * channels;
    let byte_rate = sample_rate * bytes_per_sample * channels as u32;
    let data_size = pcm.len() as u32 * bytes_per_sample;
    let file_size = 36 + data_size;

    let mut raw = Vec::with_capacity(44 + pcm.len() * 2);
    raw.extend_from_slice(b"RIFF");
    raw.extend_from_slice(&file_size.to_le_bytes());
    raw.extend_from_slice(b"WAVE");
    raw.extend_from_slice(b"fmt ");
    raw.extend_from_slice(&16u32.to_le_bytes()); // chunk size
    raw.extend_from_slice(&1u16.to_le_bytes()); // PCM
    raw.extend_from_slice(&channels.to_le_bytes());
    raw.extend_from_slice(&sample_rate.to_le_bytes());
    raw.extend_from_slice(&byte_rate.to_le_bytes());
    raw.extend_from_slice(&block_align.to_le_bytes());
    raw.extend_from_slice(&(bits_per_sample).to_le_bytes());
    raw.extend_from_slice(b"data");
    raw.extend_from_slice(&data_size.to_le_bytes());
    for &s in pcm {
        raw.extend_from_slice(&s.to_le_bytes());
    }
    std::fs::write(path, &raw).map_err(|e| format!("Write WAV: {e}"))
}

/// Upload WAV file to `POST /v3/upload-audio`.
pub async fn upload_audio(path: PathBuf, token: &str) -> Result<String, String> {
    let path = validate_upload_path(&path)?;
    let bytes = tokio::fs::read(&path)
        .await
        .map_err(|e| format!("Read WAV: {e}"))?;

    let base =
        std::env::var("OMI_PYTHON_API_URL").unwrap_or_else(|_| "https://api.omi.me/".to_string());
    let url = if base.ends_with('/') {
        format!("{base}v3/upload-audio")
    } else {
        format!("{base}/v3/upload-audio")
    };

    let part = reqwest::multipart::Part::bytes(bytes)
        .file_name("speech_profile.wav")
        .mime_str("audio/wav")
        .map_err(|e| format!("Build multipart: {e}"))?;

    let form = reqwest::multipart::Form::new().part("file", part);

    let response = reqwest::Client::new()
        .post(&url)
        .bearer_auth(token)
        .multipart(form)
        .send()
        .await
        .map_err(|e| format!("Upload request failed: {e}"))?;

    let status = response.status();
    if !status.is_success() {
        let body = response.text().await.unwrap_or_default();
        return Err(format!("Upload failed ({status}): {body}"));
    }

    let data: serde_json::Value = response
        .json()
        .await
        .map_err(|e| format!("Parse response: {e}"))?;

    Ok(data["url"].as_str().unwrap_or("").to_string())
}

pub fn validate_upload_path(path: impl AsRef<Path>) -> Result<PathBuf, String> {
    const MAX_UPLOAD_BYTES: u64 = 25 * 1024 * 1024;

    let canonical = path
        .as_ref()
        .canonicalize()
        .map_err(|_| "Speech profile upload must use a recorded Omi WAV file.".to_string())?;
    let temp_dir = std::env::temp_dir()
        .canonicalize()
        .map_err(|error| format!("Resolve temporary directory: {error}"))?;
    if !canonical.starts_with(&temp_dir) {
        return Err("Speech profile upload must use a recorded Omi WAV file.".into());
    }
    let file_name = canonical
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("");
    if !file_name.starts_with("omi-speech-profile-") || !file_name.ends_with(".wav") {
        return Err("Speech profile upload must use a recorded Omi WAV file.".into());
    }
    if !canonical.is_file() {
        return Err("Speech profile upload must use a recorded Omi WAV file.".into());
    }
    let metadata = std::fs::metadata(&canonical).map_err(|error| error.to_string())?;
    if metadata.len() > MAX_UPLOAD_BYTES {
        return Err("Speech profile upload must be 25 MB or smaller.".into());
    }
    let mut file = std::fs::File::open(&canonical).map_err(|error| error.to_string())?;
    let mut header = [0u8; 12];
    file.read_exact(&mut header)
        .map_err(|_| "Speech profile upload must be a WAV file.".to_string())?;
    if &header[0..4] != b"RIFF" || &header[8..12] != b"WAVE" {
        return Err("Speech profile upload must be a WAV file.".into());
    }
    Ok(canonical)
}

#[cfg(test)]
mod tests {
    use super::{record_audio, resample_linear, validate_upload_path, write_wav};

    #[test]
    fn rejects_invalid_recording_duration_without_opening_the_microphone() {
        assert!(record_audio(f64::NAN).is_err());
        assert!(record_audio(61.0).is_err());
    }

    #[test]
    fn resample_preserves_length_when_rates_match() {
        let input = vec![0i16, 100, -100, 32767, -32768];
        let out = resample_linear(&input, 16000, 16000);
        assert_eq!(out, input);
    }

    #[test]
    fn resample_downscales_48k_to_16k() {
        // 3 samples at 48 kHz → 1 sample at 16 kHz
        let input = vec![100i16, 200, 300];
        let out = resample_linear(&input, 48000, 16000);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0], 100);
    }

    #[test]
    fn write_wav_produces_valid_header() {
        let dir = std::env::temp_dir();
        let path = dir.join("test-speech.wav");
        let pcm = vec![0i16, 100, -100, 32767];
        write_wav(&path, &pcm, 16000).unwrap();
        let data = std::fs::read(&path).unwrap();
        assert_eq!(&data[0..4], b"RIFF");
        assert_eq!(&data[8..12], b"WAVE");
        assert_eq!(&data[20..22], &[1u8, 0]); // PCM
        assert_eq!(&data[22..24], &[1u8, 0]); // mono
        assert_eq!(&data[24..28], &[0x80, 0x3E, 0x00, 0x00]); // 16000
        assert_eq!(&data[34..36], &[16u8, 0]); // 16-bit
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn validate_upload_path_accepts_recorded_temp_wav() {
        let temp = tempfile::tempdir_in(std::env::temp_dir()).unwrap();
        let path = temp.path().join("omi-speech-profile-test.wav");
        write_wav(&path, &[0, 100], 16000).unwrap();

        assert_eq!(
            validate_upload_path(&path).unwrap(),
            path.canonicalize().unwrap()
        );
    }

    #[test]
    fn validate_upload_path_rejects_non_recorded_filename() {
        let temp = tempfile::tempdir_in(std::env::temp_dir()).unwrap();
        let path = temp.path().join("other.wav");
        write_wav(&path, &[0, 100], 16000).unwrap();

        assert_eq!(
            validate_upload_path(&path).unwrap_err(),
            "Speech profile upload must use a recorded Omi WAV file."
        );
    }

    #[test]
    fn validate_upload_path_rejects_non_wav_content() {
        let temp = tempfile::tempdir_in(std::env::temp_dir()).unwrap();
        let path = temp.path().join("omi-speech-profile-test.wav");
        std::fs::write(&path, b"not wave").unwrap();

        assert_eq!(
            validate_upload_path(&path).unwrap_err(),
            "Speech profile upload must be a WAV file."
        );
    }
}
