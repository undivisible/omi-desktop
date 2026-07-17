use crate::{firebase_config, keychain, TAURI_AUTH_SERVICE};
use firebase_rs_sdk::app::{
    get_app, initialize_app, FirebaseApp, FirebaseAppSettings, FirebaseOptions,
};
use firebase_rs_sdk::auth::Auth;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Manager};

const ACCOUNT: &str = "firebase-token";
const REFRESH_WINDOW_SECONDS: i64 = 300;
const REFRESH_TIMEOUT_SECONDS: u64 = 10;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AuthSessionPhase {
    Authenticated,
    RecoveryRequired,
    SignedOut,
}

#[derive(Debug, Clone, Serialize)]
pub struct AuthSessionStatus {
    pub phase: AuthSessionPhase,
    pub uid: Option<String>,
    pub email: Option<String>,
    pub display_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
struct StoredAuthSession {
    id_token: String,
    refresh_token: Option<String>,
    expires_at: i64,
    uid: String,
}

#[derive(Deserialize)]
struct EmailPasswordResponse {
    #[serde(rename = "idToken")]
    id_token: String,
    #[serde(rename = "refreshToken")]
    refresh_token: String,
    #[serde(rename = "localId")]
    uid: String,
    #[serde(rename = "expiresIn")]
    expires_in: String,
}

fn now_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or_default()
}

pub(crate) fn decode_jwt_claims(jwt: &str) -> HashMap<String, String> {
    let mut claims = HashMap::new();
    let Some(payload) = jwt.split('.').nth(1) else {
        return claims;
    };
    let padded = match payload.len() % 4 {
        2 => format!("{payload}=="),
        3 => format!("{payload}="),
        _ => payload.to_owned(),
    };
    use base64::Engine;
    let Ok(decoded) = base64::engine::general_purpose::URL_SAFE.decode(padded.as_bytes()) else {
        return claims;
    };
    let Ok(json) = serde_json::from_slice::<serde_json::Value>(&decoded) else {
        return claims;
    };
    let Some(object) = json.as_object() else {
        return claims;
    };
    for (key, value) in object {
        if let Some(value) = value.as_str() {
            claims.insert(key.clone(), value.to_owned());
        }
    }
    claims
}

pub fn classify_token(token: &str, now_secs: i64) -> AuthSessionStatus {
    let claims = decode_jwt_claims(token);
    let uid = claims
        .get("user_id")
        .or_else(|| claims.get("sub"))
        .filter(|uid| !uid.is_empty())
        .cloned();
    let is_active = claims
        .get("exp")
        .and_then(|value| value.parse::<i64>().ok())
        .is_some_and(|expiration| expiration > now_secs);
    if claims.is_empty() || !is_active || uid.is_none() {
        return AuthSessionStatus {
            phase: AuthSessionPhase::RecoveryRequired,
            uid: None,
            email: None,
            display_name: None,
        };
    }
    AuthSessionStatus {
        phase: AuthSessionPhase::Authenticated,
        uid,
        email: claims.get("email").cloned(),
        display_name: claims
            .get("name")
            .or_else(|| claims.get("display_name"))
            .cloned(),
    }
}

pub fn validate_token(token: &str) -> AuthSessionStatus {
    classify_token(token, now_secs())
}

fn status(session: &StoredAuthSession, now: i64) -> AuthSessionStatus {
    let status = classify_token(&session.id_token, now);
    if status.phase == AuthSessionPhase::Authenticated
        && status.uid.as_deref() == Some(&session.uid)
    {
        status
    } else {
        AuthSessionStatus {
            phase: AuthSessionPhase::RecoveryRequired,
            uid: None,
            email: None,
            display_name: None,
        }
    }
}

fn load_session() -> Result<Option<StoredAuthSession>, String> {
    let Some(payload) = keychain::get(TAURI_AUTH_SERVICE, ACCOUNT)? else {
        return Ok(None);
    };
    if let Ok(session) = serde_json::from_str(&payload) {
        return Ok(Some(session));
    }
    let token_status = validate_token(&payload);
    Ok(
        (token_status.phase == AuthSessionPhase::Authenticated).then(|| StoredAuthSession {
            expires_at: decode_jwt_claims(&payload)
                .get("exp")
                .and_then(|value| value.parse().ok())
                .unwrap_or_default(),
            uid: token_status.uid.unwrap_or_default(),
            id_token: payload,
            refresh_token: None,
        }),
    )
}

