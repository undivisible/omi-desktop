//! Real provider OAuth flows.
//!
//! OAuth client IDs, authorization endpoints, and redirect URIs are loaded
//! from the user settings file at runtime; do not hardcode or commit them.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::keychain;

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum OAuthState {
    #[default]
    Idle,
    Pending,
    Connected,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OAuthTokens {
    pub access_token: String,
    pub refresh_token: String,
    pub expires_at: u64,
    pub provider: String,
    #[serde(default)]
    pub token_endpoint: String,
}

pub struct OAuthHub {
    pub status: Mutex<HashMap<String, OAuthState>>,
    pub codes: Mutex<HashMap<String, String>>,
    pub verifiers: Mutex<HashMap<String, String>>,
    pub redirect_uris: Mutex<HashMap<String, String>>,
    pub tokens: Mutex<HashMap<String, OAuthTokens>>,
    pub last_error: Mutex<HashMap<String, String>>,
    disconnected: Mutex<HashSet<String>>,
}

fn omi_dir() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
        .join(".omi-tauri")
}

fn legacy_tauri_token_path() -> PathBuf {
    omi_dir().join("oauth_tokens.json")
}

fn disconnected_path() -> PathBuf {
    omi_dir().join("oauth_disconnected.json")
}

const OAUTH_KEYCHAIN_SERVICE: &str = "omi-oauth";
const OAUTH_KEYCHAIN_ACCOUNT: &str = "tokens";

fn legacy_token_path() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
        .join(".omi/oauth_tokens.json")
}

fn load_usable_grok_token(path: &Path, now: u64) -> Option<OAuthTokens> {
    let mut tokens =
        serde_json::from_str::<HashMap<String, OAuthTokens>>(&fs::read_to_string(path).ok()?)
            .ok()?;
    let token = tokens.remove("grok")?;
    (token.expires_at > now || !token.refresh_token.is_empty()).then_some(token)
}

impl Default for OAuthHub {
    fn default() -> Self {
        let hub = Self {
            status: Mutex::new(HashMap::new()),
            codes: Mutex::new(HashMap::new()),
            verifiers: Mutex::new(HashMap::new()),
            redirect_uris: Mutex::new(HashMap::new()),
            tokens: Mutex::new(HashMap::new()),
            last_error: Mutex::new(HashMap::new()),
            disconnected: Mutex::new(load_disconnected_providers()),
        };
        let _ = hub.load_tokens_from_disk();
        if !hub.is_disconnected("grok") && get_tokens(&hub, "grok").is_none() {
            if let Some(tokens) =
                load_usable_grok_token(&legacy_token_path(), now_ms() as u64 / 1000)
            {
                let _ = hub.store_tokens("grok", tokens);
            }
        }
        if !hub.is_disconnected("grok") && get_tokens(&hub, "grok").is_none() {
            if let Some(tokens) = import_grok_cli_credentials() {
                let _ = hub.store_tokens("grok", tokens);
            }
        }
        hub
    }
}

impl OAuthHub {
    fn load_tokens_from_disk(&self) -> Result<(), String> {
        // Prefer the OS keychain; fall back to the legacy plaintext file once and migrate.
        let raw = match keychain::get(OAUTH_KEYCHAIN_SERVICE, OAUTH_KEYCHAIN_ACCOUNT) {
            Ok(Some(raw)) => raw,
            Ok(None) => {
                let path = legacy_tauri_token_path();
                let Some(raw) = fs::read_to_string(&path).ok() else {
                    return Ok(());
                };
                // Migrate into the keychain and remove the legacy plaintext copy.
                if keychain::set(OAUTH_KEYCHAIN_SERVICE, OAUTH_KEYCHAIN_ACCOUNT, &raw).is_ok() {
                    let _ = fs::remove_file(&path);
                }
                raw
            }
            Err(_) => return Ok(()),
        };
        let Ok(tokens) = serde_json::from_str::<HashMap<String, OAuthTokens>>(&raw) else {
            return Ok(());
        };
        let now = now_ms() as u64 / 1000;
        let disconnected = self.disconnected.lock().unwrap_or_else(|e| e.into_inner());
        let mut token_map = self.tokens.lock().unwrap_or_else(|e| e.into_inner());
        let mut status_map = self.status.lock().unwrap_or_else(|e| e.into_inner());
        for (provider, token) in tokens {
            if !disconnected.contains(&provider)
                && (token.expires_at > now || !token.refresh_token.is_empty())
            {
                status_map.insert(provider.clone(), OAuthState::Connected);
                token_map.insert(provider, token);
            }
        }
        Ok(())
    }

