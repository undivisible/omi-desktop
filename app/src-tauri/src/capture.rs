//! Audio capture — cross-platform wrapper.
//! macOS: CoreAudio via objc2. Windows/Linux: cpal (stub).

#[cfg(target_os = "macos")]
mod platform {
    use crate::capture_policy::{capture_plan, CapturePlan, SystemAudioCaptureMode};
    use corti_coreaudio::{CaptureSession, OutputLayout, TapTarget};
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    use cpal::{SampleFormat, Stream, StreamConfig};
    use serde::Serialize;
    use std::{
        fs::File,
        io::{Read, Seek, SeekFrom},
        path::PathBuf,
        sync::{
            atomic::{AtomicBool, Ordering},
            mpsc, Arc, LazyLock,
        },
        time::{Duration, SystemTime, UNIX_EPOCH},
    };

    struct CaptureState {
        recording: bool,
        level: f32,
        sample_rate: u32,
        system_audio_requested: bool,
        system_audio_capturing: bool,
        system_audio_message: Option<String>,
    }

    #[derive(Clone, Serialize)]
    pub struct CaptureStatus {
        pub microphone: bool,
        pub system_audio_requested: bool,
        pub system_audio_capturing: bool,
        pub system_audio_message: Option<String>,
    }

    enum CaptureControl {
        Stop,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum CaptureSource {
        Microphone,
        SystemTap,
    }

    static STATE: LazyLock<std::sync::Mutex<CaptureState>> = LazyLock::new(|| {
        std::sync::Mutex::new(CaptureState {
            recording: false,
            level: 0.0,
            sample_rate: 16_000,
            system_audio_requested: false,
            system_audio_capturing: false,
            system_audio_message: None,
        })
    });
    static CONTROL: LazyLock<std::sync::Mutex<Option<mpsc::Sender<CaptureControl>>>> =
        LazyLock::new(|| std::sync::Mutex::new(None));

    pub fn check_screen_permission() -> bool {
        extern "C" {
            fn CGPreflightScreenCaptureAccess() -> bool;
        }
        // SAFETY: CGPreflightScreenCaptureAccess takes no pointer arguments and is safe to call.
        unsafe { CGPreflightScreenCaptureAccess() }
    }

    pub fn request_screen_permission() -> bool {
        extern "C" {
            fn CGRequestScreenCaptureAccess() -> bool;
        }
        // SAFETY: CGRequestScreenCaptureAccess takes no pointer arguments and is safe to call.
        unsafe { CGRequestScreenCaptureAccess() }
    }

    fn downmix(samples: &[f32], channels: usize) -> Vec<f32> {
        samples
            .chunks(channels.max(1))
            .map(|frame| frame.iter().sum::<f32>() / frame.len() as f32)
            .collect()
    }

    fn process_mono(mono: Vec<f32>) {
        if mono.is_empty() {
            return;
        }
        let level =
            (mono.iter().map(|sample| sample * sample).sum::<f32>() / mono.len() as f32).sqrt();
        if let Ok(mut state) = STATE.lock() {
            state.level = level;
        }
        crate::rewind_core::append_audio_samples(&mono);
        crate::stt::push_audio(mono);
    }

    fn process_samples(samples: impl Iterator<Item = f32>, channels: usize) {
        let values: Vec<f32> = samples.collect();
        if values.is_empty() {
            return;
        }
        process_mono(downmix(&values, channels));
    }

    fn build_stream(
        device: &cpal::Device,
        config: &StreamConfig,
        format: SampleFormat,
    ) -> Result<Stream, String> {
        let channels = config.channels as usize;
        let on_error = |error| eprintln!("capture stream error: {error}");
        match format {
            SampleFormat::F32 => device
                .build_input_stream(
                    config,
                    move |data: &[f32], _| process_samples(data.iter().copied(), channels),
                    on_error,
                    None,
                )
                .map_err(|error| error.to_string()),
            SampleFormat::I16 => device
                .build_input_stream(
                    config,
                    move |data: &[i16], _| {
                        process_samples(
                            data.iter().map(|sample| *sample as f32 / i16::MAX as f32),
                            channels,
                        )
                    },
                    on_error,
                    None,
                )
                .map_err(|error| error.to_string()),
            SampleFormat::U16 => device
                .build_input_stream(
                    config,
                    move |data: &[u16], _| {
                        process_samples(
                            data.iter()
                                .map(|sample| (*sample as f32 / u16::MAX as f32) * 2.0 - 1.0),
                            channels,
                        )
                    },
                    on_error,
                    None,
                )
                .map_err(|error| error.to_string()),
            format => Err(format!("Unsupported input sample format: {format:?}")),
        }
    }

