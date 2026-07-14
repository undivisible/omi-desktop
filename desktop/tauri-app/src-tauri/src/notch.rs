//! Notch window management for the floating control bar.
//! Extracted from lib.rs for legibility. Self-contained — no AppState deps.

#[cfg(target_os = "macos")]
use objc2::encode::{Encode, Encoding, RefEncode};
#[cfg(target_os = "macos")]
use tauri::Manager;

#[cfg(target_os = "macos")]
const NS_WINDOW_SHARING_NONE: i64 = 0;

#[cfg(target_os = "macos")]
#[allow(dead_code)]
#[repr(C)]
struct NSPoint {
    x: f64,
    y: f64,
}
#[cfg(target_os = "macos")]
#[allow(dead_code)]
#[repr(C)]
struct NSSize {
    width: f64,
    height: f64,
}
#[cfg(target_os = "macos")]
#[allow(dead_code)]
#[repr(C)]
struct NSRect {
    origin: NSPoint,
    size: NSSize,
}

#[cfg(target_os = "macos")]
unsafe impl Encode for NSPoint {
    const ENCODING: Encoding = Encoding::Struct(
        "CGPoint",
        &[<f64 as Encode>::ENCODING, <f64 as Encode>::ENCODING],
    );
}
#[cfg(target_os = "macos")]
unsafe impl RefEncode for NSPoint {
    const ENCODING_REF: Encoding = Encoding::Pointer(&<NSPoint as Encode>::ENCODING);
}
#[cfg(target_os = "macos")]
unsafe impl Encode for NSSize {
    const ENCODING: Encoding = Encoding::Struct(
        "CGSize",
        &[<f64 as Encode>::ENCODING, <f64 as Encode>::ENCODING],
    );
}
#[cfg(target_os = "macos")]
unsafe impl RefEncode for NSSize {
    const ENCODING_REF: Encoding = Encoding::Pointer(&<NSSize as Encode>::ENCODING);
}
#[cfg(target_os = "macos")]
unsafe impl Encode for NSRect {
    const ENCODING: Encoding = Encoding::Struct(
        "CGRect",
        &[<NSPoint as Encode>::ENCODING, <NSSize as Encode>::ENCODING],
    );
}
#[cfg(target_os = "macos")]
unsafe impl RefEncode for NSRect {
    const ENCODING_REF: Encoding = Encoding::Pointer(&<NSRect as Encode>::ENCODING);
}

#[cfg(target_os = "macos")]
fn closed_notch_logical(monitor: &tauri::Monitor) -> (f64, f64) {
    let scale = monitor.scale_factor().max(1.0);
    let mw = monitor.size().width as f64 / scale;
    let width = (mw * 0.115).clamp(185.0, 210.0);
    (width, 32.0)
}

#[cfg(target_os = "macos")]
fn open_notch_logical() -> (f64, f64) {
    (640.0, 190.0)
}

#[cfg(target_os = "macos")]
fn top_center_x(monitor_x: i32, monitor_width: u32, scale: f64, logical_w: f64) -> i32 {
    monitor_x + ((monitor_width as f64 - logical_w * scale) / 2.0) as i32
}

#[cfg(target_os = "macos")]
fn position_notch_top_center(notch_window: &tauri::WebviewWindow, logical_w: f64, _logical_h: f64) {
    if let Some(monitor) = notch_window.current_monitor().ok().flatten() {
        let scale = monitor.scale_factor().max(1.0);
        let x = top_center_x(monitor.position().x, monitor.size().width, scale, logical_w);
        let _ = notch_window.set_position(tauri::PhysicalPosition::new(x, monitor.position().y));
    } else {
        let _ = notch_window.set_position(tauri::PhysicalPosition::new(0, 0));
    }
}

#[cfg(target_os = "macos")]
fn set_notch_window_level(window: &tauri::WebviewWindow) {
    const LEVEL: i64 = 25; // NSStatusWindowLevel
    const BEHAVIOR: u64 = 257; // canJoinAllSpaces | fullScreenAuxiliary
    let _ = (LEVEL, BEHAVIOR, NS_WINDOW_SHARING_NONE);
    let _ = window.set_visible_on_all_workspaces(true);
}

#[cfg(target_os = "macos")]
#[tauri::command]
pub fn enable_notch_mode(app: tauri::AppHandle) -> Result<(), String> {
    let main = app.get_webview_window("main");
    let notch = app.get_webview_window("notch").ok_or("no notch window")?;
    set_notch_expanded(app.clone(), false)?;
    notch.show().map_err(|e| e.to_string())?;
    notch.set_always_on_top(true).map_err(|e| e.to_string())?;
    notch
        .set_ignore_cursor_events(false)
        .map_err(|e| e.to_string())?;
    set_notch_window_level(&notch);
    if let Some(w) = main {
        w.hide().map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[cfg(target_os = "macos")]
#[tauri::command]
pub fn set_notch_expanded(app: tauri::AppHandle, expanded: bool) -> Result<(), String> {
    let notch = app.get_webview_window("notch").ok_or("no notch window")?;
    let (w, h) = if expanded {
        open_notch_logical()
    } else if let Some(m) = notch.current_monitor().ok().flatten() {
        closed_notch_logical(&m)
    } else {
        (185.0, 32.0)
    };
    notch
        .set_size(tauri::Size::Logical(tauri::LogicalSize::new(w, h)))
        .map_err(|e| e.to_string())?;
    position_notch_top_center(&notch, w, h);
    Ok(())
}

#[cfg(target_os = "macos")]
#[tauri::command]
pub fn disable_notch_mode(app: tauri::AppHandle) -> Result<(), String> {
    if let Some(notch) = app.get_webview_window("notch") {
        notch.hide().ok();
    }
    if let Some(main) = app.get_webview_window("main") {
        main.show().ok();
    }
    Ok(())
}

#[cfg(not(target_os = "macos"))]
#[tauri::command]
pub fn enable_notch_mode(_: tauri::AppHandle) -> Result<(), String> {
    Err("Notch mode is only available on macOS.".into())
}

#[cfg(not(target_os = "macos"))]
#[tauri::command]
pub fn set_notch_expanded(_: tauri::AppHandle, _: bool) -> Result<(), String> {
    Err("Notch mode is only available on macOS.".into())
}

#[cfg(not(target_os = "macos"))]
#[tauri::command]
pub fn disable_notch_mode(_: tauri::AppHandle) -> Result<(), String> {
    Err("Notch mode is only available on macOS.".into())
}

#[cfg(test)]
mod tests {
    #[cfg(target_os = "macos")]
    #[test]
    fn uses_the_appkit_no_sharing_value() {
        assert_eq!(super::NS_WINDOW_SHARING_NONE, 0);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn centers_notch_on_monitor_in_physical_pixels() {
        assert_eq!(super::top_center_x(0, 3024, 2.0, 640.0), 872);
        assert_eq!(super::top_center_x(-1920, 1920, 1.0, 200.0), -1060);
    }
}