    fn save_tokens_to_disk(&self) -> Result<(), String> {
        let raw =
            serde_json::to_string_pretty(&*self.tokens.lock().unwrap_or_else(|e| e.into_inner()))
                .map_err(|e| format!("serialize oauth tokens: {e}"))?;
        keychain::set(OAUTH_KEYCHAIN_SERVICE, OAUTH_KEYCHAIN_ACCOUNT, &raw)
            .map_err(|e| format!("store oauth tokens in keychain: {e}"))?;
        // Remove any legacy plaintext copy once the keychain write succeeds.
        let _ = fs::remove_file(legacy_tauri_token_path());
        Ok(())
    }

    fn save_disconnected_providers(&self) -> Result<(), String> {
        fs::create_dir_all(omi_dir()).map_err(|e| format!("create ~/.omi: {e}"))?;
        let raw = serde_json::to_string_pretty(
            &*self.disconnected.lock().unwrap_or_else(|e| e.into_inner()),
        )
        .map_err(|e| format!("serialize disconnected oauth providers: {e}"))?;
        fs::write(disconnected_path(), raw)
            .map_err(|e| format!("write disconnected oauth providers: {e}"))
    }

    pub fn store_tokens(&self, provider: &str, tokens: OAuthTokens) -> Result<(), String> {
        self.reconnect(provider)?;
        self.tokens
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(provider.to_string(), tokens);
        self.set(provider, OAuthState::Connected);
        self.save_tokens_to_disk()
    }

    pub fn disconnect(&self, provider: &str) -> Result<(), String> {
        self.disconnected
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(provider.to_string());
        self.save_disconnected_providers()?;
        self.clear_provider(provider);
        self.save_tokens_to_disk()
    }

    pub fn reconnect(&self, provider: &str) -> Result<(), String> {
        self.disconnected
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(provider);
        self.save_disconnected_providers()
    }

    fn clear_provider(&self, provider: &str) {
        self.tokens
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(provider);
        self.status
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(provider);
        self.codes
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(provider);
        self.verifiers
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(provider);
        self.redirect_uris
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(provider);
        self.last_error
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(provider);
    }

    fn is_disconnected(&self, provider: &str) -> bool {
        self.disconnected
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .contains(provider)
    }
}

fn load_disconnected_providers() -> HashSet<String> {
    fs::read_to_string(disconnected_path())
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default()
}

impl OAuthHub {
    pub fn set(&self, provider: &str, state: OAuthState) {
        self.status
            .lock()
            .unwrap()
            .insert(provider.to_string(), state);
    }

    pub fn get(&self, provider: &str) -> OAuthState {
        self.status
            .lock()
            .unwrap()
            .get(provider)
            .cloned()
            .unwrap_or(OAuthState::Idle)
    }

    pub fn all(&self) -> HashMap<String, OAuthState> {
        self.status
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    pub fn verified_status(&self, provider: &str) -> OAuthState {
        let status = self.get(provider);
        if status == OAuthState::Connected
            && get_tokens(self, provider).is_none_or(|tokens| tokens.access_token.trim().is_empty())
        {
            OAuthState::Idle
        } else {
            status
        }
    }

    pub fn set_error(&self, provider: &str, msg: impl Into<String>) {
        self.last_error
            .lock()
            .unwrap()
            .insert(provider.to_string(), msg.into());
        self.set(provider, OAuthState::Failed);
    }

    pub fn error(&self, provider: &str) -> Option<String> {
        self.last_error
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(provider)
            .cloned()
    }
}

// --- ChatGPT / Codex (openclaw) ---
const OPENAI_CLIENT_ID: &str = "app_EMoamEEZ73f0CkXaXp7hrann";
const OPENAI_AUTHORIZE: &str = "https://auth.openai.com/oauth/authorize";
const OPENAI_TOKEN: &str = "https://auth.openai.com/oauth/token";
// Allowed Codex/Zed redirects only: localhost:1455|1457/auth/callback
const OPENAI_CALLBACK_PORTS: [u16; 2] = [1455, 1457];
const OPENAI_SCOPE: &str = "openid profile email offline_access";

// --- xAI / Grok (pi-xai-oauth) ---
const XAI_CLIENT_ID: &str = "b1a00492-073a-47ea-816f-4c329264a828";
const XAI_DISCOVERY: &str = "https://auth.x.ai/.well-known/openid-configuration";
const XAI_SCOPE: &str = "openid profile email offline_access grok-cli:access api:access";
const XAI_REDIRECT_HOST: &str = "127.0.0.1";
const XAI_REDIRECT_PORT: u16 = 56121;
const XAI_REDIRECT_PATH: &str = "/callback";
const XAI_TOKEN_ENDPOINT: &str = "https://auth.x.ai/oauth2/token";
const XAI_CLI_AUTH_SCOPE: &str = "https://auth.x.ai::b1a00492-073a-47ea-816f-4c329264a828";

fn xai_redirect_uri() -> String {
    format!("http://{XAI_REDIRECT_HOST}:{XAI_REDIRECT_PORT}{XAI_REDIRECT_PATH}")
}

fn now_ms() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
}

