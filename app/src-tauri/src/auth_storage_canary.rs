use serde::Serialize;
use std::time::{SystemTime, UNIX_EPOCH};

const ARGUMENT_PREFIX: &str = "--auth-storage-canary-result=";
const ACCOUNT: &str = "signed-artifact-auth-storage-canary";

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct CanaryResult {
    pub success: bool,
    pub stage: &'static str,
}

pub fn execute(
    mut set: impl FnMut(&str) -> Result<(), String>,
    mut get: impl FnMut() -> Result<Option<String>, String>,
    mut delete: impl FnMut() -> Result<(), String>,
) -> CanaryResult {
    let sentinel = format!(
        "omi-auth-canary-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or_default()
    );
    let _ = delete();
    if set(&sentinel).is_err() {
        return CanaryResult {
            success: false,
            stage: "write",
        };
    }
    if get().ok().flatten().as_deref() != Some(sentinel.as_str()) {
        let _ = delete();
        return CanaryResult {
            success: false,
            stage: "read_back",
        };
    }
    if delete().is_err() || get().ok().flatten().is_some() {
        return CanaryResult {
            success: false,
            stage: "delete",
        };
    }
    CanaryResult {
        success: true,
        stage: "complete",
    }
}

fn result_path() -> Option<String> {
    std::env::args()
        .find_map(|argument| argument.strip_prefix(ARGUMENT_PREFIX).map(str::to_owned))
        .filter(|path| !path.is_empty())
}

pub fn run_if_requested() -> bool {
    let Some(path) = result_path() else {
        return false;
    };
    let result = execute(
        |value| crate::keychain::set(crate::TAURI_AUTH_SERVICE, ACCOUNT, value),
        || crate::keychain::get(crate::TAURI_AUTH_SERVICE, ACCOUNT),
        || crate::keychain::delete(crate::TAURI_AUTH_SERVICE, ACCOUNT),
    );
    if let Ok(payload) = serde_json::to_vec(&result) {
        let _ = std::fs::write(path, payload);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::execute;
    use std::cell::RefCell;

    #[test]
    fn canary_proves_write_read_and_delete() {
        let value = RefCell::new(None);
        let result = execute(
            |new_value| {
                *value.borrow_mut() = Some(new_value.to_owned());
                Ok(())
            },
            || Ok(value.borrow().clone()),
            || {
                *value.borrow_mut() = None;
                Ok(())
            },
        );

        assert!(result.success);
        assert_eq!(result.stage, "complete");
    }

    #[test]
    fn canary_reports_write_failure() {
        let result = execute(|_| Err("write failed".into()), || Ok(None), || Ok(()));

        assert_eq!(result.stage, "write");
    }
}
