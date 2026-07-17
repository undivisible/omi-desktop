//! Keychain access — cross-platform.
//! macOS: `security` CLI. Windows: Credential Manager via cmdkey. Linux: libsecret (stub).

pub fn set(service: &str, account: &str, password: &str) -> Result<(), String> {
    let entry = keyring::Entry::new(service, account).map_err(|e| format!("keychain set: {e}"))?;
    entry
        .set_password(password)
        .map_err(|e| format!("keychain set: {e}"))
}

pub fn get(service: &str, account: &str) -> Result<Option<String>, String> {
    let entry = keyring::Entry::new(service, account).map_err(|e| format!("keychain get: {e}"))?;
    match entry.get_password() {
        Ok(password) => Ok(Some(password)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(e) => Err(format!("keychain get: {e}")),
    }
}

pub fn delete(service: &str, account: &str) -> Result<(), String> {
    let entry =
        keyring::Entry::new(service, account).map_err(|e| format!("keychain delete: {e}"))?;
    match entry.delete_credential() {
        Ok(()) => Ok(()),
        Err(keyring::Error::NoEntry) => Ok(()),
        Err(e) => Err(format!("keychain delete: {e}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn install_mock_store() {
        keyring::set_default_credential_builder(keyring::mock::default_credential_builder());
    }

    #[test]
    fn get_returns_none_for_missing_entry() {
        install_mock_store();
        let result = get("omi-test-missing", "no-such-account").unwrap();
        assert_eq!(result, None);
    }

    #[test]
    fn delete_is_idempotent_for_missing_entry() {
        install_mock_store();
        delete("omi-test-idempotent", "ghost-account")
            .expect("delete of missing entry should be Ok");
    }

    #[test]
    fn set_succeeds_on_the_mock_store() {
        install_mock_store();
        set("omi-test-set", "test-account", "secret")
            .expect("set should not return an error on the mock store");
    }

    #[test]
    fn keyring_entry_roundtrip_persists_within_a_single_entry() {
        let service = "omi-test-entry-roundtrip";
        let account = "test-account";
        let password = "super-secret-token";

        let entry = keyring::Entry::new(service, account).expect("entry creation should succeed");
        entry
            .set_password(password)
            .expect("set_password should succeed");
        let stored = entry.get_password().expect("get_password should succeed");
        assert_eq!(stored, password);
        entry
            .delete_credential()
            .expect("delete_credential should succeed");
        match entry.get_password() {
            Err(keyring::Error::NoEntry) => {}
            other => panic!("expected NoEntry after delete, got {other:?}"),
        }
    }

    #[test]
    fn keyring_entry_overwrite_updates_the_stored_password() {
        let service = "omi-test-entry-overwrite";
        let account = "test-account";

        let entry = keyring::Entry::new(service, account).expect("entry creation should succeed");
        entry.set_password("first").unwrap();
        entry.set_password("second").unwrap();
        let stored = entry.get_password().unwrap();
        assert_eq!(stored, "second");
        entry.delete_credential().unwrap();
    }
}
