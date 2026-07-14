use tauri_app_lib::auth_session::{classify_token, AuthSessionPhase};

#[test]
fn expired_token_requires_recovery() {
    let token = "header.eyJzdWIiOiJ1c2VyLTEiLCJleHAiOiIxIn0.signature";

    assert_eq!(
        classify_token(token, 2).phase,
        AuthSessionPhase::RecoveryRequired
    );
}

#[test]
fn active_token_restores_identity() {
    let token = "header.eyJzdWIiOiJ1c2VyLTEiLCJlbWFpbCI6InRlc3RAZXhhbXBsZS5jb20iLCJleHAiOiIyMDAifQ.signature";

    assert_eq!(classify_token(token, 100).uid.as_deref(), Some("user-1"));
}

#[test]
fn token_without_expiration_requires_recovery() {
    let token = "header.eyJzdWIiOiJ1c2VyLTEifQ.signature";

    assert_eq!(
        classify_token(token, 100).phase,
        AuthSessionPhase::RecoveryRequired
    );
}
