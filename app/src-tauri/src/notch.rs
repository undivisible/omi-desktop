//! Notch window management for the floating control bar.
//! Extracted from lib.rs for legibility. Self-contained — no AppState deps.

#[cfg(target_os = "macos")]
use objc2::MainThreadMarker;
#[cfg(target_os = "macos")]
use objc2_app_kit::{
    NSBackingStoreType, NSColor, NSPanel, NSScreen, NSWindow, NSWindowCollectionBehavior,
    NSWindowLevel, NSWindowStyleMask,
};
#[cfg(target_os = "macos")]
use objc2_foundation::{NSPoint, NSRect, NSSize};
#[cfg(target_os = "macos")]
use std::sync::{
    atomic::{AtomicBool, Ordering},
    OnceLock,
};
#[cfg(target_os = "macos")]
use tauri::{Emitter, Manager};

#[cfg(target_os = "macos")]
const NOTCH_WINDOW_LEVEL: NSWindowLevel = 27;

#[cfg(target_os = "macos")]
static NOTCH_PANEL: OnceLock<usize> = OnceLock::new();

#[cfg(target_os = "macos")]
static NOTCH_MODE_ENABLED: AtomicBool = AtomicBool::new(false);

#[cfg(target_os = "macos")]
pub fn notch_mode_enabled() -> bool {
    NOTCH_MODE_ENABLED.load(Ordering::Relaxed)
}

#[cfg(not(target_os = "macos"))]
pub fn notch_mode_enabled() -> bool {
    false
}

#[cfg(target_os = "macos")]
fn open_notch_logical() -> (f64, f64) {
    (640.0, 190.0)
}

#[cfg(target_os = "macos")]
fn closed_notch_for_screen(screen: &NSScreen) -> (f64, f64) {
    // Match boring.notch sizing: use the real hardware notch when present,
    // otherwise sit under the menu bar as a floating pill.
    let frame = screen.frame();
    let visible = screen.visibleFrame();
    let menu_bar = (frame.size.height - visible.size.height).max(0.0);
    let safe_top = screen.safeAreaInsets().top;
    let left = screen.auxiliaryTopLeftArea();
    let right = screen.auxiliaryTopRightArea();

    let mut width = 185.0_f64;
    if left.size.width > 0.0 && right.size.width > 0.0 {
        width = (frame.size.width - left.size.width - right.size.width + 4.0).max(160.0);
    }

    let height = if safe_top > 0.0 {
        safe_top.max(menu_bar).max(32.0)
    } else {
        menu_bar.clamp(28.0, 40.0)
    };
    (width, height)
}

#[cfg(target_os = "macos")]
fn closed_notch_logical() -> (f64, f64) {
    if let Some(mtm) = MainThreadMarker::new() {
        if let Some(screen) = NSScreen::mainScreen(mtm) {
            return closed_notch_for_screen(&screen);
        }
    }
    (185.0, 32.0)
}

#[cfg(target_os = "macos")]
fn top_center_x(monitor_x: i32, monitor_width: u32, scale: f64, logical_w: f64) -> i32 {
    monitor_x + ((monitor_width as f64 - logical_w * scale) / 2.0) as i32
}

#[cfg(target_os = "macos")]
fn position_notch_top_center(notch_window: &tauri::WebviewWindow, logical_w: f64, _logical_h: f64) {
    if NOTCH_PANEL.get().is_some() {
        let _ = raise_notch_above_menu_bar(notch_window);
        return;
    }
    if let Some(monitor) = notch_window.current_monitor().ok().flatten() {
        let scale = monitor.scale_factor().max(1.0);
        let x = top_center_x(monitor.position().x, monitor.size().width, scale, logical_w);
        let _ = notch_window.set_position(tauri::PhysicalPosition::new(x, monitor.position().y));
    } else {
        let _ = notch_window.set_position(tauri::PhysicalPosition::new(0, 0));
    }
    let _ = raise_notch_above_menu_bar(notch_window);
}

#[cfg(target_os = "macos")]
fn panel_frame(screen_frame: NSRect, width: f64, height: f64) -> NSRect {
    NSRect::new(
        NSPoint::new(
            screen_frame.origin.x + (screen_frame.size.width - width) / 2.0,
            screen_frame.origin.y + screen_frame.size.height - height,
        ),
        NSSize::new(width, height),
    )
}