    fn start_microphone_capture() -> Result<(), String> {
        if is_recording() {
            return Ok(());
        }
        let (control_tx, control_rx) = mpsc::channel();
        let (ready_tx, ready_rx) = mpsc::sync_channel(1);
        std::thread::Builder::new()
            .name("omi-capture".into())
            .spawn(move || {
                let result = (|| {
                    let device = cpal::default_host()
                        .default_input_device()
                        .ok_or_else(|| "No default microphone is available".to_string())?;
                    let supported = device
                        .default_input_config()
                        .map_err(|error| error.to_string())?;
                    let config = supported.config();
                    let stream = build_stream(&device, &config, supported.sample_format())?;
                    stream.play().map_err(|error| error.to_string())?;
                    Ok::<(Stream, u32), String>((stream, config.sample_rate.0))
                })();
                match result {
                    Ok((stream, sample_rate)) => {
                        let _ = ready_tx.send(Ok(sample_rate));
                        let _ = control_rx.recv();
                        drop(stream);
                    }
                    Err(error) => {
                        let _ = ready_tx.send(Err(error));
                    }
                }
            })
            .map_err(|error| error.to_string())?;
        let sample_rate = ready_rx
            .recv()
            .map_err(|_| "Capture thread exited before it started".to_string())??;
        let mut state = STATE
            .lock()
            .map_err(|_| "Capture state is unavailable".to_string())?;
        state.recording = true;
        state.level = 0.0;
        state.sample_rate = sample_rate;
        *CONTROL
            .lock()
            .map_err(|_| "Capture control is unavailable".to_string())? = Some(control_tx);
        Ok(())
    }

    pub fn start_capture() -> Result<(), String> {
        start_microphone_capture()
    }

    fn capture_source(plan: CapturePlan, system_tap_available: bool) -> CaptureSource {
        if plan.system_audio && system_tap_available {
            CaptureSource::SystemTap
        } else {
            CaptureSource::Microphone
        }
    }

