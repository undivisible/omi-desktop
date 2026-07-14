# Tauri product and pipeline map

This document describes the desktop target in this directory. Upstream Swift, Flutter, and hosted Python services remain reference implementations; they are not silently replaced by this Tauri app.

## Product map

```mermaid
flowchart LR
  User --> Svelte["Svelte 5 workspace"]
  Svelte --> Bridge["src/lib/tauri.ts"]
  Bridge --> Commands["Tauri commands"]
  Commands --> Memory["gbrain crate + SQLite"]
  Commands --> Capture["capture, scan, BLE, notch"]
  Commands --> Chat["chat completion"]
  Memory --> Context["context graph, notes, tasks, goals"]
  Capture --> Context
  Chat --> Context
  Context --> Svelte
```

`src/lib/tauri.ts` is the only frontend-native boundary. Rust command handlers live in `src-tauri/src/lib.rs`; memory persistence is split under `src-tauri/src/memory/` and uses the crates.io `gbrain` crate. The old external `rs_gbrain` connector discovery remains a compatibility surface, not the app memory engine.

## AI route

```mermaid
sequenceDiagram
  participant UI as Svelte chat/notch
  participant T as tauri.ts
  participant R as Rust chat_completion
  participant A as provider adapter
  participant M as local memory
  UI->>T: model, endpoint, key, messages
  T->>R: Tauri invoke
  R->>A: OpenAI-compatible, Anthropic, or Gemini request
  A-->>R: response or stream events
  R->>M: append user and assistant messages
  R-->>T: content and selected model
  T-->>UI: render response
```

Current providers are direct user-configured routes. Gemini has its own `generateContent` adapter; OpenAI-compatible and Anthropic routes use their respective protocol handling. Keys are supplied from the desktop configuration/key storage path. The app does not currently reproduce upstream's managed gateway, service authorization, metering, or unattended external tool execution.

## Memory and context

```mermaid
flowchart TD
  Scan["workspace scan"] --> GB["gbrain-backed local memory"]
  Chat["chat threads"] --> GB
  Capture["notes, transcripts, tasks, goals"] --> GB
  GB --> LocalGraph["local graph"]
  LocalGraph --> UI["Context graph"]
  Auth{"authenticated and local graph is bootstrap-only?"}
  LocalGraph --> Auth
  Auth -- yes --> Cloud["knowledge-graph API"]
  Cloud --> UI
  Auth -- no --> UI
```

The current graph source is local first, with a cloud fallback only when the local graph is the initial bootstrap seed. It is not a bidirectional reconciliation system. Focus is local session tracking; it is not yet a task-linked productivity model. Automation UI is intentionally absent, while deterministic local task, insight, briefing, and goal helpers remain available through the command layer.

## Platform boundary

```mermaid
flowchart LR
  Shared["Svelte + Rust memory, chat, settings"] --> Mac["macOS: notch, CoreAudio, BLE, screen capture"]
  Shared --> Mobile["iOS/Android generated Tauri targets"]
  Shared --> Other["other desktop targets: shared commands only"]
```

macOS-specific paths must fail clearly or be hidden on unsupported platforms. User-agent detection may choose layout only; capability decisions belong in Rust.

## Verification boundary

The local commands `bun run check`, `bun run check:contracts`, `bun test`, `bun run build`, `cargo check`, and `cargo test` prove the implemented desktop surfaces. They do not prove hosted backend parity, physical BLE protocol parity, production permissions, or release packaging. Track those separately in `overview.md` and `COMPARISON.md`.