#[cfg(target_os = "macos")]
fn resize_notch_panel(
    notch_window: &tauri::WebviewWindow,
    width: f64,
    height: f64,
) -> Result<(), String> {
    let raw_panel = NOTCH_PANEL.get().copied().ok_or("no notch panel")?;
    notch_window
        .run_on_main_thread(move || {
            let Some(mtm) = MainThreadMarker::new() else {
                return;
            };
            // SAFETY: raw_panel is the live NSPanel pointer stored by install_notch_panel, and this closure runs on the main thread.
            // The panel is kept alive for the lifetime of the notch window and is only released when the app exits,
            // so there is no window where the pointer could be dangling between scheduling and execution.
            let panel = unsafe { &*(raw_panel as *mut NSPanel) };
            panel.setIgnoresMouseEvents(false);
            panel.setAcceptsMouseMovedEvents(true);
            if let Some(screen) = panel.screen().or_else(|| NSScreen::mainScreen(mtm)) {
                let (w, h) = if width <= 0.0 || height <= 0.0 {
                    closed_notch_for_screen(&screen)
                } else {
                    (width, height)
                };
                panel.setFrame_display(panel_frame(screen.frame(), w, h), true);
            }
            panel.orderFrontRegardless();
        })
        .map_err(|error| error.to_string())
}

#[cfg(target_os = "macos")]
fn show_notch_panel(notch_window: &tauri::WebviewWindow) -> Result<(), String> {
    // Pass zeros so the panel measures itself against the active screen.
    resize_notch_panel(notch_window, 0.0, 0.0)?;
    raise_notch_above_menu_bar(notch_window)
}

#[cfg(target_os = "macos")]
fn hide_notch_panel(notch_window: &tauri::WebviewWindow) -> Result<(), String> {
    if let Some(raw_panel) = NOTCH_PANEL.get().copied() {
        notch_window
            .run_on_main_thread(move || {
                // SAFETY: raw_panel is the live NSPanel pointer stored by install_notch_panel, and this closure runs on the main thread.
                // The panel lifetime is tied to the app, not the window, so it remains valid when this closure executes.
                let panel = unsafe { &*(raw_panel as *mut NSPanel) };
                panel.orderOut(None);
            })
            .map_err(|error| error.to_string())?;
    }
    notch_window.hide().ok();
    Ok(())
}

