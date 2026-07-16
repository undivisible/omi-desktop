use rs_peekaboo::automation::Target;
use rs_peekaboo::{Direction, ImageMode, Point};
use rs_peekaboo::{Peekaboo, PeekabooConfig};
use serde_json::{json, Value};
use std::path::PathBuf;

fn peekaboo() -> Peekaboo {
    Peekaboo::with_config(PeekabooConfig::default())
}

fn parse_target(spec: &str) -> Result<Target, String> {
    let spec = spec.trim();
    if let Some((x, y)) = spec.split_once(',') {
        let x: i64 = x.trim().parse().map_err(|_| format!("invalid x: {x}"))?;
        let y: i64 = y.trim().parse().map_err(|_| format!("invalid y: {y}"))?;
        return Ok(Target::Point(Point { x, y }));
    }
    Ok(Target::Query {
        query: spec.to_string(),
        snapshot: None,
    })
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

pub fn see(app: Option<&str>, mode: &str) -> Result<Value, String> {
    let pk = peekaboo();
    let image_mode = match mode {
        "window" => ImageMode::Window,
        "menu" => ImageMode::Menu,
        _ => ImageMode::Screen,
    };
    let snap = pk
        .see(app, image_mode, None, false)
        .map_err(|e| e.to_string())?;
    serde_json::to_value(&snap).map_err(|e| e.to_string())
}

pub fn click(target_spec: &str, button: &str, count: u32) -> Result<Value, String> {
    let pk = peekaboo();
    let target = parse_target(target_spec)?;
    pk.click(target, button, count).map_err(|e| e.to_string())
}

pub fn type_text(text: &str) -> Result<Value, String> {
    let pk = peekaboo();
    pk.type_text(text, false, false, None, None)
        .map_err(|e| e.to_string())
}

pub fn press(key: &str, count: u32) -> Result<Value, String> {
    let pk = peekaboo();
    pk.press(key, count, None).map_err(|e| e.to_string())
}

pub fn hotkey(keys: &str) -> Result<Value, String> {
    let pk = peekaboo();
    let parts: Vec<&str> = keys.split('+').map(|s| s.trim()).collect();
    pk.hotkey(&parts).map_err(|e| e.to_string())
}

pub fn scroll(direction: &str, amount: u32) -> Result<Value, String> {
    let pk = peekaboo();
    let dir = match direction {
        "up" => Direction::Up,
        "left" => Direction::Left,
        "right" => Direction::Right,
        _ => Direction::Down,
    };
    pk.scroll(dir, amount).map_err(|e| e.to_string())
}

pub fn move_cursor(target_spec: &str) -> Result<Value, String> {
    let pk = peekaboo();
    let target = parse_target(target_spec)?;
    pk.move_cursor(target).map_err(|e| e.to_string())
}

pub fn drag(from_spec: &str, to_spec: &str, duration_ms: u64) -> Result<Value, String> {
    let pk = peekaboo();
    let from = parse_target(from_spec)?;
    let to = parse_target(to_spec)?;
    pk.drag(from, to, duration_ms).map_err(|e| e.to_string())
}

pub fn doctor() -> Result<Value, String> {
    let pk = peekaboo();
    pk.doctor().map_err(|e| e.to_string())
}

pub fn list_apps() -> Result<Value, String> {
    let pk = peekaboo();
    pk.list_apps().map_err(|e| e.to_string())
}

pub fn list_windows() -> Result<Value, String> {
    let pk = peekaboo();
    pk.list_windows().map_err(|e| e.to_string())
}

pub fn permissions() -> Value {
    let pk = peekaboo();
    pk.permissions()
}

pub fn open(path_or_url: &str, app: Option<&str>) -> Result<Value, String> {
    let pk = peekaboo();
    pk.open(path_or_url, app, false).map_err(|e| e.to_string())
}

pub fn clipboard_read() -> Result<String, String> {
    let pk = peekaboo();
    pk.clipboard_read().map_err(|e| e.to_string())
}

pub fn clipboard_write(text: &str) -> Result<Value, String> {
    let pk = peekaboo();
    pk.clipboard_write(text).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_target_point() {
        let t = parse_target("100,200").unwrap();
        match t {
            Target::Point(p) => {
                assert_eq!(p.x, 100);
                assert_eq!(p.y, 200);
            }
            _ => panic!("expected Point"),
        }
    }

    #[test]
    fn parse_target_query() {
        let t = parse_target("button Save").unwrap();
        match t {
            Target::Query { query, .. } => assert_eq!(query, "button Save"),
            _ => panic!("expected Query"),
        }
    }

    #[test]
    fn parse_target_with_spaces_around_coords() {
        let t = parse_target(" 50, 60 ").unwrap();
        match t {
            Target::Point(p) => {
                assert_eq!(p.x, 50);
                assert_eq!(p.y, 60);
            }
            _ => panic!("expected Point"),
        }
    }
}