fn persist(session: &StoredAuthSession) -> Result<(), String> {
    let payload = serde_json::to_string(session).map_err(|error| error.to_string())?;
    keychain::set(TAURI_AUTH_SERVICE, ACCOUNT, &payload)?;
    if keychain::get(TAURI_AUTH_SERVICE, ACCOUNT)?.as_deref() == Some(payload.as_str()) {
        Ok(())
    } else {
        Err("Firebase session storage verification failed".into())
    }
}

fn refreshed_session(
    previous: &StoredAuthSession,
    response: firebase_rs_sdk::auth::RefreshTokenResponse,
    now: i64,
) -> Result<StoredAuthSession, String> {
    if response.user_id != previous.uid {
        return Err("Firebase session owner changed".into());
    }
    if response
        .expires_in
        .parse::<i64>()
        .ok()
        .filter(|value| *value > 0)
        .is_none()
    {
        return Err("Firebase refresh returned an invalid expiry".into());
    }
    let expires_at = decode_jwt_claims(&response.id_token)
        .get("exp")
        .and_then(|value| value.parse().ok())
        .ok_or("Firebase refresh returned an invalid ID token")?;
    let session = StoredAuthSession {
        id_token: response.id_token,
        refresh_token: Some(response.refresh_token),
        expires_at,
        uid: response.user_id,
    };
    if status(&session, now).phase == AuthSessionPhase::Authenticated {
        Ok(session)
    } else {
        Err("Firebase refresh returned an invalid ID token".into())
    }
}

fn definitive_refresh_failure(error: &str) -> bool {
    [
        "INVALID_REFRESH_TOKEN",
        "TOKEN_EXPIRED",
        "USER_DISABLED",
        "USER_NOT_FOUND",
    ]
    .iter()
    .any(|code| error.contains(code))
}

pub async fn restore(app: AppHandle) -> AuthSessionStatus {
    let Ok(Some(session)) = load_session() else {
        return AuthSessionStatus {
            phase: AuthSessionPhase::SignedOut,
            uid: None,
            email: None,
            display_name: None,
        };
    };
    let now = now_secs();
    let current = status(&session, now);
    if current.phase == AuthSessionPhase::Authenticated
        && session.expires_at > now + REFRESH_WINDOW_SECONDS
    {
        return current;
    }
    let Some(refresh_token) = session.refresh_token.as_deref() else {
        if current.phase == AuthSessionPhase::RecoveryRequired {
            let _ = keychain::delete(TAURI_AUTH_SERVICE, ACCOUNT);
        }
        return current;
    };
    let config = app
        .path()
        .resource_dir()
        .map_err(|_| "Firebase configuration is unavailable".to_string())
        .and_then(|path| firebase_config::load(&path));
    let Ok(config) = config else {
        return current;
    };
    match tokio::time::timeout(
        std::time::Duration::from_secs(REFRESH_TIMEOUT_SECONDS),
        firebase_rs_sdk::auth::refresh_id_token(
            &firebase_reqwest::Client::new(),
            &config.api_key,
            refresh_token,
        ),
    )
    .await
    {
        Err(_) => current,
        Ok(response) => match response {
            Ok(response) => match refreshed_session(&session, response, now)
                .and_then(|fresh| persist(&fresh).map(|()| fresh))
            {
                Ok(fresh) => status(&fresh, now),
                Err(_) => current,
            },
            Err(error) => {
                if definitive_refresh_failure(&error.to_string()) {
                    let _ = keychain::delete(TAURI_AUTH_SERVICE, ACCOUNT);
                    return AuthSessionStatus {
                        phase: AuthSessionPhase::RecoveryRequired,
                        uid: None,
                        email: None,
                        display_name: None,
                    };
                }
                current
            }
        },
    }
}

pub fn current_token() -> Option<String> {
    load_session().ok().flatten().and_then(|session| {
        (status(&session, now_secs()).phase == AuthSessionPhase::Authenticated)
            .then_some(session.id_token)
    })
}

