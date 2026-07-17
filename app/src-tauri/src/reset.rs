use crate::{keychain, tauri_data_dir, TAURI_AUTH_SERVICE, TAURI_PROVIDER_SERVICE};
use std::path::Path;
use tauri::Manager;

const PROVIDERS: &[&str] = &[
    "openai",
    "anthropic",
    "gemini",
    "grok",
    "deepseek",
    "mistral",
    "groq",
    "openrouter",
    "together",
    "fireworks",
    "perplexity",
    "deepgram",
    "ollama",
    "cerebras",
    "sambanova",
    "cohere",
    "azure-openai",
    "custom",
];

fn provider_accounts(settings_path: &Path) -> Vec<String> {
    let mut accounts = PROVIDERS
        .iter()
        .map(|provider| (*provider).to_owned())
        .collect::<Vec<_>>();
    let Ok(raw) = std::fs::read_to_string(settings_path) else {
        return accounts;
    };
    let Ok(settings) = serde_json::from_str::<serde_json::Value>(&raw) else {
        return accounts;
    };
    if let Some(keys) = settings
        .get("providerKeys")
        .and_then(|value| value.as_object())
    {
        accounts.extend(keys.keys().cloned());
    }
    accounts.sort();
    accounts.dedup();
    accounts
}

fn remove_tauri_data(data_dir: &Path) -> Result<(), String> {
    if data_dir.file_name().and_then(|name| name.to_str()) != Some(".omi-tauri") {
        return Err("Refusing to remove data outside the Tauri app store".into());
    }
    if data_dir.exists() {
        std::fs::remove_dir_all(data_dir).map_err(|error| format!("remove Tauri data: {error}"))?;
    }
    Ok(())
}

pub fn wipe(app: tauri::AppHandle) -> Result<(), String> {
    let config_dir = app
        .path()
        .app_config_dir()
        .map_err(|error| error.to_string())?;
    let settings_path = config_dir.join("settings.json");
    for account in provider_accounts(&settings_path) {
        let _ = keychain::delete(TAURI_PROVIDER_SERVICE, &account);
    }
    let _ = keychain::delete(TAURI_AUTH_SERVICE, "firebase-token");
    if settings_path.exists() {
        std::fs::remove_file(&settings_path)
            .map_err(|error| format!("remove settings: {error}"))?;
    }
    remove_tauri_data(&tauri_data_dir())?;
    Ok(())
}

#[tauri::command]
pub fn wipe_tauri_data(app: tauri::AppHandle) -> Result<(), String> {
    wipe(app.clone())?;
    app.restart();
}

#[cfg(test)]
mod tests {
    use super::{provider_accounts, remove_tauri_data};
    use tempfile::TempDir;

    #[test]
    fn only_removes_the_tauri_data_root() {
        let temp = TempDir::new().unwrap();
        let tauri_data = temp.path().join(".omi-tauri");
        let native_data = temp.path().join(".omi");
        std::fs::create_dir_all(&tauri_data).unwrap();
        std::fs::write(tauri_data.join("memory.db"), "tauri").unwrap();
        std::fs::create_dir_all(&native_data).unwrap();
        std::fs::write(native_data.join("memory.db"), "native").unwrap();

        remove_tauri_data(&tauri_data).unwrap();

        assert!(!tauri_data.exists());
        assert_eq!(
            std::fs::read_to_string(native_data.join("memory.db")).unwrap(),
            "native"
        );
        assert!(remove_tauri_data(&native_data).is_err());
    }

    #[test]
    fn includes_custom_provider_accounts_from_settings() {
        let temp = TempDir::new().unwrap();
        let settings = temp.path().join("settings.json");
        std::fs::write(
            &settings,
            r#"{"providerKeys":{"my-provider":{"key":"secret"}}}"#,
        )
        .unwrap();

        assert!(provider_accounts(&settings).contains(&"my-provider".to_owned()));
    }
}