#[cfg(target_os = "macos")]
fn install_notch_panel(notch_window: &tauri::WebviewWindow) -> Result<(), String> {
    if NOTCH_PANEL.get().is_some() {
        return Ok(());
    }
    let raw_window = notch_window
        .ns_window()
        .map_err(|error| error.to_string())?;
    if raw_window.is_null() {
        return Err("notch window is unavailable".into());
    }
    let raw_window = raw_window as usize;
    notch_window
        .run_on_main_thread(move || {
            let Some(mtm) = MainThreadMarker::new() else {
                return;
            };
            // SAFETY: raw_window is the live NSWindow pointer returned by Tauri for this WebviewWindow,
            // and this closure runs on the main thread. The window is held by the WebviewWindow handle
            // passed into install_notch_panel, which keeps it alive for the duration of this call.
            let window = unsafe { &*(raw_window as *mut NSWindow) };
            let Some(content_view) = window.contentView() else {
                return;
            };
            let panel = NSPanel::initWithContentRect_styleMask_backing_defer(
                mtm.alloc(),
                window.frame(),
                NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel,
                NSBackingStoreType::Buffered,
                false,
            );
            panel.setFloatingPanel(true);
            // Allow text fields to take keyboard focus without fully activating the app.
            // setBecomesKeyOnlyIfNeeded(true) does not reliably give WKWebView inputs
            // keyboard focus. Setting false lets the panel become key on click so the
            // webview input receives keystrokes while NonactivatingPanel keeps the app
            // from stealing focus from the active app.
            panel.setBecomesKeyOnlyIfNeeded(false);
            panel.setWorksWhenModal(true);
            panel.setMovable(false);
            panel.setHasShadow(false);
            panel.setOpaque(false);
            panel.setIgnoresMouseEvents(false);
            panel.setAcceptsMouseMovedEvents(true);
            let background = NSColor::clearColor();
            panel.setBackgroundColor(Some(&background));
            panel.setLevel(NOTCH_WINDOW_LEVEL);
            panel.setCollectionBehavior(
                NSWindowCollectionBehavior::CanJoinAllSpaces
                    | NSWindowCollectionBehavior::Stationary
                    | NSWindowCollectionBehavior::IgnoresCycle
                    | NSWindowCollectionBehavior::FullScreenAuxiliary,
            );
            panel.setContentView(Some(&content_view));
            window.setContentView(None);
            window.orderOut(None);
            if let Some(screen) = panel.screen().or_else(|| NSScreen::mainScreen(mtm)) {
                let (w, h) = closed_notch_for_screen(&screen);
                panel.setFrame_display(panel_frame(screen.frame(), w, h), true);
            }
            panel.orderFrontRegardless();
            let _ = NOTCH_PANEL.set(objc2::rc::Retained::into_raw(panel) as usize);
        })
        .map_err(|error| error.to_string())?;
    // run_on_main_thread can schedule async; wait briefly for the panel handoff.
    for _ in 0..20 {
        if NOTCH_PANEL.get().is_some() {
            return Ok(());
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    NOTCH_PANEL
        .get()
        .map(|_| ())
        .ok_or_else(|| "notch panel could not be created".into())
}

#[cfg(target_os = "macos")]
fn raise_notch_above_menu_bar(notch_window: &tauri::WebviewWindow) -> Result<(), String> {
    if let Some(raw_panel) = NOTCH_PANEL.get().copied() {
        return notch_window
            .run_on_main_thread(move || {
                let Some(mtm) = MainThreadMarker::new() else {
                    return;
                };
                // SAFETY: raw_panel is the live NSPanel pointer stored by install_notch_panel, and this closure runs on the main thread.
                // The panel is app-lifetime and cannot be freed before this closure executes.
                let panel = unsafe { &*(raw_panel as *mut NSPanel) };
                panel.setLevel(NOTCH_WINDOW_LEVEL);
                panel.setMovable(false);
                panel.setIgnoresMouseEvents(false);
                panel.setAcceptsMouseMovedEvents(true);
                panel.orderFrontRegardless();
                if let Some(screen) = panel.screen().or_else(|| NSScreen::mainScreen(mtm)) {
                    let frame = screen.frame();
                    let panel_frame = panel.frame();
                    panel.setFrameTopLeftPoint(NSPoint::new(
                        frame.origin.x + (frame.size.width - panel_frame.size.width) / 2.0,
                        frame.origin.y + frame.size.height,
                    ));
                }
            })
            .map_err(|error| error.to_string());
    }
    let raw_window = notch_window
        .ns_window()
        .map_err(|error| error.to_string())?;
    if raw_window.is_null() {
        return Err("notch window is unavailable".into());
    }
    let raw_window = raw_window as usize;
    notch_window
        .run_on_main_thread(move || {
            // SAFETY: Tauri returns the live NSWindow pointer for this WebviewWindow, and setLevel: takes NSInteger.
            let window = unsafe { &*(raw_window as *mut NSWindow) };
            window.setLevel(NOTCH_WINDOW_LEVEL);
            window.setMovable(false);
            window.setCollectionBehavior(
                NSWindowCollectionBehavior::CanJoinAllSpaces
                    | NSWindowCollectionBehavior::Stationary
                    | NSWindowCollectionBehavior::IgnoresCycle
                    | NSWindowCollectionBehavior::FullScreenAuxiliary,
            );
            if let Some(screen) = window.screen() {
                let frame = screen.frame();
                let window_frame = window.frame();
                window.setFrameTopLeftPoint(NSPoint::new(
                    frame.origin.x + (frame.size.width - window_frame.size.width) / 2.0,
                    frame.origin.y + frame.size.height,
                ));
            }
        })
        .map_err(|error| error.to_string())
}

#[cfg(target_os = "macos")]
#[tauri::command]
pub fn enable_notch_mode(app: tauri::AppHandle) -> Result<(), String> {
    let notch = app.get_webview_window("notch").ok_or("no notch window")?;
    install_notch_panel(&notch)?;
    notch
        .set_ignore_cursor_events(false)
        .map_err(|e| e.to_string())?;
    // Always re-show after enable — panel can be orderOut'd after disable.
    if NOTCH_PANEL.get().is_some() {
        show_notch_panel(&notch)?;
    } else {
        notch.set_always_on_top(true).map_err(|e| e.to_string())?;
        notch
            .set_visible_on_all_workspaces(true)
            .map_err(|e| e.to_string())?;
        set_notch_expanded(app.clone(), false)?;
        notch.show().map_err(|e| e.to_string())?;
        raise_notch_above_menu_bar(&notch)?;
    }
    // Second raise after a beat so re-enable isn't lost to focus races.
    let app_handle = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_millis(30)).await;
        if let Some(notch) = app_handle.get_webview_window("notch") {
            let _ = show_notch_panel(&notch);
        }
    });
    NOTCH_MODE_ENABLED.store(true, Ordering::Relaxed);
    app.emit("notch-mode-changed", true)
        .map_err(|error| error.to_string())?;
    Ok(())
}