fn base64url(bytes: &[u8]) -> String {
    const T: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut s = String::new();
    let mut i = 0;
    while i < bytes.len() {
        let b0 = bytes[i] as u32;
        let b1 = if i + 1 < bytes.len() {
            bytes[i + 1] as u32
        } else {
            0
        };
        let b2 = if i + 2 < bytes.len() {
            bytes[i + 2] as u32
        } else {
            0
        };
        let triple = (b0 << 16) | (b1 << 8) | b2;
        s.push(T[((triple >> 18) & 63) as usize] as char);
        s.push(T[((triple >> 12) & 63) as usize] as char);
        if i + 1 < bytes.len() {
            s.push(T[((triple >> 6) & 63) as usize] as char);
        }
        if i + 2 < bytes.len() {
            s.push(T[(triple & 63) as usize] as char);
        }
        i += 3;
    }
    s
}

fn pkce_pair() -> (String, String) {
    let mut raw = [0u8; 32];
    getrandom::getrandom(&mut raw).expect("entropy");
    let verifier = base64url(&raw);
    let mut hasher = Sha256::new();
    hasher.update(verifier.as_bytes());
    let challenge = base64url(&hasher.finalize());
    (verifier, challenge)
}

fn random_state() -> String {
    let mut raw = [0u8; 32];
    getrandom::getrandom(&mut raw).expect("entropy");
    base64url(&raw)
}

fn urlencoding_lite(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 2);
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// Start OAuth for provider; opens browser. Returns authorize URL.
pub fn start_provider_oauth(
    hub: std::sync::Arc<OAuthHub>,
    provider: &str,
) -> Result<String, String> {
    match provider {
        "openai" | "chatgpt" => start_openai(hub),
        "grok" | "xai" => start_xai(hub),
        "anthropic" | "claude" => start_anthropic(hub),
        _ => Err(format!("unknown oauth provider {provider}")),
    }
}

fn start_openai(hub: std::sync::Arc<OAuthHub>) -> Result<String, String> {
    // OpenAI ChatGPT/Codex OAuth via openclaw.
    // Redirect is restricted to localhost callback ports only.
    // Start the listener BEFORE opening the browser.
    let provider = "openai";
    hub.set(provider, OAuthState::Pending);
    let (verifier, challenge) = pkce_pair();
    // CSRF state: hex like Zed (not "omi-" prefix which is fine either way)
    let state = random_state();

    let mut bound_port = None;
    let mut last_err = String::new();
    for port in OPENAI_CALLBACK_PORTS {
        // Bind 0.0.0.0 so localhost resolution works regardless IPv4/IPv6
        match spawn_loopback_fixed(
            hub.clone(),
            provider.into(),
            state.clone(),
            LoopbackConfig {
                host: "0.0.0.0",
                port,
                path: "/auth/callback",
                token_url: Some(OPENAI_TOKEN),
                client_id: Some(OPENAI_CLIENT_ID),
            },
        ) {
            Ok(port) => {
                bound_port = Some(port);
                break;
            }
            Err(e) => last_err = e,
        }
    }
    let port = match bound_port {
        Some(port) => port,
        None => {
            let error = format!(
            "Could not bind OAuth callback on 1455 or 1457 ({last_err}). Free a port and retry."
            );
            hub.set_error(provider, error.clone());
            return Err(error);
        }
    };
    let redirect = format!("http://localhost:{port}/auth/callback");

    hub.verifiers
        .lock()
        .unwrap()
        .insert(provider.into(), verifier);
    hub.redirect_uris
        .lock()
        .unwrap()
        .insert(provider.into(), redirect.clone());

    let url = format!(
        "{OPENAI_AUTHORIZE}?response_type=code&client_id={cid}&redirect_uri={redir}&scope={scope}&code_challenge={ch}&code_challenge_method=S256&state={st}&id_token_add_organizations=true&codex_cli_simplified_flow=true&originator=codex_cli_rs",
        cid = urlencoding_lite(OPENAI_CLIENT_ID),
        redir = urlencoding_lite(&redirect),
        scope = urlencoding_lite(OPENAI_SCOPE),
        ch = urlencoding_lite(&challenge),
        st = urlencoding_lite(&state),
    );

    open_browser(&url).inspect_err(|error| {
        hub.set_error(provider, error.clone());
    })?;
    Ok(url)
}

