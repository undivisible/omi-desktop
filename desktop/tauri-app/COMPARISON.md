# Omi Desktop coverage

## Implemented

- Svelte workspace with onboarding, chat, conversations, tasks, goals, insights, focus, context, settings, and help.
- Local gbrain-backed SQLite memory, workspace scanning, graph rendering, notes, and persisted chat threads.
- Direct user-configured AI providers, model selection, streaming chat, and local assistant-result history.
- Capture controls, live notes, meeting detection, transcripts, Rewind timeline, local exports, and the macOS notch.
- Local BLE discovery, connection, standard reads, storage flows, and Wi-Fi setup where the host adapter supports them.
- Generated Tauri iOS and Android targets that share the frontend and Rust command layer.

## Intentionally outside this fork

- Managed cloud LLM routing, billing, metering, and server-authorized tool execution.
- Cloud synchronization as the authoritative memory store.
- Hosted service deployment, mobile-native source trees, and non-Tauri desktop implementations.

## Remaining validation boundaries

- Physical-device BLE protocol coverage.
- Operating-system permission coverage for capture and screen recording.
- Provider OAuth and credentials against real accounts.
- Signed/notarized release packaging.

## Gates

```sh
bun run check
bun run check:contracts
bun test
bun run build
cd src-tauri && cargo check && cargo test
```

See [../../docs/architecture.md](../../docs/architecture.md) for the execution and data-flow map.