#[cfg(target_os = "macos")]
#[tauri::command]
pub fn set_notch_expanded(app: tauri::AppHandle, expanded: bool) -> Result<(), String> {
    let notch = app.get_webview_window("notch").ok_or("no notch window")?;
    if expanded {
        let (w, h) = open_notch_logical();
        if NOTCH_PANEL.get().is_some() {
            resize_notch_panel(&notch, w, h)?;
        } else {
            notch
                .set_size(tauri::Size::Logical(tauri::LogicalSize::new(w, h)))
                .map_err(|e| e.to_string())?;
            position_notch_top_center(&notch, w, h);
        }
    } else if NOTCH_PANEL.get().is_some() {
        // Re-measure against the active display on every collapse.
        show_notch_panel(&notch)?;
    } else {
        let (w, h) = closed_notch_logical();
        notch
            .set_size(tauri::Size::Logical(tauri::LogicalSize::new(w, h)))
            .map_err(|e| e.to_string())?;
        position_notch_top_center(&notch, w, h);
    }
    Ok(())
}

#[cfg(target_os = "macos")]
#[tauri::command]
pub fn set_notch_composing(app: tauri::AppHandle, composing: bool) -> Result<(), String> {
    // Keep the open panel size stable while typing — composing must not
    // change the window chrome or visual layout (boring.notch style).
    let _ = composing;
    set_notch_expanded(app, true)
}

#[cfg(target_os = "macos")]
#[tauri::command]
pub fn disable_notch_mode(app: tauri::AppHandle) -> Result<(), String> {
    if let Some(notch) = app.get_webview_window("notch") {
        hide_notch_panel(&notch)?;
    }
    NOTCH_MODE_ENABLED.store(false, Ordering::Relaxed);
    app.emit("notch-mode-changed", false)
        .map_err(|error| error.to_string())?;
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
    fn sizes_the_expanded_window_for_the_notch_layout() {
        assert_eq!(super::open_notch_logical(), (640.0, 190.0));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn sizes_the_collapsed_window_with_hardware_aware_defaults() {
        let (width, height) = super::closed_notch_logical();
        assert!(width >= 160.0);
        assert!(height >= 28.0);
        assert!(height <= 64.0);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn resizes_the_native_panel_frame_when_collapsing() {
        let frame = super::panel_frame(
            objc2_foundation::NSRect::new(
                objc2_foundation::NSPoint::new(0.0, 0.0),
                objc2_foundation::NSSize::new(1512.0, 982.0),
            ),
            185.0,
            32.0,
        );
        assert_eq!(frame.origin, objc2_foundation::NSPoint::new(663.5, 950.0));
        assert_eq!(frame.size, objc2_foundation::NSSize::new(185.0, 32.0));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn keeps_the_notch_above_the_menu_bar() {
        assert_eq!(super::NOTCH_WINDOW_LEVEL, 27);
    }
}
