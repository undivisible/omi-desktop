//! Playwright MCP Bridge extension relay management.
//! Spawns `npx @playwright/mcp@latest --extension` as a subprocess so the
//! installed Chrome extension can connect to it via WebSocket CDP relay.

use std::process::{Child, Command, Stdio};
use std::sync::{Mutex, OnceLock};

struct RelayState {
    child: Option<Child>,
}

static RELAY: OnceLock<Mutex<RelayState>> = OnceLock::new();

fn relay() -> &'static Mutex<RelayState> {
    RELAY.get_or_init(|| Mutex::new(RelayState { child: None }))
}

/// Start the Playwright MCP server in extension mode.
/// The extension connects to the relay WebSocket exposed by this server.
pub fn start_relay() -> Result<(), String> {
    let mut state = relay().lock().map_err(|e| e.to_string())?;
    if state.child.is_some() {
        if let Some(ref mut child) = state.child {
            match child.try_wait() {
                Ok(Some(_)) => {
                    state.child = None;
                }
                Ok(None) => return Ok(()),
                Err(_) => {
                    state.child = None;
                }
            }
        }
    }

    let child = Command::new("npx")
        .arg("@playwright/mcp@latest")
        .arg("--extension")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| {
            format!(
                "Failed to start Playwright MCP relay: {e}. Make sure Node.js/npx is installed."
            )
        })?;

    state.child = Some(child);
    Ok(())
}

/// Stop the relay server if running.
pub fn stop_relay() -> Result<(), String> {
    let mut state = relay().lock().map_err(|e| e.to_string())?;
    if let Some(ref mut child) = state.child {
        let _ = child.kill();
        let _ = child.wait();
    }
    state.child = None;
    Ok(())
}

/// Check if the relay server process is alive.
pub fn relay_alive() -> bool {
    let mut state = match relay().lock() {
        Ok(s) => s,
        Err(_) => return false,
    };
    if let Some(ref mut child) = state.child {
        match child.try_wait() {
            Ok(None) => return true,
            _ => {
                state.child = None;
                return false;
            }
        }
    }
    false
}
