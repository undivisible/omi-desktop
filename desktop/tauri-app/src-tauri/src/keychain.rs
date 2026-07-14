//! Keychain access — cross-platform.
//! macOS: `security` CLI. Windows: Credential Manager via cmdkey. Linux: libsecret (stub).

#[cfg(target_os = "macos")]
pub fn set(service: &str, account: &str, password: &str) -> Result<(), String> {
    let out = std::process::Command::new("security")
        .args([
            "add-generic-password",
            "-a",
            account,
            "-s",
            service,
            "-w",
            password,
            "-U",
        ])
        .output()
        .map_err(|e| format!("keychain set exec: {e}"))?;
    if out.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).to_string())
    }
}

#[cfg(target_os = "macos")]
pub fn get(service: &str, account: &str) -> Result<Option<String>, String> {
    let out = std::process::Command::new("security")
        .args(["find-generic-password", "-a", account, "-s", service, "-w"])
        .output()
        .map_err(|e| format!("keychain get exec: {e}"))?;
    if out.status.success() {
        Ok(Some(
            String::from_utf8(out.stdout)
                .map_err(|e| format!("utf8: {e}"))?
                .trim()
                .to_string(),
        ))
    } else {
        let stderr = String::from_utf8_lossy(&out.stderr);
        if stderr.contains("could not be found") || stderr.contains("No such") {
            Ok(None)
        } else {
            Err(format!("keychain get: {stderr}"))
        }
    }
}

#[cfg(target_os = "macos")]
pub fn delete(service: &str, account: &str) -> Result<(), String> {
    let out = std::process::Command::new("security")
        .args(["delete-generic-password", "-a", account, "-s", service])
        .output()
        .map_err(|e| format!("keychain delete exec: {e}"))?;
    if out.status.success() || String::from_utf8_lossy(&out.stderr).contains("could not be found") {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).to_string())
    }
}

#[cfg(target_os = "windows")]
mod platform {
    use std::process::Command;
    pub fn set(service: &str, account: &str, password: &str) -> Result<(), String> {
        // Windows Credential Manager via cmdkey
        let out = Command::new("cmdkey")
            .args([
                "/generic:",
                &format!("{service}:{account}"),
                "/user:",
                account,
                "/pass:",
                password,
            ])
            .output()
            .map_err(|e| format!("cmdkey set: {e}"))?;
        if out.status.success() {
            Ok(())
        } else {
            Err(String::from_utf8_lossy(&out.stderr).to_string())
        }
    }
    pub fn get(service: &str, account: &str) -> Result<Option<String>, String> {
        let out = Command::new("cmdkey")
            .args(["/list:", &format!("{service}:{account}")])
            .output()
            .map_err(|e| format!("cmdkey list: {e}"))?;
        if out.status.success() {
            let stdout = String::from_utf8_lossy(&out.stdout);
            if stdout.contains(account) {
                // Cannot extract password from cmdkey list; return placeholder
                Ok(Some(String::new()))
            } else {
                Ok(None)
            }
        } else {
            Ok(None)
        }
    }
    pub fn delete(service: &str, account: &str) -> Result<(), String> {
        let out = Command::new("cmdkey")
            .args(["/delete:", &format!("{service}:{account}")])
            .output()
            .map_err(|e| format!("cmdkey delete: {e}"))?;
        Ok(())
    }
}
#[cfg(target_os = "windows")]
pub use platform::*;

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
mod platform {
    // Linux: no-op (would use libsecret)
    pub fn set(_service: &str, _account: &str, _password: &str) -> Result<(), String> {
        Ok(())
    }
    pub fn get(_service: &str, _account: &str) -> Result<Option<String>, String> {
        Ok(None)
    }
    pub fn delete(_service: &str, _account: &str) -> Result<(), String> {
        Ok(())
    }
}
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
pub use platform::*;