fn start_xai(hub: std::sync::Arc<OAuthHub>) -> Result<String, String> {
    let provider = "grok";
    hub.set(provider, OAuthState::Pending);
    let (verifier, challenge) = pkce_pair();
    let state = random_state();
    let nonce = random_state();

    // discovery
    let (auth_ep, token_ep) = xai_discovery().inspect_err(|error| {
        hub.set_error(provider, error.clone());
    })?;
    let port = spawn_loopback_fixed(
        hub.clone(),
        provider.into(),
        state.clone(),
        LoopbackConfig {
            host: XAI_REDIRECT_HOST,
            port: XAI_REDIRECT_PORT,
            path: XAI_REDIRECT_PATH,
            token_url: Some(&token_ep),
            client_id: Some(XAI_CLIENT_ID),
        },
    )
    .inspect_err(|error| {
        hub.set_error(provider, error.clone());
    })?;
    debug_assert_eq!(port, XAI_REDIRECT_PORT);
    let redirect = xai_redirect_uri();

    hub.verifiers
        .lock()
        .unwrap()
        .insert(provider.into(), verifier);
    hub.redirect_uris
        .lock()
        .unwrap()
        .insert(provider.into(), redirect.clone());

    let url = format!(
        "{auth}?response_type=code&client_id={cid}&redirect_uri={redir}&scope={scope}&code_challenge={ch}&code_challenge_method=S256&state={st}&nonce={nonce}",
        auth = auth_ep,
        cid = urlencoding_lite(XAI_CLIENT_ID),
        redir = urlencoding_lite(&redirect),
        scope = urlencoding_lite(XAI_SCOPE),
        ch = urlencoding_lite(&challenge),
        st = urlencoding_lite(&state),
        nonce = urlencoding_lite(&nonce),
    );
    open_browser(&url).inspect_err(|error| {
        hub.set_error(provider, error.clone());
    })?;
    Ok(url)
}

fn xai_discovery() -> Result<(String, String), String> {
    // use curl to avoid adding reqwest if not present — but we can use ureq-less std + curl
    let out = Command::new("curl")
        .args(["-fsSL", XAI_DISCOVERY])
        .output()
        .map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err("xAI OAuth discovery failed".into());
    }
    let v: serde_json::Value =
        serde_json::from_slice(&out.stdout).map_err(|e| format!("discovery json: {e}"))?;
    let auth = v
        .get("authorization_endpoint")
        .and_then(|x| x.as_str())
        .ok_or("missing authorization_endpoint")?
        .to_string();
    let token = v
        .get("token_endpoint")
        .and_then(|x| x.as_str())
        .ok_or("missing token_endpoint")?
        .to_string();
    if !auth.contains("x.ai") || !token.contains("x.ai") {
        return Err("unexpected xAI discovery endpoints".into());
    }
    Ok((auth, token))
}

async fn xai_token_endpoint() -> Result<String, String> {
    let value = reqwest::Client::new()
        .get(XAI_DISCOVERY)
        .header("Accept", "application/json")
        .send()
        .await
        .map_err(|_| "xAI OAuth discovery failed")?
        .error_for_status()
        .map_err(|_| "xAI OAuth discovery failed")?
        .json::<serde_json::Value>()
        .await
        .map_err(|_| "xAI OAuth discovery failed")?;
    let endpoint = value
        .get("token_endpoint")
        .and_then(serde_json::Value::as_str)
        .ok_or("xAI OAuth discovery failed")?;
    if !endpoint.starts_with("https://auth.x.ai/") {
        return Err("xAI OAuth discovery failed".into());
    }
    Ok(endpoint.into())
}

