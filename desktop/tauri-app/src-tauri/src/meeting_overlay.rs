use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{Emitter, Manager};

static OVERLAY_VISIBLE: AtomicBool = AtomicBool::new(false);

#[allow(dead_code)]
pub fn overlay_visible() -> bool {
    OVERLAY_VISIBLE.load(Ordering::Relaxed)
}

#[cfg(target_os = "macos")]
fn position_overlay_top_right(window: &tauri::WebviewWindow) {
    if let Some(monitor) = window.current_monitor().ok().flatten() {
        let monitor_size = monitor.size();
        let monitor_pos = monitor.position();
        let win_size = window
            .outer_size()
            .ok()
            .unwrap_or(tauri::PhysicalSize::new(360, 480));
        let scale = monitor.scale_factor();
        let x = monitor_pos.x + monitor_size.width as i32
            - win_size.width as i32
            - (20.0 * scale) as i32;
        let y = monitor_pos.y + (80.0 * scale) as i32;
        let _ = window.set_position(tauri::PhysicalPosition::new(x, y));
    }
}

#[cfg(target_os = "macos")]
#[tauri::command]
pub fn show_meeting_overlay(app: tauri::AppHandle) -> Result<(), String> {
    let overlay = app
        .get_webview_window("meeting-overlay")
        .ok_or("no meeting-overlay window")?;
    overlay.set_always_on_top(true).map_err(|e| e.to_string())?;
    overlay
        .set_visible_on_all_workspaces(true)
        .map_err(|e| e.to_string())?;
    overlay
        .set_ignore_cursor_events(false)
        .map_err(|e| e.to_string())?;
    position_overlay_top_right(&overlay);
    overlay.show().map_err(|e| e.to_string())?;
    OVERLAY_VISIBLE.store(true, Ordering::Relaxed);
    app.emit("meeting-overlay-visibility", true)
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(target_os = "macos")]
#[tauri::command]
pub fn hide_meeting_overlay(app: tauri::AppHandle) -> Result<(), String> {
    if let Some(overlay) = app.get_webview_window("meeting-overlay") {
        overlay.hide().map_err(|e| e.to_string())?;
    }
    OVERLAY_VISIBLE.store(false, Ordering::Relaxed);
    app.emit("meeting-overlay-visibility", false)
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(target_os = "macos")]
#[tauri::command]
pub fn toggle_meeting_overlay_click_through(
    app: tauri::AppHandle,
    click_through: bool,
) -> Result<(), String> {
    let overlay = app
        .get_webview_window("meeting-overlay")
        .ok_or("no meeting-overlay window")?;
    overlay
        .set_ignore_cursor_events(click_through)
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(target_os = "macos")]
#[tauri::command]
pub fn move_meeting_overlay(app: tauri::AppHandle, dx: i32, dy: i32) -> Result<(), String> {
    let overlay = app
        .get_webview_window("meeting-overlay")
        .ok_or("no meeting-overlay window")?;
    let current = overlay.outer_position().map_err(|e| e.to_string())?;
    let new_x = current.x + dx;
    let new_y = current.y + dy;
    overlay
        .set_position(tauri::PhysicalPosition::new(new_x, new_y))
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(not(target_os = "macos"))]
#[tauri::command]
pub fn show_meeting_overlay(_: tauri::AppHandle) -> Result<(), String> {
    Err("Meeting overlay is only available on macOS.".into())
}

#[cfg(not(target_os = "macos"))]
#[tauri::command]
pub fn hide_meeting_overlay(_: tauri::AppHandle) -> Result<(), String> {
    Err("Meeting overlay is only available on macOS.".into())
}

#[cfg(not(target_os = "macos"))]
#[tauri::command]
pub fn toggle_meeting_overlay_click_through(_: tauri::AppHandle, _: bool) -> Result<(), String> {
    Err("Meeting overlay is only available on macOS.".into())
}

#[cfg(not(target_os = "macos"))]
#[tauri::command]
pub fn move_meeting_overlay(_: tauri::AppHandle, _: i32, _: i32) -> Result<(), String> {
    Err("Meeting overlay is only available on macOS.".into())
}
