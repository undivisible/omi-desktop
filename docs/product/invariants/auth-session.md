# INV-AUTH-1: Local credential ownership

**Status:** locked
**Statement:** Desktop credentials are owned by the Rust auth and keychain boundary. The UI may display configured state, but it must not treat cached flags as a validated provider session.

## MUST NOT

- Expose a provider as ready when its usable credential is absent or rejected.
- Store provider secrets in frontend state, logs, or local memory content.
- Let a failed provider request clear unrelated provider credentials.

## Surfaces

- `desktop/tauri-app/src-tauri/src/auth_session.rs`
- `desktop/tauri-app/src-tauri/src/keychain.rs`
- `desktop/tauri-app/src-tauri/src/oauth.rs`
- `desktop/tauri-app/src/lib/chat-provider.ts`

## Guard

`cargo test` exercises the Rust auth/session paths. Provider UI changes also run `bun test` and `bun run check`.

## PR rule

Name `INV-AUTH-1` when changing credential storage, OAuth, or provider readiness.
