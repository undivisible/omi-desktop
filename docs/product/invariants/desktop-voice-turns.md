# INV-VOICE-1: Rust owns capture lifecycle

**Status:** locked
**Statement:** The Rust capture and listening services own recording lifecycle and transcript finalization. Svelte controls and status views project that state; they do not create parallel recording state machines.

## MUST NOT

- Keep a second authoritative recording lifecycle in the frontend.
- Apply a stale capture callback to a later recording.
- Mark a transcript final before the capture service has finalized it.

## Surfaces

- `desktop/tauri-app/src-tauri/src/capture.rs`
- `desktop/tauri-app/src-tauri/src/listening.rs`
- `desktop/tauri-app/src-tauri/src/stt.rs`
- `desktop/tauri-app/src/lib/tauri.ts`

## Guard

`cargo test` covers capture and STT state; exercise the real capture path before changing microphone or screen-recording behavior.

## PR rule

Name `INV-VOICE-1` when changing capture lifecycle or transcript finalization.
