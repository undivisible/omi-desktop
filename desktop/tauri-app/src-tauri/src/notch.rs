//! Notch window management for the floating control bar.
//! Extracted from lib.rs for legibility. Self-contained — no AppState deps.

#[cfg(target_os = "macos")]
use tauri::Manager;

#[cfg(target_os = "macos")]
const NOTCH_WINDOW_LEVEL: i64 = 27;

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
fn compose_notch_logical() -> (f64, f64) {
    (480.0, 82.0)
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
fn raise_notch_above_menu_bar(notch_window: &tauri::WebviewWindow) -> Result<(), String> {
    let raw_window = notch_window
        .ns_window()
        .map_err(|error| error.to_string())?;
    if raw_window.is_null() {
        return Err("notch window is unavailable".into());
    }
    // SAFETY: Tauri returns the live NSWindow pointer for this WebviewWindow, and setLevel: takes NSInteger.
    unsafe {
        let _: () = objc2::msg_send![raw_window.cast::<objc2::runtime::AnyObject>(), setLevel: NOTCH_WINDOW_LEVEL];
    }
    Ok(())
}

#[cfg(target_os = "macos")]
#[tauri::command]
pub fn enable_notch_mode(app: tauri::AppHandle) -> Result<(), String> {
    let main = app.get_webview_window("main");
    let notch = app.get_webview_window("notch").ok_or("no notch window")?;
    set_notch_expanded(app.clone(), false)?;
    notch.set_always_on_top(true).map_err(|e| e.to_string())?;
    raise_notch_above_menu_bar(&notch)?;
    notch
        .set_ignore_cursor_events(false)
        .map_err(|e| e.to_string())?;
    notch
        .set_visible_on_all_workspaces(true)
        .map_err(|e| e.to_string())?;
    notch.show().map_err(|e| e.to_string())?;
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
pub fn set_notch_composing(app: tauri::AppHandle, composing: bool) -> Result<(), String> {
    let notch = app.get_webview_window("notch").ok_or("no notch window")?;
    let (w, h) = if composing {
        compose_notch_logical()
    } else {
        open_notch_logical()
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
pub fn set_notch_composing(_: tauri::AppHandle, _: bool) -> Result<(), String> {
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
    fn centers_notch_on_monitor_in_physical_pixels() {
        assert_eq!(super::top_center_x(0, 3024, 2.0, 640.0), 872);
        assert_eq!(super::top_center_x(-1920, 1920, 1.0, 200.0), -1060);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn sizes_the_compose_window_for_one_line_input() {
        assert_eq!(super::compose_notch_logical(), (480.0, 82.0));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn keeps_the_notch_above_the_menu_bar() {
        assert_eq!(super::NOTCH_WINDOW_LEVEL, 27);
    }
}