    fn capture_path() -> PathBuf {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        std::env::temp_dir().join(format!(
            "omi-system-audio-{}-{stamp}.wav",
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
        let deadline = std::time::Instant::now() + Duration::from_secs(2);
        loop {
            if let Ok(sample_rate) = wav_sample_rate(path) {
                if sample_rate > 0 {
                    return Ok(sample_rate);
                }
            }
            if std::time::Instant::now() >= deadline {
                return Err(
                    "System audio permission was not granted or the audio tap did not start"
                        .to_string(),
                );
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    fn pcm_stereo_to_mono(bytes: &[u8], remainder: &mut Vec<u8>) -> Vec<f32> {
        remainder.extend_from_slice(bytes);
        let complete = remainder.len() / 4 * 4;
        let mono = remainder[..complete]
            .chunks_exact(4)
            .map(|frame| {
                let microphone = i16::from_le_bytes([frame[0], frame[1]]) as f32 / i16::MAX as f32;
                let system = i16::from_le_bytes([frame[2], frame[3]]) as f32 / i16::MAX as f32;
                (microphone + system) * 0.5
            })
            .collect();
        remainder.drain(..complete);
        mono
    }

    fn stream_system_audio(path: PathBuf, running: Arc<AtomicBool>) {
        let Ok(mut file) = File::open(path) else {
            return;
        };
        if file.seek(SeekFrom::Start(44)).is_err() {
            return;
        }
        let mut bytes = [0u8; 16_384];
        let mut remainder = Vec::new();
        while running.load(Ordering::Acquire) {
            match file.read(&mut bytes) {
                Ok(0) => std::thread::sleep(Duration::from_millis(20)),
                Ok(read) => process_mono(pcm_stereo_to_mono(&bytes[..read], &mut remainder)),
                Err(_) => break,
            }
        }
    }

    fn start_system_audio_capture() -> Result<u32, String> {
        let path = capture_path();
        let (control_tx, control_rx) = mpsc::channel();
        let (ready_tx, ready_rx) = mpsc::sync_channel(1);
        std::thread::Builder::new()
            .name("omi-system-audio".into())
            .spawn(move || {
                let Ok(session) = CaptureSession::start_recording(
                    TapTarget::Global,
                    path.clone(),
                    OutputLayout::TwoTrack,
                ) else {
                    let _ = ready_tx.send(Err("Unable to start the system audio tap".to_string()));
                    return;
                };
                let Ok(sample_rate) = wait_for_wav_sample_rate(&path) else {
                    let _ = session.stop();
                    let _ = std::fs::remove_file(path);
                    let _ = ready_tx.send(Err(
                        "System audio permission was not granted or the audio tap did not start"
                            .to_string(),
                    ));
                    return;
                };
                let running = Arc::new(AtomicBool::new(true));
                let reader = {
                    let path = path.clone();
                    let running = running.clone();
                    std::thread::Builder::new()
                        .name("omi-system-audio-pcm".into())
                        .spawn(move || stream_system_audio(path, running))
                };
                let Ok(reader) = reader else {
                    running.store(false, Ordering::Release);
                    let _ = session.stop();
                    let _ = std::fs::remove_file(path);
                    let _ = ready_tx.send(Err("Unable to stream system audio".to_string()));
                    return;
                };
                let _ = ready_tx.send(Ok(sample_rate));
                let _ = control_rx.recv();
                running.store(false, Ordering::Release);
                let _ = reader.join();
                let _ = session.stop();
                let _ = std::fs::remove_file(path);
            })
            .map_err(|error| error.to_string())?;
        let sample_rate = ready_rx
            .recv()
            .map_err(|_| "System audio capture exited before it started".to_string())??;
        *CONTROL
            .lock()
            .map_err(|_| "Capture control is unavailable".to_string())? = Some(control_tx);
        Ok(sample_rate)
    }

    pub fn start_meeting_capture(mode: SystemAudioCaptureMode) -> Result<(), String> {
        let plan = capture_plan(mode, true, true);
        let source = capture_source(plan, plan.system_audio && check_screen_permission());
        let (sample_rate, system_audio_capturing, system_audio_message) = match source {
            CaptureSource::SystemTap => match start_system_audio_capture() {
                Ok(sample_rate) => (sample_rate, true, None),
                Err(error) => {
                    start_microphone_capture()?;
                    (
                        sample_rate(),
                        false,
                        Some(format!(
                            "System audio unavailable: {error}. Microphone capture continues."
                        )),
                    )
                }
            },
            CaptureSource::Microphone => {
                start_microphone_capture()?;
                (
                    sample_rate(),
                    false,
                    plan.system_audio.then(|| {
                        "System audio permission is unavailable; microphone capture continues."
                            .to_string()
                    }),
                )
            }
        };
        let mut state = STATE
            .lock()
            .map_err(|_| "Capture state is unavailable".to_string())?;
        state.recording = true;
        state.level = 0.0;
        state.sample_rate = sample_rate;
        state.system_audio_requested = plan.system_audio;
        state.system_audio_capturing = system_audio_capturing;
        state.system_audio_message = system_audio_message;
        Ok(())
    }

    pub fn stop_capture() {
        crate::stt::stop_streaming();
        if let Ok(mut control) = CONTROL.lock() {
            if let Some(sender) = control.take() {
                let _ = sender.send(CaptureControl::Stop);
            }
        }
        if let Ok(mut state) = STATE.lock() {
            state.recording = false;
            state.level = 0.0;
            state.system_audio_requested = false;
            state.system_audio_capturing = false;
            state.system_audio_message = None;
        }
    }

    pub fn is_recording() -> bool {
        STATE.lock().map(|state| state.recording).unwrap_or(false)
    }

    pub fn get_audio_level() -> f32 {
        STATE.lock().map(|state| state.level).unwrap_or(0.0)
    }

    pub fn sample_rate() -> u32 {
        STATE
            .lock()
            .map(|state| state.sample_rate)
            .unwrap_or(16_000)
    }

    pub fn get_capture_status() -> CaptureStatus {
        let (microphone, system_audio_requested, system_audio_capturing, system_audio_message) =
            STATE
                .lock()
                .map(|state| {
                    (
                        state.recording,
                        state.system_audio_requested,
                        state.system_audio_capturing,
                        state.system_audio_message.clone(),
                    )
                })
                .unwrap_or((false, false, false, None));
        CaptureStatus {
            microphone,
            system_audio_requested,
            system_audio_capturing,
            system_audio_message,
        }
    }

    #[cfg(test)]
    mod tests {
        use super::{capture_source, downmix, pcm_stereo_to_mono, CaptureSource};
        use crate::capture_policy::{capture_plan, SystemAudioCaptureMode};

        #[test]
        fn downmixes_interleaved_channels() {
            assert_eq!(downmix(&[0.2, 0.6, -0.5, 0.5], 2), vec![0.4, 0.0]);
        }

        #[test]
        fn system_audio_policy_prefers_the_tap_when_permission_is_available() {
            assert_eq!(
                capture_source(
                    capture_plan(SystemAudioCaptureMode::Always, true, true),
                    true
                ),
                CaptureSource::SystemTap
            );
        }

        #[test]
        fn system_audio_pcm_mixes_two_tracks_without_losing_partial_frames() {
            let mut remainder = Vec::new();
            assert!(pcm_stereo_to_mono(&[255, 127, 0], &mut remainder).is_empty());
            assert_eq!(pcm_stereo_to_mono(&[0, 3], &mut remainder), vec![0.5]);
        }
    }
}

#[cfg(not(target_os = "macos"))]
mod platform {
    use crate::capture_policy::SystemAudioCaptureMode;
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    use cpal::{SampleFormat, Stream, StreamConfig};
    use serde::Serialize;
    use std::sync::{mpsc, LazyLock, Mutex};

    struct CaptureState {
        recording: bool,
        level: f32,
        sample_rate: u32,
    }

    #[derive(Clone, Serialize)]
    pub struct CaptureStatus {
        pub microphone: bool,
        pub system_audio_requested: bool,
        pub system_audio_capturing: bool,
        pub system_audio_message: Option<String>,
    }

    enum CaptureControl {
        Stop,
    }

    static STATE: LazyLock<Mutex<CaptureState>> = LazyLock::new(|| {
        Mutex::new(CaptureState {
            recording: false,
            level: 0.0,
            sample_rate: 16_000,
        })
    });
    static CONTROL: LazyLock<Mutex<Option<mpsc::Sender<CaptureControl>>>> =
        LazyLock::new(|| Mutex::new(None));

    fn downmix(samples: &[f32], channels: usize) -> Vec<f32> {
        samples
            .chunks(channels.max(1))
            .map(|frame| frame.iter().sum::<f32>() / frame.len() as f32)
            .collect()
    }

    fn process_mono(mono: Vec<f32>) {
        if mono.is_empty() {
            return;
        }
        let level =
            (mono.iter().map(|sample| sample * sample).sum::<f32>() / mono.len() as f32).sqrt();
        if let Ok(mut state) = STATE.lock() {
            state.level = level;
        }
        crate::rewind_core::append_audio_samples(&mono);
        crate::stt::push_audio(mono);
    }

    fn process_samples(samples: impl Iterator<Item = f32>, channels: usize) {
        let values: Vec<f32> = samples.collect();
        if values.is_empty() {
            return;
        }
        process_mono(downmix(&values, channels));
    }

    fn build_stream(
        device: &cpal::Device,
        config: &StreamConfig,
        format: SampleFormat,
    ) -> Result<Stream, String> {
        let channels = config.channels as usize;
        let on_error = |error| eprintln!("capture stream error: {error}");
        match format {
            SampleFormat::F32 => device
                .build_input_stream(
                    config,
                    move |data: &[f32], _| process_samples(data.iter().copied(), channels),
                    on_error,
                    None,
                )
                .map_err(|error| error.to_string()),
            SampleFormat::I16 => device
                .build_input_stream(
                    config,
                    move |data: &[i16], _| {
                        process_samples(
                            data.iter().map(|sample| *sample as f32 / i16::MAX as f32),
                            channels,
                        )
                    },
                    on_error,
                    None,
                )
                .map_err(|error| error.to_string()),
            SampleFormat::U16 => device
                .build_input_stream(
                    config,
                    move |data: &[u16], _| {
                        process_samples(
                            data.iter()
                                .map(|sample| (*sample as f32 / u16::MAX as f32) * 2.0 - 1.0),
                            channels,
                        )
                    },
                    on_error,
                    None,
                )
                .map_err(|error| error.to_string()),
            format => Err(format!("Unsupported input sample format: {format:?}")),
        }
    }

    fn start_microphone_capture() -> Result<(), String> {
        if is_recording() {
            return Ok(());
        }
        let (control_tx, control_rx) = mpsc::channel();
        let (ready_tx, ready_rx) = mpsc::sync_channel(1);
        std::thread::Builder::new()
            .name("omi-capture".into())
            .spawn(move || {
                let result = (|| {
                    let device = cpal::default_host()
                        .default_input_device()
                        .ok_or_else(|| "No default microphone is available".to_string())?;
                    let supported = device
                        .default_input_config()
                        .map_err(|error| error.to_string())?;
                    let config = supported.config();
                    let stream = build_stream(&device, &config, supported.sample_format())?;
                    stream.play().map_err(|error| error.to_string())?;
                    Ok::<(Stream, u32), String>((stream, config.sample_rate.0))
                })();
                match result {
                    Ok((stream, sample_rate)) => {
                        let _ = ready_tx.send(Ok(sample_rate));
                        let _ = control_rx.recv();
                        drop(stream);
                    }
                    Err(error) => {
                        let _ = ready_tx.send(Err(error));
                    }
                }
            })
            .map_err(|error| error.to_string())?;
        let sample_rate = ready_rx
            .recv()
            .map_err(|_| "Capture thread exited before it started".to_string())??;
        let mut state = STATE
            .lock()
            .map_err(|_| "Capture state is unavailable".to_string())?;
        state.recording = true;
        state.level = 0.0;
        state.sample_rate = sample_rate;
        *CONTROL
            .lock()
            .map_err(|_| "Capture control is unavailable".to_string())? = Some(control_tx);
        Ok(())
    }

    pub fn check_screen_permission() -> bool {
        false
    }
    pub fn request_screen_permission() -> bool {
        false
    }
    pub fn start_capture() -> Result<(), String> {
        start_microphone_capture()
    }
    pub fn start_meeting_capture(_: SystemAudioCaptureMode) -> Result<(), String> {
        start_microphone_capture()
    }
    pub fn stop_capture() {
        crate::stt::stop_streaming();
        if let Ok(mut control) = CONTROL.lock() {
            if let Some(sender) = control.take() {
                let _ = sender.send(CaptureControl::Stop);
            }
        }
        if let Ok(mut state) = STATE.lock() {
            state.recording = false;
            state.level = 0.0;
        }
    }
    pub fn is_recording() -> bool {
        STATE.lock().map(|state| state.recording).unwrap_or(false)
    }
    pub fn get_audio_level() -> f32 {
        STATE.lock().map(|state| state.level).unwrap_or(0.0)
    }
    pub fn sample_rate() -> u32 {
        STATE
            .lock()
            .map(|state| state.sample_rate)
            .unwrap_or(16_000)
    }
    pub fn get_capture_status() -> CaptureStatus {
        let microphone = STATE.lock().map(|state| state.recording).unwrap_or(false);
        CaptureStatus {
            microphone,
            system_audio_requested: false,
            system_audio_capturing: false,
            system_audio_message: None,
        }
    }
}

pub use platform::*;