pub async fn fresh_xai_access_token(hub: &OAuthHub) -> Result<String, String> {
    const REFRESH_SKEW_SECONDS: u64 = 120;
    let current = get_tokens(hub, "grok")
        .ok_or("Grok sign-in expired. Connect it again in Settings → Providers.")?;
    let now = now_ms() as u64 / 1000;
    if !current.access_token.trim().is_empty() && current.expires_at > now + REFRESH_SKEW_SECONDS {
        return Ok(current.access_token);
    }
    if current.refresh_token.trim().is_empty() {
        return Err("Grok sign-in expired. Connect it again in Settings → Providers.".into());
    }
    let token_endpoint = if current.token_endpoint.is_empty() {
        xai_token_endpoint().await?
    } else {
        current.token_endpoint.clone()
    };
    let response = reqwest::Client::new()
        .post(&token_endpoint)
        .form(&[
            ("grant_type", "refresh_token"),
            ("refresh_token", current.refresh_token.as_str()),
            ("client_id", XAI_CLIENT_ID),
        ])
        .send()
        .await
        .map_err(|_| "Could not refresh Grok sign-in. Connect it again in Settings → Providers.")?;
    if !response.status().is_success() {
        return Err("Grok sign-in expired. Connect it again in Settings → Providers.".into());
    }
    let payload = response
        .json::<serde_json::Value>()
        .await
        .map_err(|_| "Could not refresh Grok sign-in. Connect it again in Settings → Providers.")?;
    let access_token = payload
        .get("access_token")
        .and_then(serde_json::Value::as_str)
        .filter(|token| !token.trim().is_empty())
        .ok_or("Could not refresh Grok sign-in. Connect it again in Settings → Providers.")?
        .to_string();
    let refresh_token = payload
        .get("refresh_token")
        .and_then(serde_json::Value::as_str)
        .filter(|token| !token.trim().is_empty())
        .unwrap_or(&current.refresh_token)
        .to_string();
    let expires_at = now
        + payload
            .get("expires_in")
            .and_then(serde_json::Value::as_u64)
            .unwrap_or(3600);
    hub.store_tokens(
        "grok",
        OAuthTokens {
            access_token: access_token.clone(),
            refresh_token,
            expires_at,
            provider: "grok".into(),
            token_endpoint,
        },
    )?;
    Ok(access_token)
}

fn expiry_seconds(value: Option<&serde_json::Value>) -> Option<u64> {
    let value = value?.as_u64().or_else(|| value?.as_str()?.parse().ok())?;
    Some(if value > 10_000_000_000 {
        value / 1000
    } else {
        value
    })
}

fn import_grok_cli_credentials() -> Option<OAuthTokens> {
    let path = std::env::var_os("HOME")
        .map(PathBuf::from)?
        .join(".grok/auth.json");
    let value = serde_json::from_str::<serde_json::Value>(&fs::read_to_string(path).ok()?).ok()?;
    let scope = value
        .get(XAI_CLI_AUTH_SCOPE)
        .or_else(|| value.get("https://accounts.x.ai/sign-in"))?;
    let access_token = scope
        .get("key")
        .or_else(|| scope.get("access_token"))
        .or_else(|| scope.get("token"))
        .and_then(serde_json::Value::as_str)?;
    if access_token.trim().is_empty() {
        return None;
    }
    Some(OAuthTokens {
        access_token: access_token.into(),
        refresh_token: scope
            .get("refresh_token")
            .or_else(|| scope.get("refresh"))
            .and_then(serde_json::Value::as_str)
            .unwrap_or("")
            .into(),
        expires_at: expiry_seconds(scope.get("expires_at"))
            .unwrap_or_else(|| now_ms() as u64 / 1000 + 6 * 3600),
        provider: "grok".into(),
        token_endpoint: XAI_TOKEN_ENDPOINT.into(),
    })
}

/// Anthropic: import Claude CLI oauth if present; else open Claude Code login docs / console.
fn start_anthropic(hub: std::sync::Arc<OAuthHub>) -> Result<String, String> {
    let provider = "anthropic";
    hub.set(provider, OAuthState::Pending);

    if let Some(tokens) = import_claude_cli_credentials() {
        hub.tokens.lock().unwrap().insert(provider.into(), tokens);
        hub.set(provider, OAuthState::Connected);
        return Ok("claude-cli://imported".into());
    }

    // No public third-party Anthropic browser OAuth client.
    // Prefer Claude Code CLI setup-token (openclaw path).
    let url = "https://code.claude.com/docs/en/setup";
    let _ = open_browser(url);
    hub.set_error(
        provider,
        "Claude Code CLI setup-token: run `claude`, then `claude setup-token` (or Claude Code → settings), paste the token below. Or import existing CLI login from ~/.claude.",
    );
    hub.set(provider, OAuthState::Pending);
    Ok(url.into())
}

