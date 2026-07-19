use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PermissionStatus {
    pub microphone: bool,
    pub screen: bool,
    pub accessibility: bool,
    pub files: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppShortcut {
    /// Absolute path to the .app bundle (or executable) to drag into Settings.
    pub path: String,
    pub name: String,
    pub exists: bool,
}

fn home() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/"))
}

fn bundle_id() -> String {
    std::env::var("TAURI_BUNDLE_IDENTIFIER")
        .or_else(|_| std::env::var("CFBUNDLEIDENTIFIER"))
        .unwrap_or_else(|_| "com.testingapp.tauri".into())
}

fn sql_string_literal(value: &str) -> String {
    value.replace('\'', "''")
}

fn tcc_service_allowed(service: &str) -> Option<bool> {
    let db = home().join("Library/Application Support/com.apple.TCC/TCC.db");
    if !db.exists() {
        return None;
    }
    let bundle = sql_string_literal(&bundle_id());
    let service = sql_string_literal(service);
    let sql = format!(
        "SELECT auth_value FROM access WHERE service='{service}' AND (client LIKE '%{bundle}%' OR client LIKE '%Omi%' OR client LIKE '%tauri-app%') ORDER BY last_modified DESC LIMIT 1;"
    );
    let out = Command::new("sqlite3").arg(db).arg(sql).output().ok()?;
    if !out.status.success() {
        return None;
    }
    let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if s.is_empty() {
        return Some(false);
    }
    Some(is_auth_value_allowed(&s))
}

fn is_auth_value_allowed(value: &str) -> bool {
    value == "2"
}

fn run_swift(source: &str) -> Result<String, String> {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let path = std::env::temp_dir().join(format!("omi-perm-{stamp}.swift"));
    std::fs::write(&path, source).map_err(|e| e.to_string())?;
    let out = Command::new("swift")
        .arg(&path)
        .output()
        .map_err(|e| e.to_string())?;
    let _ = std::fs::remove_file(&path);
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn accessibility_trusted() -> bool {
    if let Ok(v) = run_swift(
        r#"import ApplicationServices
print(AXIsProcessTrusted() ? "1" : "0")
"#,
    ) {
        if v == "1" {
            return true;
        }
        if v == "0" {
            return false;
        }
    }
    tcc_service_allowed("kTCCServiceAccessibility").unwrap_or(false)
}

fn microphone_allowed() -> bool {
    if let Ok(v) = run_swift(
        r#"import AVFoundation
let s = AVCaptureDevice.authorizationStatus(for: .audio)
print(s == .authorized ? "1" : "0")
"#,
    ) {
        return v == "1";
    }
    tcc_service_allowed("kTCCServiceMicrophone").unwrap_or(false)
}

fn screen_allowed() -> bool {
    // CGPreflightScreenCaptureAccess
    if let Ok(v) = run_swift(
        r#"import CoreGraphics
print(CGPreflightScreenCaptureAccess() ? "1" : "0")
"#,
    ) {
        return v == "1";
    }
    tcc_service_allowed("kTCCServiceScreenCapture").unwrap_or(false)
}

fn files_readable() -> bool {
    let home = home();
    let probes = [
        home.join("Documents"),
        home.join("Desktop"),
        home.join("Downloads"),
        home.join("Library"),
    ];
    // FDA-ish: Library often blocked without Full Disk Access
    let ok = probes
        .iter()
        .filter(|p| std::fs::read_dir(p).is_ok())
        .count();
    ok >= 3
}

pub fn check_permissions() -> PermissionStatus {
    PermissionStatus {
        microphone: microphone_allowed(),
        screen: screen_allowed(),
        accessibility: accessibility_trusted(),
        files: files_readable(),
    }
}

pub fn open_permission_settings(kind: &str) -> Result<(), String> {
    let url = match kind {
        "microphone" => {
            "x-apple.systempreferences:com.apple.preference.security?Privacy_Microphone"
        }
        "screen" => "x-apple.systempreferences:com.apple.preference.security?Privacy_ScreenCapture",
        "accessibility" => {
            "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility"
        }
        "files" => "x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles",
        _ => return Err(format!("unknown permission {kind}")),
    };
    // Prefer modern System Settings URL when available
    let modern = match kind {
        "microphone" => Some("x-apple.systempreferences:com.apple.Settings.PrivacySecurity.extension?Privacy_Microphone"),
        "screen" => Some("x-apple.systempreferences:com.apple.Settings.PrivacySecurity.extension?Privacy_ScreenCapture"),
        "accessibility" => Some("x-apple.systempreferences:com.apple.Settings.PrivacySecurity.extension?Privacy_Accessibility"),
        "files" => Some("x-apple.systempreferences:com.apple.Settings.PrivacySecurity.extension?Privacy_AllFiles"),
        _ => None,
    };
    if let Some(m) = modern {
        let st = Command::new("open")
            .arg(m)
            .status()
            .map_err(|e| e.to_string())?;
        if st.success() {
            return Ok(());
        }
    }
    Command::new("open")
        .arg(url)
        .status()
        .map_err(|e| e.to_string())?;
    Ok(())
}

/// Trigger the real macOS permission prompt where possible, then open Settings as fallback.
pub fn request_permission(kind: &str) -> Result<PermissionStatus, String> {
    match kind {
        "microphone" => {
            let _ = run_swift(
                r#"import AVFoundation
import Foundation
let sem = DispatchSemaphore(value: 0)
AVCaptureDevice.requestAccess(for: .audio) { _ in sem.signal() }
_ = sem.wait(timeout: .now() + 15)
print(AVCaptureDevice.authorizationStatus(for: .audio) == .authorized ? "1" : "0")
"#,
            );
            if !microphone_allowed() {
                let _ = open_permission_settings("microphone");
            }
        }
        "screen" => {
            let _ = run_swift(
                r#"import CoreGraphics
_ = CGRequestScreenCaptureAccess()
print(CGPreflightScreenCaptureAccess() ? "1" : "0")
"#,
            );
            if !screen_allowed() {
                let _ = open_permission_settings("screen");
            }
        }
        "accessibility" => {
            let _ = run_swift(
                r#"import ApplicationServices
import Foundation
let opts = [kAXTrustedCheckOptionPrompt.takeUnretainedValue() as String: true] as CFDictionary
_ = AXIsProcessTrustedWithOptions(opts)
print(AXIsProcessTrusted() ? "1" : "0")
"#,
            );
            if !accessibility_trusted() {
                let _ = open_permission_settings("accessibility");
            }
        }
        "files" => {
            // Full Disk Access cannot be prompted — open Settings + reveal app for drag.
            let _ = open_permission_settings("files");
            let _ = reveal_app_for_settings();
        }
        _ => return Err(format!("unknown permission {kind}")),
    }
    Ok(check_permissions())
}

fn find_app_bundle() -> PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        // .../Foo.app/Contents/MacOS/foo → Foo.app
        let mut p = exe.clone();
        for _ in 0..3 {
            if p.extension().and_then(|e| e.to_str()) == Some("app") {
                return p;
            }
            if let Some(parent) = p.parent() {
                p = parent.to_path_buf();
            } else {
                break;
            }
        }
        // dev binary: still reveal the binary
        return exe;
    }
    PathBuf::from("/Applications/Omi Desktop.app")
}

