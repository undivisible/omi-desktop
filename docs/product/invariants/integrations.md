# INV-INT-1: Explicit local connector state

**Status:** locked
**Statement:** Connectors and providers are local desktop integrations. A connected state must derive from saved credentials or an explicit successful local flow, never from a hardcoded UI flag.

## MUST NOT

- Claim that a provider is connected without the credential state that backs it.
- Put connector credentials in frontend state or memory content.
- Use an opaque web-automation heuristic when a provider protocol or local import is available.

## Surfaces

- `desktop/tauri-app/src-tauri/src/oauth.rs`
- `desktop/tauri-app/src-tauri/src/gmail.rs`
- `desktop/tauri-app/src-tauri/src/scan.rs`
- `desktop/tauri-app/src/lib/components/settings/`

## Guard

`cargo test`, `bun test`, and the provider-model tests cover the saved-state and model-selection path.

## PR rule

Name `INV-INT-1` when changing connector credentials, imports, or readiness state.
