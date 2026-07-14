use serde::Serialize;

const TAURI_CONFIG: &str = include_str!("../tauri.conf.json");
const CARGO_MANIFEST: &str = include_str!("../Cargo.toml");

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReleaseReadiness {
    pub version: String,
    pub automatic_updates_configured: bool,
    pub message: String,
    pub manual_download_url: String,
}

fn updater_configured(config: &str, updater_plugin_linked: bool) -> bool {
    updater_plugin_linked
        && serde_json::from_str::<serde_json::Value>(config)
            .ok()
            .and_then(|config| config.get("plugins")?.get("updater").cloned())
            .is_some_and(|updater| {
                updater
                    .get("pubkey")
                    .and_then(serde_json::Value::as_str)
                    .is_some_and(|key| !key.trim().is_empty())
                    && updater
                        .get("endpoints")
                        .and_then(serde_json::Value::as_array)
                        .is_some_and(|endpoints| {
                            endpoints.iter().any(|endpoint| {
                                endpoint.as_str().is_some_and(|url| !url.trim().is_empty())
                            })
                        })
            })
}

pub fn current() -> ReleaseReadiness {
    let automatic_updates_configured = updater_configured(
        TAURI_CONFIG,
        CARGO_MANIFEST.contains("tauri-plugin-updater"),
    );
    let message = if automatic_updates_configured {
        "Automatic updates are configured for this build.".to_string()
    } else {
        "Automatic updates are not configured for this build. Download the latest Omi Desktop release manually."
            .to_string()
    };

    ReleaseReadiness {
        version: env!("CARGO_PKG_VERSION").to_string(),
        automatic_updates_configured,
        message,
        manual_download_url: "https://api.omi.me/v2/desktop/download/latest?channel=stable"
            .to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::updater_configured;

    #[test]
    fn requires_a_public_key_and_a_feed_endpoint() {
        assert!(!updater_configured(
            r#"{"plugins":{"updater":{"pubkey":"key","endpoints":[]}}}"#,
            true
        ));
        assert!(!updater_configured(
            r#"{"plugins":{"updater":{"pubkey":"","endpoints":["https://updates.example"]}}}"#,
            true
        ));
        assert!(!updater_configured(
            r#"{"plugins":{"updater":{"pubkey":"key","endpoints":["https://updates.example"]}}}"#,
            false
        ));
        assert!(updater_configured(
            r#"{"plugins":{"updater":{"pubkey":"key","endpoints":["https://updates.example"]}}}"#,
            true
        ));
    }
}