pub fn app_shortcut() -> AppShortcut {
    let path = find_app_bundle();
    let name = path
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "Omi".into());
    AppShortcut {
        exists: path.exists(),
        path: path.to_string_lossy().into_owned(),
        name,
    }
}

pub fn reveal_app_for_settings() -> Result<AppShortcut, String> {
    let sc = app_shortcut();
    if sc.exists {
        // Reveal in Finder so user can drag into Privacy list
        Command::new("open")
            .args(["-R", &sc.path])
            .status()
            .map_err(|e| e.to_string())?;
    }
    Ok(sc)
}

/// Reveal the app in Finder and open Privacy settings so the user can drag it in.
pub fn create_settings_drag_alias() -> Result<AppShortcut, String> {
    let sc = reveal_app_for_settings()?;
    let _ = open_permission_settings("files");
    // Also stage a Desktop symlink when possible (easier drag target).
    if sc.exists {
        let desktop = home().join("Desktop");
        let alias_name = format!("{} — drag into Settings", sc.name.trim_end_matches(".app"));
        let link = desktop.join(&alias_name);
        let _ = std::fs::remove_file(&link);
        #[cfg(unix)]
        {
            use std::os::unix::fs::symlink;
            let _ = symlink(&sc.path, &link);
            if link.exists() {
                let _ = Command::new("open")
                    .args(["-R", &link.to_string_lossy()])
                    .status();
                return Ok(AppShortcut {
                    path: link.to_string_lossy().into_owned(),
                    name: alias_name,
                    exists: true,
                });
            }
        }
    }
    Ok(sc)
}

#[cfg(test)]
mod tests {
    use super::is_auth_value_allowed;

    #[test]
    fn only_tcc_auth_value_allowed_is_allowed() {
        assert!(is_auth_value_allowed("2"));
        assert!(!is_auth_value_allowed("1"));
        assert!(!is_auth_value_allowed("3"));
        assert!(!is_auth_value_allowed("0"));
        assert!(!is_auth_value_allowed(""));
    }
}