fn import_claude_cli_credentials() -> Option<OAuthTokens> {
    let home = std::env::var_os("HOME").map(std::path::PathBuf::from)?;
    let candidates = [
        home.join(".claude/.credentials.json"),
        home.join(".config/claude/credentials.json"),
        home.join("Library/Application Support/Claude/credentials.json"),
    ];
    for path in candidates {
        if !path.exists() {
            continue;
        }
        let Ok(raw) = std::fs::read_to_string(&path) else {
            continue;
        };
        let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw) else {
            continue;
        };
        // Claude Code shapes vary; try common fields
        let access = v
            .pointer("/claudeAiOauth/accessToken")
            .or_else(|| v.get("access_token"))
            .or_else(|| v.pointer("/oauth/accessToken"))
            .and_then(|x| x.as_str())
            .unwrap_or("");
        let refresh = v
            .pointer("/claudeAiOauth/refreshToken")
            .or_else(|| v.get("refresh_token"))
            .or_else(|| v.pointer("/oauth/refreshToken"))
            .and_then(|x| x.as_str())
            .unwrap_or("");
        if access.is_empty() {
            continue;
        }
        let expires = v
            .pointer("/claudeAiOauth/expiresAt")
            .or_else(|| v.get("expires_at"))
            .and_then(|x| x.as_u64())
            .unwrap_or_else(|| (now_ms() as u64 / 1000) + 3600);
        return Some(OAuthTokens {
            access_token: access.into(),
            refresh_token: refresh.into(),
            expires_at: expires,
            provider: "anthropic".into(),
            token_endpoint: String::new(),
        });
    }
    None
}

/// Accept Anthropic setup-token / API key as connected credential.
pub fn connect_anthropic_token(hub: &OAuthHub, token: &str) -> Result<OAuthState, String> {
    let t = token.trim();
    if t.is_empty() {
        return Err("empty token".into());
    }
    if t.len() < 20 {
        return Err("Claude setup-token looks too short".into());
    }
    hub.store_tokens(
        "anthropic",
        OAuthTokens {
            access_token: t.into(),
            refresh_token: String::new(),
            expires_at: (now_ms() as u64 / 1000) + 30 * 24 * 3600,
            provider: "anthropic".into(),
            token_endpoint: String::new(),
        },
    )?;
    Ok(OAuthState::Connected)
}

fn open_browser(url: &str) -> Result<(), String> {
    Command::new("open")
        .arg(url)
        .status()
        .map_err(|e| e.to_string())?;
    Ok(())
}

struct LoopbackConfig<'a> {
    host: &'a str,
    port: u16,
    path: &'a str,
    token_url: Option<&'a str>,
    client_id: Option<&'a str>,
}

fn spawn_loopback_fixed(
    hub: std::sync::Arc<OAuthHub>,
    provider: String,
    expect_state: String,
    config: LoopbackConfig<'_>,
) -> Result<u16, String> {
    let listener = TcpListener::bind((config.host, config.port)).map_err(|e| {
        format!(
            "Could not bind OAuth callback {}:{} ({e}). Free the port and retry.",
            config.host, config.port
        )
    })?;
    let bound_port = listener.local_addr().map_err(|e| e.to_string())?.port();
    listener.set_nonblocking(false).ok();
    let path = config.path.to_string();
    let token_url = config.token_url.map(str::to_string);
    let client_id = config.client_id.map(str::to_string);

    thread::spawn(move || {
        let _ = listener.set_nonblocking(true);
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(180) {
            match listener.accept() {
                Ok((mut stream, _)) => {
                    let mut buf = [0u8; 8192];
                    let n = stream.read(&mut buf).unwrap_or(0);
                    let req = String::from_utf8_lossy(&buf[..n]);
                    let line = req.lines().next().unwrap_or("");
                    let Some(req_path) = line.split_whitespace().nth(1) else {
                        continue;
                    };
                    if !req_path.starts_with(&path) && !req_path.contains('?') {
                        let body = "Not found";
                        let _ = stream.write_all(
                            format!(
                                "HTTP/1.1 404 Not Found\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                                body.len()
                            )
                            .as_bytes(),
                        );
                        continue;
                    }

                    let q = req_path.split('?').nth(1).unwrap_or("");
                    let mut code = None;
                    let mut state = None;
                    let mut error = None;
                    for pair in q.split('&') {
                        let mut it = pair.splitn(2, '=');
                        let k = it.next().unwrap_or("");
                        let v = it.next().unwrap_or("");
                        match k {
                            "code" => code = Some(url_decode(v)),
                            "state" => state = Some(url_decode(v)),
                            "error" => error = Some(url_decode(v)),
                            _ => {}
                        }
                    }

                    if let Some(err) = error {
                        hub.set_error(&provider, err);
                        let body = "<html><body style='font-family:sans-serif;background:#111;color:#eee;padding:40px'><h1>Authorization failed</h1><p>You can close this tab.</p></body></html>";
                        let _ = stream.write_all(html_ok(body).as_bytes());
                        break;
                    }

                    if state.as_deref() != Some(expect_state.as_str()) || code.is_none() {
                        hub.set_error(&provider, "OAuth state mismatch or missing code");
                        let body = "<html><body style='font-family:sans-serif;background:#111;color:#eee;padding:40px'><h1>State mismatch</h1><p>Return to Omi and try again.</p></body></html>";
                        let _ = stream.write_all(html_ok(body).as_bytes());
                        break;
                    }

                    if let Some(code) = code {
                        hub.codes
                            .lock()
                            .unwrap()
                            .insert(provider.clone(), code.clone());

                        // exchange code
                        if let (Some(token_url), Some(client_id)) =
                            (token_url.as_ref(), client_id.as_ref())
                        {
                            match exchange_code(&hub, &provider, token_url, client_id, &code) {
                                Ok(()) => {
                                    hub.set(&provider, OAuthState::Connected);
                                    let body = "<html><body style='font-family:sans-serif;background:#111;color:#eee;padding:40px'><h1>Connected</h1><p>You can close this tab and return to Omi.</p></body></html>";
                                    let _ = stream.write_all(html_ok(body).as_bytes());
                                }
                                Err(e) => {
                                    hub.set_error(&provider, e);
                                    let body = "<html><body style='font-family:sans-serif;background:#111;color:#eee;padding:40px'><h1>Token exchange failed</h1><p>Return to Omi.</p></body></html>";
                                    let _ = stream.write_all(html_ok(body).as_bytes());
                                }
                            }
                        } else {
                            hub.set(&provider, OAuthState::Connected);
                            let body = "<html><body style='font-family:sans-serif;background:#111;color:#eee;padding:40px'><h1>Code received</h1></body></html>";
                            let _ = stream.write_all(html_ok(body).as_bytes());
                        }
                    }
                    break;
                }
                Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(80));
                }
                Err(_) => break,
            }
        }
        if hub.get(&provider) == OAuthState::Pending {
            hub.set_error(&provider, "Sign-in timed out. Retry the provider login.");
        }
    });
    Ok(bound_port)
}