pub fn store_id_token(token: &str) -> Result<(), String> {
    let now = now_secs();
    let status = classify_token(token, now);
    let uid = status.uid.ok_or("Invalid or expired Firebase ID token")?;
    let expires_at = decode_jwt_claims(token)
        .get("exp")
        .and_then(|value| value.parse().ok())
        .ok_or("Invalid or expired Firebase ID token")?;
    persist(&StoredAuthSession {
        id_token: token.to_owned(),
        refresh_token: None,
        expires_at,
        uid,
    })
}

fn session_from_email_password(
    response: EmailPasswordResponse,
    now: i64,
) -> Result<StoredAuthSession, String> {
    if response.uid.trim().is_empty()
        || response.refresh_token.trim().is_empty()
        || response
            .expires_in
            .parse::<i64>()
            .ok()
            .filter(|value| *value > 0)
            .is_none()
    {
        return Err("Firebase sign-in returned an invalid session".into());
    }
    let expires_at = decode_jwt_claims(&response.id_token)
        .get("exp")
        .and_then(|value| value.parse().ok())
        .ok_or("Firebase sign-in returned an invalid ID token")?;
    let session = StoredAuthSession {
        id_token: response.id_token,
        refresh_token: Some(response.refresh_token),
        expires_at,
        uid: response.uid,
    };
    if status(&session, now).phase == AuthSessionPhase::Authenticated {
        Ok(session)
    } else {
        Err("Firebase sign-in returned an invalid ID token".into())
    }
}

async fn email_password_auth(
    app: AppHandle,
    email: String,
    password: String,
    create_account: bool,
) -> Result<AuthSessionStatus, String> {
    if email.trim().is_empty() || password.is_empty() {
        return Err("Email and password are required".into());
    }
    let resource_dir = app
        .path()
        .resource_dir()
        .map_err(|_| "Firebase configuration is unavailable")?;
    let config = firebase_config::load(&resource_dir)?;
    let endpoint = if create_account {
        "accounts:signUp"
    } else {
        "accounts:signInWithPassword"
    };
    let response = reqwest::Client::new()
        .post(format!("https://identitytoolkit.googleapis.com/v1/{endpoint}?key={}", config.api_key))
        .json(&serde_json::json!({ "email": email.trim(), "password": password, "returnSecureToken": true }))
        .send()
        .await
        .map_err(|error| format!("Firebase sign-in failed: {error}"))?;
    let response_status = response.status();
    let body = response.text().await.map_err(|error| error.to_string())?;
    if !response_status.is_success() {
        let message = serde_json::from_str::<serde_json::Value>(&body)
            .ok()
            .and_then(|value| {
                value
                    .pointer("/error/message")
                    .and_then(|value| value.as_str())
                    .map(str::to_string)
            })
            .unwrap_or(body);
        return Err(format!("Firebase sign-in failed: {message}"));
    }
    let session = serde_json::from_str::<EmailPasswordResponse>(&body)
        .map_err(|_| "Firebase sign-in returned an invalid session")?;
    let session = session_from_email_password(session, now_secs())?;
    let session_status = status(&session, now_secs());
    persist(&session)?;
    Ok(session_status)
}

pub async fn sign_in_with_email_password(
    app: AppHandle,
    email: String,
    password: String,
) -> Result<AuthSessionStatus, String> {
    email_password_auth(app, email, password, false).await
}

pub async fn sign_up_with_email_password(
    app: AppHandle,
    email: String,
    password: String,
) -> Result<AuthSessionStatus, String> {
    email_password_auth(app, email, password, true).await
}

async fn auth_app(config: &firebase_config::FirebaseConfig) -> Result<FirebaseApp, String> {
    let name = "omi-tauri-auth";
    match get_app(Some(name)).await {
        Ok(app) => Ok(app),
        Err(_) => initialize_app(
            FirebaseOptions {
                api_key: Some(config.api_key.clone()),
                project_id: Some(config.project_id.clone()),
                ..Default::default()
            },
            Some(FirebaseAppSettings {
                name: Some(name.into()),
                ..Default::default()
            }),
        )
        .await
        .map_err(|error| error.to_string()),
    }
}

