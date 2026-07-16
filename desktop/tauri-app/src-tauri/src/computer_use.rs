use rs_peekaboo::{ImageMode, Peekaboo, PeekabooConfig};
use serde_json::{json, Value};
use std::path::PathBuf;

fn peekaboo() -> Peekaboo {
    Peekaboo::with_config(PeekabooConfig::default())
}

pub fn screenshot(mode: &str, path: Option<&str>) -> Result<Value, String> {
    let pk = peekaboo();
    let image_mode = match mode {
        "window" => ImageMode::Window,
        "menu" => ImageMode::Menu,
        _ => ImageMode::Screen,
    };
    let path = path.map(PathBuf::from);
    let cap = pk
        .image(image_mode, path, false)
        .map_err(|e| e.to_string())?;
    Ok(json!({
        "path": cap.path.to_string_lossy(),
        "bytes": cap.bytes,
        "mime_type": cap.mime_type,
        "mode": mode,
    }))
}

pub fn doctor() -> Result<Value, String> {
    let pk = peekaboo();
    pk.doctor().map_err(|e| e.to_string())
}
