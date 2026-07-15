# INV-AGENT-1: No implicit agent authority

**Status:** locked
**Statement:** Omi Desktop currently has no autonomous agent runtime. A provider response may produce text and persisted local memory, but it cannot execute tools, mutate external systems, or schedule work without an explicit Tauri command and user action.

## MUST NOT

- Treat model output as authority to invoke a native command.
- Run unattended provider-backed tools or background agent loops.
- Persist an external action as completed without an explicit local command receipt.

## Surfaces

- `desktop/tauri-app/src-tauri/src/lib.rs`
- `desktop/tauri-app/src-tauri/src/backend_bridge.rs`
- `desktop/tauri-app/src-tauri/src/memory/assist.rs`
- `desktop/tauri-app/src/lib/tauri.ts`

## Guard

`cargo test` and the Tauri command-contract check cover the local command boundary. Any future agent or tool runtime must add behavioral authorization tests before it is enabled.

## PR rule

Name `INV-AGENT-1` when adding provider-backed actions or a new native tool boundary.
