# INV-CHAT-1: One local conversation record

**Status:** locked
**Statement:** Chat, conversation detail, and the notch use the same local conversation store. The Rust conversation commands own durable thread and message changes; Svelte surfaces only project that state.

## MUST NOT

- Add a second persistent transcript store for a UI surface.
- Persist a local optimistic message outside the conversation command boundary.
- Treat a provider response as durable before the local conversation write succeeds.

## Surfaces

- `desktop/tauri-app/src-tauri/src/commands/conversations.rs`
- `desktop/tauri-app/src-tauri/src/memory/content.rs`
- `desktop/tauri-app/src-tauri/src/lib.rs`
- `desktop/tauri-app/src/lib/tauri.ts`
- `desktop/tauri-app/src/lib/components/Chat.svelte`
- `desktop/tauri-app/src/lib/components/Notch.svelte`

## Guard

`cargo test`, `bun test`, and `bun run check:contracts` cover the local storage and invoke boundary.

## PR rule

Name `INV-CHAT-1` when changing local conversation ownership or chat persistence.
