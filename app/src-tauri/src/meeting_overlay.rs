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
fn apply_stealth(window: &tauri::WebviewWindow) {
    use objc2::MainThreadMarker;
    use objc2_app_kit::{
        NSApplication, NSApplicationActivationPolicy, NSWindow, NSWindowCollectionBehavior,
        NSWindowSharingType,
    };

    let raw_window = match window.ns_window() {
        Ok(ptr) if !ptr.is_null() => ptr as usize,
        _ => return,
    };
    let app_handle = window.app_handle().clone();
    let _ = window.run_on_main_thread(move || {
        let Some(mtm) = MainThreadMarker::new() else {
            return;
        };
        // Content protection: make the window invisible to screen recording,
        // screen sharing, and other process captures.
        // SAFETY: raw_window is the live NSWindow pointer returned by Tauri for this WebviewWindow,
        // and this closure runs on the main thread. The WebviewWindow handle passed into
        // apply_stealth keeps the underlying NSWindow alive for the duration of this call.
        let ns_window = unsafe { &*(raw_window as *mut NSWindow) };
        ns_window.setSharingType(NSWindowSharingType::None);
        // Hide from Mission Control and Spaces switching while still joining the
        // active space. Notably we do NOT set MoveToActiveSpace so the overlay
        // never pops into a newly activated space on its own.
        ns_window.setCollectionBehavior(
            NSWindowCollectionBehavior::CanJoinAllSpaces
                | NSWindowCollectionBehavior::FullScreenAuxiliary,
        );
        // Hide the app from the Dock while the overlay is active.
        let app = NSApplication::sharedApplication(mtm);
        app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
        let _ = app_handle.emit("meeting-overlay-stealth", true);
    });
}

#[cfg(target_os = "macos")]
fn restore_dock(window: &tauri::WebviewWindow) {
    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy};

    let app_handle = window.app_handle().clone();
    let _ = window.run_on_main_thread(move || {
        let Some(mtm) = MainThreadMarker::new() else {
            return;
        };
        let app = NSApplication::sharedApplication(mtm);
        app.setActivationPolicy(NSApplicationActivationPolicy::Regular);
        let _ = app_handle.emit("meeting-overlay-stealth", false);
    });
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
    apply_stealth(&overlay);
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
        restore_dock(&overlay);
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

#[cfg(target_os = "macos")]
#[tauri::command]
pub fn move_meeting_overlay_to_preset(app: tauri::AppHandle, preset: String) -> Result<(), String> {
    let overlay = app
        .get_webview_window("meeting-overlay")
        .ok_or("no meeting-overlay window")?;
    let Some(monitor) = overlay.current_monitor().ok().flatten() else {
        return Err("no monitor available".into());
    };
    let monitor_pos = monitor.position();
    let monitor_size = monitor.size();
    let win_size = overlay
        .outer_size()
        .ok()
        .unwrap_or(tauri::PhysicalSize::new(360, 480));
    let scale = monitor.scale_factor();
    let margin = (20.0 * scale) as i32;
    let top_y = monitor_pos.y + (80.0 * scale) as i32;
    let bottom_y = monitor_pos.y + monitor_size.height as i32 - win_size.height as i32 - margin;
    let right_x = monitor_pos.x + monitor_size.width as i32 - win_size.width as i32 - margin;
    let left_x = monitor_pos.x + margin;
    let (x, y) = match preset.as_str() {
        "top-left" => (left_x, top_y),
        "bottom-right" => (right_x, bottom_y),
        "bottom-left" => (left_x, bottom_y),
        _ => (right_x, top_y),
    };
    overlay
        .set_position(tauri::PhysicalPosition::new(x, y))
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(target_os = "macos")]
#[tauri::command]
pub fn emergency_erase(app: tauri::AppHandle, quit: Option<bool>) -> Result<(), String> {
    // Hide the overlay first so sensitive content leaves the screen instantly.
    if let Some(overlay) = app.get_webview_window("meeting-overlay") {
        let _ = overlay.hide();
        restore_dock(&overlay);
    }
    OVERLAY_VISIBLE.store(false, Ordering::Relaxed);
    let _ = app.emit("meeting-overlay-visibility", false);
    let _ = app.emit("clear-sensitive-data", ());
    // Close any active meeting session and wipe buffered transcript/audio.
    crate::meeting::stop();
    crate::stt::stop_streaming();
    crate::stt::clear_transcript();
    crate::capture::stop_capture();
    if quit.unwrap_or(false) {
        app.exit(0);
    }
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

#[cfg(not(target_os = "macos"))]
#[tauri::command]
pub fn move_meeting_overlay_to_preset(_: tauri::AppHandle, _: String) -> Result<(), String> {
    Err("Meeting overlay is only available on macOS.".into())
}

#[cfg(not(target_os = "macos"))]
#[tauri::command]
pub fn emergency_erase(app: tauri::AppHandle, quit: Option<bool>) -> Result<(), String> {
    crate::meeting::stop();
    crate::stt::stop_streaming();
    crate::stt::clear_transcript();
    crate::capture::stop_capture();
    let _ = app.emit("clear-sensitive-data", ());
    if quit.unwrap_or(false) {
        app.exit(0);
    }
    Ok(())
}
