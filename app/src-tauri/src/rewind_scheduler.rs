use serde::Deserialize;
use std::fs;
use std::path::PathBuf;
use std::sync::{mpsc, LazyLock, Mutex};
use std::thread;
use std::time::Duration;

const IDLE_INTERVAL: Duration = Duration::from_secs(30);
const DEFAULT_EXCLUDED_APPS: &[&str] = &[
    "omi computer",
    "omi beta",
    "omi",
    "omi dev",
    "passwords",
    "1password",
    "1password 7",
    "bitwarden",
    "lastpass",
    "dashlane",
    "keeper",
    "enpass",
    "keepassxc",
    "keychain access",
];

static STOP: LazyLock<Mutex<Option<mpsc::Sender<()>>>> = LazyLock::new(|| Mutex::new(None));

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Settings {
    capture_enabled: bool,
    rewind_capture_interval: Option<f64>,
    rewind_retention_days: Option<u32>,
    retention_days: Option<u32>,
    rewind_excluded_apps: Option<String>,
    excluded_apps: Option<Vec<String>>,
}

#[derive(Debug, PartialEq, Eq)]
enum ScheduleDecision {
    Capture {
        interval: Duration,
        retention_days: u32,
    },
    Wait,
}

fn capture_interval(settings: &Settings) -> Duration {
    Duration::from_secs_f64(
        settings
            .rewind_capture_interval
            .unwrap_or(3.0)
            .clamp(0.5, 60.0),
    )
}

fn decide(settings: &Settings, screen_permission: bool) -> ScheduleDecision {
    if !settings.capture_enabled || !screen_permission {
        return ScheduleDecision::Wait;
    }
    ScheduleDecision::Capture {
        interval: capture_interval(settings),
        retention_days: settings
            .rewind_retention_days
            .or(settings.retention_days)
            .unwrap_or(30),
    }
}

fn read_settings(path: &PathBuf) -> Settings {
    fs::read_to_string(path)
        .ok()
        .and_then(|contents| serde_json::from_str(&contents).ok())
        .unwrap_or_default()
}

fn excluded_apps(settings: &Settings) -> Vec<String> {
    DEFAULT_EXCLUDED_APPS
        .iter()
        .copied()
        .chain(
            settings
                .rewind_excluded_apps
                .iter()
                .flat_map(|value| value.split(','))
                .chain(settings.excluded_apps.iter().flatten().map(String::as_str)),
        )
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_ascii_lowercase)
        .collect()
}

pub(crate) struct FrontmostApp {
    pub(crate) name: String,
    pub(crate) bundle_id: String,
    pub(crate) window_title: Option<String>,
}

fn parse_frontmost_app(output: &str) -> Option<FrontmostApp> {
    let mut values = output.lines().map(str::trim);
    let name = values.next()?.to_string();
    let bundle_id = values.next()?.to_string();
    let window_title = values
        .next()
        .filter(|title| !title.is_empty())
        .map(str::to_string);
    Some(FrontmostApp {
        name,
        bundle_id,
        window_title,
    })
}

#[cfg(target_os = "macos")]
pub(crate) fn frontmost_app() -> Option<FrontmostApp> {
    let script = "tell application \"System Events\"\nset frontmostProcess to first application process whose frontmost is true\nset appName to name of frontmostProcess as text\nset bundleIdentifier to bundle identifier of frontmostProcess as text\ntry\nset title to name of front window of frontmostProcess as text\non error\nset title to \"\"\nend try\nreturn appName & linefeed & bundleIdentifier & linefeed & title\nend tell";
    let output = std::process::Command::new("/usr/bin/osascript")
        .args(["-e", script])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    parse_frontmost_app(&String::from_utf8(output.stdout).ok()?)
}

