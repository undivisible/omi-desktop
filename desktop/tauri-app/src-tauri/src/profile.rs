use serde::{Deserialize, Serialize};
use std::process::Command;

use crate::scan::ScanSnapshot;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct LocalProfile {
    pub username: String,
    pub full_name: String,
    pub preferred_languages: Vec<String>,
    pub display_names: Vec<String>,
    pub name_suggestions: Vec<String>,
    pub language_suggestions: Vec<String>,
    pub scan: Option<ScanSnapshot>,
}

fn run_swift(source: &str) -> Result<String, String> {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let path = std::env::temp_dir().join(format!("omi-profile-{stamp}.swift"));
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

fn username() -> String {
    std::env::var("USER")
        .or_else(|_| std::env::var("USERNAME"))
        .unwrap_or_default()
}

fn full_name() -> String {
    // id -F prints full name on macOS
    if let Ok(out) = Command::new("id").arg("-F").output() {
        if out.status.success() {
            let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if !s.is_empty() {
                return s;
            }
        }
    }
    if let Ok(out) = Command::new("dscl")
        .args([".", "-read", &format!("/Users/{}", username()), "RealName"])
        .output()
    {
        if out.status.success() {
            let raw = String::from_utf8_lossy(&out.stdout);
            // RealName:\n Name or RealName: Name
            let name = raw
                .lines()
                .skip(1)
                .map(|l| l.trim())
                .find(|l| !l.is_empty())
                .or_else(|| raw.split(':').nth(1).map(|s| s.trim()))
                .unwrap_or("")
                .to_string();
            if !name.is_empty() {
                return name;
            }
        }
    }
    String::new()
}

fn preferred_languages() -> Vec<String> {
    // defaults read -g AppleLanguages
    if let Ok(out) = Command::new("defaults")
        .args(["read", "-g", "AppleLanguages"])
        .output()
    {
        if out.status.success() {
            let raw = String::from_utf8_lossy(&out.stdout);
            // ( "en-AU", "en-GB", ... )
            return raw
                .split(['"', '\''])
                .filter(|s| {
                    let s = s.trim();
                    s.len() >= 2
                        && s.chars()
                            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
                        && s.chars()
                            .next()
                            .map(|c| c.is_ascii_alphabetic())
                            .unwrap_or(false)
                })
                .map(|s| s.trim().to_string())
                .collect();
        }
    }
    // locale fallback
    if let Ok(out) = Command::new("osascript")
        .args(["-e", "user locale of (get system info)"])
        .output()
    {
        if out.status.success() {
            let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if !s.is_empty() {
                return vec![s];
            }
        }
    }
    vec![]
}

fn display_names() -> Vec<String> {
    // NSScreen.localizedName via Swift (same as AppKit / objc2 path)
    let src = r#"
import AppKit
import Foundation
let names = NSScreen.screens.map { $0.localizedName }
print(names.joined(separator: "\n"))
"#;
    match run_swift(src) {
        Ok(out) => out
            .lines()
            .map(|l| l.trim().to_string())
            .filter(|l| !l.is_empty())
            .collect(),
        Err(_) => Vec::new(),
    }
}

fn language_display_name(code: &str) -> String {
    // BCP-47: yue-Hant-AU → try scripted tags then base language
    let lower = code.trim().to_lowercase();
    let parts: Vec<&str> = lower.split(['-', '_']).collect();
    let base = parts.first().copied().unwrap_or(&lower);
    let script = parts.get(1).copied().unwrap_or("");

    // Full / multi-part tags first
    if lower.starts_with("yue") || lower.contains("cantonese") {
        return "Cantonese".into();
    }
    if lower.starts_with("zh-hant")
        || lower.starts_with("zh_hant")
        || lower == "zh-tw"
        || lower == "zh-hk"
    {
        return "Chinese (Traditional)".into();
    }
    if lower.starts_with("zh-hans") || lower.starts_with("zh_hans") || lower == "zh-cn" {
        return "Chinese (Simplified)".into();
    }
    if lower.starts_with("zh") && (script == "hant" || lower.contains("hk") || lower.contains("tw"))
    {
        return "Chinese (Traditional)".into();
    }
    if lower.starts_with("zh") {
        return "Chinese".into();
    }
    if lower.starts_with("pt-br") || lower == "pt_br" {
        return "Portuguese (Brazil)".into();
    }
    if lower.starts_with("pt-pt") {
        return "Portuguese (Portugal)".into();
    }

    match base {
        "en" => "English".into(),
        "es" => "Spanish".into(),
        "fr" => "French".into(),
        "de" => "German".into(),
        "pt" => "Portuguese".into(),
        "ja" => "Japanese".into(),
        "it" => "Italian".into(),
        "nl" => "Dutch".into(),
        "ko" => "Korean".into(),
        "hi" => "Hindi".into(),
        "ar" => "Arabic".into(),
        "ru" => "Russian".into(),
        "tr" => "Turkish".into(),
        "pl" => "Polish".into(),
        "sv" => "Swedish".into(),
        "vi" => "Vietnamese".into(),
        "th" => "Thai".into(),
        "da" => "Danish".into(),
        "fi" => "Finnish".into(),
        "no" | "nb" | "nn" => "Norwegian".into(),
        "cs" => "Czech".into(),
        "el" => "Greek".into(),
        "he" | "iw" => "Hebrew".into(),
        "id" => "Indonesian".into(),
        "uk" => "Ukrainian".into(),
        "yue" => "Cantonese".into(),
        "wuu" => "Wu Chinese".into(),
        "nan" | "min" => "Min Nan".into(),
        "ms" => "Malay".into(),
        "tl" | "fil" => "Filipino".into(),
        "ro" => "Romanian".into(),
        "hu" => "Hungarian".into(),
        "bg" => "Bulgarian".into(),
        "hr" => "Croatian".into(),
        "sk" => "Slovak".into(),
        "sl" => "Slovenian".into(),
        "sr" => "Serbian".into(),
        "ca" => "Catalan".into(),
        "eu" => "Basque".into(),
        "gl" => "Galician".into(),
        "af" => "Afrikaans".into(),
        "sw" => "Swahili".into(),
        "bn" => "Bengali".into(),
        "ta" => "Tamil".into(),
        "te" => "Telugu".into(),
        "mr" => "Marathi".into(),
        "gu" => "Gujarati".into(),
        "kn" => "Kannada".into(),
        "ml" => "Malayalam".into(),
        "pa" => "Punjabi".into(),
        "ur" => "Urdu".into(),
        "fa" => "Persian".into(),
        "am" => "Amharic".into(),
        "hy" => "Armenian".into(),
        "ka" => "Georgian".into(),
        "km" => "Khmer".into(),
        "lo" => "Lao".into(),
        "my" => "Burmese".into(),
        "ne" => "Nepali".into(),
        "si" => "Sinhala".into(),
        "is" => "Icelandic".into(),
        "ga" => "Irish".into(),
        "cy" => "Welsh".into(),
        "mt" => "Maltese".into(),
        "lb" => "Luxembourgish".into(),
        _ => {
            // Never surface raw BCP-47 as UI label if we can title-case base
            if base.chars().all(|c| c.is_ascii_alphabetic()) && base.len() >= 2 && base.len() <= 3 {
                let mut s = base.to_string();
                if let Some(c) = s.get_mut(0..1) {
                    c.make_ascii_uppercase();
                }
                s
            } else {
                "Other".into()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::language_display_name;

    #[test]
    fn maps_cantonese_tag() {
        assert_eq!(language_display_name("yue-Hant-AU"), "Cantonese");
        assert_eq!(language_display_name("yue"), "Cantonese");
        assert_eq!(language_display_name("en-AU"), "English");
        assert_eq!(language_display_name("zh-Hant-HK"), "Chinese (Traditional)");
    }
}

/// Local-only profile: names, system languages, display names, optional file scan.
pub fn gather_local_profile(include_scan: bool, scan_roots: Option<&[String]>) -> LocalProfile {
    let username = username();
    let full_name = full_name();
    let preferred_languages = preferred_languages();
    let display_names = display_names();

    let mut name_suggestions = Vec::new();
    for n in [&full_name, &username] {
        let n = n.trim();
        if n.is_empty() || n.eq_ignore_ascii_case("user") {
            continue;
        }
        if !name_suggestions
            .iter()
            .any(|s: &String| s.eq_ignore_ascii_case(n))
        {
            name_suggestions.push(n.to_string());
        }
    }
    // first token of full name as casual suggestion
    if let Some(first) = full_name.split_whitespace().next() {
        let first = first.trim();
        if first.len() > 1
            && !name_suggestions
                .iter()
                .any(|s| s.eq_ignore_ascii_case(first))
        {
            name_suggestions.push(first.to_string());
        }
    }

    let mut language_suggestions = Vec::new();
    for code in &preferred_languages {
        let label = language_display_name(code);
        if !language_suggestions
            .iter()
            .any(|s: &String| s.eq_ignore_ascii_case(&label))
        {
            language_suggestions.push(label);
        }
    }

    let scan = if include_scan {
        Some(crate::scan::scan_workspace_with_roots(scan_roots))
    } else {
        None
    };

    // project folder names as soft name hints only if they look like personal monikers? skip — keep clean
    LocalProfile {
        username,
        full_name,
        preferred_languages,
        display_names,
        name_suggestions,
        language_suggestions,
        scan,
    }
}