pub async fn sign_in_with_custom_token(
    app: AppHandle,
    token: String,
) -> Result<AuthSessionStatus, String> {
    if token.trim().is_empty() {
        return Err("Firebase custom token is required".into());
    }
    let resource_dir = app
        .path()
        .resource_dir()
        .map_err(|_| "Firebase configuration is unavailable")?;
    let config = firebase_config::load(&resource_dir)?;
    let auth = Auth::builder(auth_app(&config).await?)
        .build()
        .map_err(|error| error.to_string())?;
    let credential = auth
        .sign_in_with_custom_token(&token)
        .await
        .map_err(|error| error.to_string())?;
    let id_token = credential
        .user
        .get_id_token(false)
        .map_err(|error| error.to_string())?;
    let refresh_token = credential
        .user
        .refresh_token()
        .ok_or("Firebase sign-in did not return a refresh token")?;
    let uid = credential.user.uid().to_owned();
    let now = now_secs();
    let expires_at = decode_jwt_claims(&id_token)
        .get("exp")
        .and_then(|value| value.parse().ok())
        .ok_or("Firebase sign-in returned an invalid ID token")?;
    let session = StoredAuthSession {
        id_token,
        refresh_token: Some(refresh_token),
        expires_at,
        uid,
    };
    let session_status = status(&session, now);
    if session_status.phase != AuthSessionPhase::Authenticated {
        return Err("Firebase sign-in returned an invalid ID token".into());
    }
    persist(&session)?;
    Ok(session_status)
}

#[cfg(test)]
mod tests {
    use super::{
        classify_token, definitive_refresh_failure, refreshed_session, session_from_email_password,
        AuthSessionPhase, EmailPasswordResponse, StoredAuthSession,
    };
    use firebase_rs_sdk::auth::RefreshTokenResponse;

    #[test]
    fn status_from_token_rejects_expired_tokens() {
        let token = "header.eyJzdWIiOiJ1c2VyLTEiLCJleHAiOiIxIn0.signature";

        assert_eq!(
            classify_token(token, 2).phase,
            AuthSessionPhase::RecoveryRequired
        );
    }

    #[test]
    fn refresh_rotates_credentials_for_the_same_owner() {
        let previous = StoredAuthSession {
            id_token: "header.eyJzdWIiOiJ1c2VyLTEiLCJleHAiOiIxIn0.signature".into(),
            refresh_token: Some("old".into()),
            expires_at: 1,
            uid: "user-1".into(),
        };
        let response = RefreshTokenResponse {
            access_token: "access".into(),
            refresh_token: "new".into(),
            id_token: "header.eyJzdWIiOiJ1c2VyLTEiLCJleHAiOiIxMDAwIn0.signature".into(),
            expires_in: "3600".into(),
            user_id: "user-1".into(),
        };

        let session = refreshed_session(&previous, response, 100).expect("refresh is valid");

        assert_eq!(session.refresh_token.as_deref(), Some("new"));
        assert_eq!(session.expires_at, 1000);
    }

    #[test]
    fn refresh_rejects_a_different_owner() {
        let previous = StoredAuthSession {
            id_token: String::new(),
            refresh_token: Some("old".into()),
            expires_at: 1,
            uid: "user-1".into(),
        };
        let response = RefreshTokenResponse {
            access_token: String::new(),
            refresh_token: "new".into(),
            id_token: String::new(),
            expires_in: "3600".into(),
            user_id: "user-2".into(),
        };

        assert!(refreshed_session(&previous, response, 100).is_err());
    }

    #[test]
    fn only_terminal_refresh_errors_clear_a_session() {
        assert!(definitive_refresh_failure("INVALID_REFRESH_TOKEN"));
        assert!(!definitive_refresh_failure("network timeout"));
    }

    #[test]
    fn email_password_response_requires_a_valid_id_token() {
        let response = EmailPasswordResponse {
            id_token: "header.eyJzdWIiOiJ1c2VyLTEiLCJleHAiOiIxMDAwIn0.signature".into(),
            refresh_token: "refresh".into(),
            uid: "user-1".into(),
            expires_in: "3600".into(),
        };

        assert_eq!(
            session_from_email_password(response, 100).unwrap().uid,
            "user-1"
        );
    }
}
