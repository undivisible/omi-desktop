use std::sync::Mutex;

static PREVIOUS_VOLUME: Mutex<Option<f64>> = Mutex::new(None);

fn applescript(command: &str) -> Result<String, String> {
    let output = std::process::Command::new("/usr/bin/osascript")
        .args(["-e", command])
        .output()
        .map_err(|error| format!("Failed to run osascript: {error}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("osascript failed: {stderr}"));
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

fn current_volume() -> Result<f64, String> {
    let out = applescript("output volume of (get volume settings)")?;
    out.parse::<f64>()
        .map_err(|error| format!("Invalid volume output: {error}"))
}

fn set_volume(value: f64) -> Result<(), String> {
    let value = value.clamp(0.0, 100.0);
    let value = value.round() as i64;
    if !(0..=100).contains(&value) {
        return Err(format!("Volume out of range: {value}"));
    }
    applescript(&format!("set volume output volume {value}"))?;
    Ok(())
}

pub fn duck(level: f64) -> Result<(), String> {
    if let Ok(mut previous) = PREVIOUS_VOLUME.lock() {
        if previous.is_none() {
            *previous = current_volume().ok();
        }
    }
    set_volume(level)
}

pub fn restore() -> Result<(), String> {
    let previous = PREVIOUS_VOLUME
        .lock()
        .ok()
        .and_then(|mut value| value.take())
        .unwrap_or(50.0);
    set_volume(previous)
}