#[cfg(target_os = "linux")]
pub(crate) fn frontmost_app() -> Option<FrontmostApp> {
    let output = std::process::Command::new("xdotool")
        .args(["getactivewindow", "getwindowname"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8(output.stdout).ok()?;
    let title = text.trim();
    if title.is_empty() {
        return None;
    }
    Some(FrontmostApp {
        name: title.split(" - ").next_back().unwrap_or(title).to_string(),
        bundle_id: String::new(),
        window_title: Some(title.to_string()),
    })
}

#[cfg(target_os = "windows")]
pub(crate) fn frontmost_app() -> Option<FrontmostApp> {
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;
    extern "system" {
        fn GetForegroundWindow() -> isize;
        fn GetWindowTextW(hwnd: isize, lp_string: *mut u16, n_max_count: i32) -> i32;
    }
    // SAFETY: GetForegroundWindow returns a valid window handle or 0; GetWindowTextW writes at most
    // buf.len() u16s into the provided stack buffer.
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd == 0 {
            return None;
        }
        let mut buf = [0u16; 512];
        let len = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
        if len <= 0 {
            return None;
        }
        let title = OsString::from_wide(&buf[..len as usize])
            .to_string_lossy()
            .to_string();
        Some(FrontmostApp {
            name: title.split(" - ").next_back().unwrap_or(&title).to_string(),
            bundle_id: String::new(),
            window_title: Some(title),
        })
    }
}

fn is_excluded(exclusions: &[String], app: &FrontmostApp) -> bool {
    exclusions.iter().any(|excluded| {
        excluded == &app.name.to_ascii_lowercase()
            || excluded == &app.bundle_id.to_ascii_lowercase()
    })
}

pub(crate) fn is_default_excluded(app: &FrontmostApp) -> bool {
    DEFAULT_EXCLUDED_APPS.iter().any(|excluded| {
        *excluded == app.name.to_ascii_lowercase()
            || *excluded == app.bundle_id.to_ascii_lowercase()
    })
}

pub fn start(settings_path: PathBuf) -> Result<(), String> {
    let mut stop = STOP
        .lock()
        .map_err(|_| "Rewind scheduler state is unavailable".to_string())?;
    if stop.is_some() {
        return Ok(());
    }
    let (sender, receiver) = mpsc::channel();
    let handle = thread::Builder::new()
        .name("omi-rewind-capture".into())
        .spawn(move || loop {
            let settings = read_settings(&settings_path);
            let delay = match decide(&settings, crate::capture::check_screen_permission()) {
                ScheduleDecision::Capture {
                    interval,
                    retention_days,
                } => {
                    let exclusions = excluded_apps(&settings);
                    let app = frontmost_app();
                    if app
                        .as_ref()
                        .is_some_and(|app| is_excluded(&exclusions, app))
                    {
                        interval
                    } else {
                        match crate::rewind_capture::capture_rewind_frame(
                            app.as_ref().map(|app| app.name.clone()),
                            app.as_ref().map(|app| app.bundle_id.clone()),
                            app.as_ref().and_then(|app| app.window_title.clone()),
                            Some(retention_days),
                        ) {
                            Ok(_) => interval,
                            Err(_) => IDLE_INTERVAL,
                        }
                    }
                }
                ScheduleDecision::Wait => IDLE_INTERVAL,
            };
            if receiver.recv_timeout(delay).is_ok() {
                break;
            }
        })
        .map_err(|error| error.to_string());
    match handle {
        Ok(_) => {
            *stop = Some(sender);
            Ok(())
        }
        Err(error) => Err(error),
    }
}

#[cfg(test)]
mod tests {
    use super::{
        capture_interval, decide, excluded_apps, is_default_excluded, is_excluded,
        parse_frontmost_app, ScheduleDecision, Settings,
    };
    use std::time::Duration;

    #[test]
    fn waits_when_capture_is_disabled() {
        assert_eq!(decide(&Settings::default(), true), ScheduleDecision::Wait);
    }

    #[test]
    fn waits_without_screen_permission() {
        assert_eq!(
            decide(
                &Settings {
                    capture_enabled: true,
                    ..Settings::default()
                },
                false,
            ),
            ScheduleDecision::Wait
        );
    }

    #[test]
    fn preserves_never_retention_and_prefers_rewind_setting() {
        assert_eq!(
            decide(
                &Settings {
                    capture_enabled: true,
                    rewind_retention_days: Some(0),
                    retention_days: Some(7),
                    ..Settings::default()
                },
                true,
            ),
            ScheduleDecision::Capture {
                interval: Duration::from_secs(3),
                retention_days: 0
            }
        );
    }

    #[test]
    fn uses_a_bounded_configured_capture_interval() {
        assert_eq!(
            capture_interval(&Settings {
                rewind_capture_interval: Some(0.1),
                ..Settings::default()
            }),
            Duration::from_millis(500)
        );
        assert_eq!(
            capture_interval(&Settings {
                rewind_capture_interval: Some(90.0),
                ..Settings::default()
            }),
            Duration::from_secs(60)
        );
    }

    #[test]
    fn excludes_frontmost_app_by_name_or_bundle_id() {
        let settings = Settings {
            rewind_excluded_apps: Some("com.apple.Safari, Slack".into()),
            excluded_apps: Some(vec!["Cursor".into()]),
            ..Settings::default()
        };
        let exclusions = excluded_apps(&settings);
        assert!(is_excluded(
            &exclusions,
            &parse_frontmost_app("Safari\ncom.apple.Safari\nInbox\n").unwrap()
        ));
        assert!(is_excluded(
            &exclusions,
            &parse_frontmost_app("Cursor\ncom.todesktop.230313mzl4w4u92\nOmi\n").unwrap()
        ));
    }

    #[test]
    fn excludes_default_sensitive_apps_and_omi() {
        let exclusions = excluded_apps(&Settings::default());
        assert!(is_excluded(
            &exclusions,
            &parse_frontmost_app("1Password\ncom.agilebits.onepassword7\n\n").unwrap()
        ));
        assert!(is_default_excluded(
            &parse_frontmost_app("1Password\ncom.agilebits.onepassword7\n\n").unwrap()
        ));
        assert!(is_excluded(
            &exclusions,
            &parse_frontmost_app("Omi Dev\ncom.omi.desktop-dev\n\n").unwrap()
        ));
    }

    #[test]
    fn captures_frontmost_window_metadata() {
        let app = parse_frontmost_app("Safari\ncom.apple.Safari\nRelease notes\n").unwrap();
        assert_eq!(app.window_title.as_deref(), Some("Release notes"));
    }
}