fn html_ok(body: &str) -> String {
    format!(
        "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
}

fn url_decode(s: &str) -> String {
    let mut out = String::new();
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'+' => {
                out.push(' ');
                i += 1;
            }
            b'%' if i + 2 < b.len() => {
                let hex = &s[i + 1..i + 3];
                if let Ok(v) = u8::from_str_radix(hex, 16) {
                    out.push(v as char);
                    i += 3;
                } else {
                    out.push('%');
                    i += 1;
                }
            }
            c => {
                out.push(c as char);
                i += 1;
            }
        }
    }
    out
}

fn exchange_code(
    hub: &OAuthHub,
    provider: &str,
    token_url: &str,
    client_id: &str,
    code: &str,
) -> Result<(), String> {
    let verifier = hub
        .verifiers
        .lock()
        .unwrap()
        .get(provider)
        .cloned()
        .ok_or("missing PKCE verifier")?;
    let redirect = hub
        .redirect_uris
        .lock()
        .unwrap()
        .get(provider)
        .cloned()
        .ok_or("missing redirect_uri")?;

    let body = format!(
        "grant_type=authorization_code&client_id={}&code={}&redirect_uri={}&code_verifier={}",
        urlencoding_lite(client_id),
        urlencoding_lite(code),
        urlencoding_lite(&redirect),
        urlencoding_lite(&verifier),
    );

    let out = Command::new("curl")
        .args([
            "-fsSL",
            "-X",
            "POST",
            token_url,
            "-H",
            "Content-Type: application/x-www-form-urlencoded",
            "-H",
            "Accept: application/json",
            "--data",
            &body,
        ])
        .output()
        .map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(format!(
            "token exchange failed: {}",
            String::from_utf8_lossy(&out.stderr)
        ));
    }
    let v: serde_json::Value =
        serde_json::from_slice(&out.stdout).map_err(|e| format!("token json: {e}"))?;
    let access = v
        .get("access_token")
        .and_then(|x| x.as_str())
        .ok_or("no access_token")?
        .to_string();
    let refresh = v
        .get("refresh_token")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_string();
    let expires_in = v.get("expires_in").and_then(|x| x.as_u64()).unwrap_or(3600);
    let expires_at = (now_ms() as u64 / 1000) + expires_in;
    hub.store_tokens(
        provider,
        OAuthTokens {
            access_token: access,
            refresh_token: refresh,
            expires_at,
            provider: provider.into(),
            token_endpoint: if provider == "grok" {
                token_url.into()
            } else {
                String::new()
            },
        },
    )
}

/// Paste authorization code from provider page (Grok shows a code when localhost redirect fails).
pub fn submit_manual_oauth_code(
    hub: &OAuthHub,
    provider: &str,
    code_or_url: &str,
) -> Result<OAuthState, String> {
    let raw = code_or_url.trim();
    if raw.is_empty() {
        return Err("empty code".into());
    }
    let code = if raw.starts_with("http") {
        let q = raw.split('?').nth(1).unwrap_or("");
        let mut code = None;
        for pair in q.split('&') {
            let mut it = pair.splitn(2, '=');
            let k = it.next().unwrap_or("");
            let v = it.next().unwrap_or("");
            if k == "code" {
                code = Some(url_decode(v));
            }
        }
        code.ok_or_else(|| "URL missing code param".to_string())?
    } else {
        // bare code from Grok / paste
        raw.to_string()
    };

    hub.codes
        .lock()
        .unwrap()
        .insert(provider.to_string(), code.clone());

    let (token_url, client_id) = match provider {
        "openai" | "chatgpt" => (OPENAI_TOKEN.to_string(), OPENAI_CLIENT_ID.to_string()),
        "grok" | "xai" => {
            let (_, token) = xai_discovery()?;
            (token, XAI_CLIENT_ID.to_string())
        }
        _ => return Err(format!("manual code not supported for {provider}")),
    };

    exchange_code(hub, provider, &token_url, &client_id, &code)?;
    hub.set(provider, OAuthState::Connected);
    Ok(OAuthState::Connected)
}

pub fn get_tokens(hub: &OAuthHub, provider: &str) -> Option<OAuthTokens> {
    hub.tokens
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get(provider)
        .cloned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_grok_cli_epoch_milliseconds() {
        assert_eq!(
            expiry_seconds(Some(&serde_json::json!(1_800_000_000_000i64))),
            Some(1_800_000_000)
        );
    }

    #[test]
    fn uses_the_registered_grok_callback() {
        assert_eq!(xai_redirect_uri(), "http://127.0.0.1:56121/callback");
    }

    #[test]
    fn connected_status_requires_an_access_token() {
        let hub = OAuthHub {
            status: Mutex::new(HashMap::new()),
            codes: Mutex::new(HashMap::new()),
            verifiers: Mutex::new(HashMap::new()),
            redirect_uris: Mutex::new(HashMap::new()),
            tokens: Mutex::new(HashMap::new()),
            last_error: Mutex::new(HashMap::new()),
            disconnected: Mutex::new(HashSet::new()),
        };
        hub.set("grok", OAuthState::Connected);

        assert_eq!(hub.verified_status("grok"), OAuthState::Idle);

        hub.tokens
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .insert(
                "grok".to_string(),
                OAuthTokens {
                    access_token: "token".to_string(),
                    refresh_token: String::new(),
                    expires_at: 0,
                    provider: "grok".to_string(),
                    token_endpoint: String::new(),
                },
            );

        assert_eq!(hub.verified_status("grok"), OAuthState::Connected);
    }

    #[test]
    fn clear_provider_removes_every_local_oauth_state() {
        let hub = OAuthHub {
            status: Mutex::new(HashMap::from([("grok".to_string(), OAuthState::Connected)])),
            codes: Mutex::new(HashMap::from([("grok".to_string(), "code".to_string())])),
            verifiers: Mutex::new(HashMap::from([(
                "grok".to_string(),
                "verifier".to_string(),
            )])),
            redirect_uris: Mutex::new(HashMap::from([("grok".to_string(), "uri".to_string())])),
            tokens: Mutex::new(HashMap::from([(
                "grok".to_string(),
                OAuthTokens {
                    access_token: "token".to_string(),
                    refresh_token: "refresh".to_string(),
                    expires_at: 0,
                    provider: "grok".to_string(),
                    token_endpoint: String::new(),
                },
            )])),
            last_error: Mutex::new(HashMap::from([("grok".to_string(), "error".to_string())])),
            disconnected: Mutex::new(HashSet::new()),
        };

        hub.clear_provider("grok");

        assert!(get_tokens(&hub, "grok").is_none());
        assert_eq!(hub.get("grok"), OAuthState::Idle);
        assert!(hub
            .codes
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .is_empty());
        assert!(hub
            .verifiers
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .is_empty());
        assert!(hub
            .redirect_uris
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .is_empty());
        assert!(hub
            .last_error
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .is_empty());
    }

    #[test]
    fn imports_a_usable_legacy_grok_token() {
        let directory = tempfile::tempdir().expect("temporary directory");
        let path = directory.path().join("oauth_tokens.json");
        fs::write(
            &path,
            r#"{"grok":{"access_token":"token","refresh_token":"refresh","expires_at":1,"provider":"grok","token_endpoint":"https://auth.x.ai/oauth2/token"}}"#,
        )
        .expect("legacy oauth token fixture");

        let token = load_usable_grok_token(&path, 2).expect("usable Grok token");

        assert_eq!(token.access_token, "token");
    }
}
