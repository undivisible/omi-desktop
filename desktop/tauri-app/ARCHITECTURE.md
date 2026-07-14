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
  Context --> Suggestions["ranked Suggested now events"]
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

Current providers are direct user-configured routes. Gemini has its own `generateContent` adapter; OpenAI-compatible and Anthropic routes use their respective protocol handling. The selector merges a small local provider catalog with each connected provider's `/models` response, so OAuth-backed Grok remains usable when discovery is unavailable. Keys are supplied from the desktop configuration/key storage path. The app does not currently reproduce upstream's managed gateway, service authorization, metering, or unattended external tool execution.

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

The current graph source is local first, with a cloud fallback only when the local graph is the initial bootstrap seed. The rendered force simulation is bounded to 120 nodes and excludes edges outside that visible set, so large imported graphs cannot lock the desktop UI. It is not a bidirectional reconciliation system. Focus is local session tracking; it is not yet a task-linked productivity model. Automation UI is intentionally absent, while deterministic local task, insight, briefing, and goal helpers remain available through the command layer.

## Proactive surfaces

```mermaid
flowchart LR
  Tasks["incomplete tasks"] --> Rank["proactive::list"]
  Insights["unread, confident insights"] --> Rank
  Calendar["imported calendar pages"] --> Rank
  Rank --> Command["list_proactive_events"]
  Command --> Cards["Suggested now cards"]
  Briefing["consent-gated morning briefing"] --> Notch["notch and home briefing"]
```

`proactive::list` is read-only. It ranks overdue/near-due or high-priority tasks, unread high-confidence insights, and active or next-day calendar events; only the top six are exposed. It does not schedule work, call providers, or execute tools. The existing briefing remains the opt-in scheduled surface.

## Platform boundary

```mermaid
flowchart LR
  Shared["Svelte + Rust memory, chat, settings"] --> Mac["macOS: notch, CoreAudio, BLE, screen capture"]
  Shared --> Mobile["iOS/Android generated Tauri targets"]
  Shared --> Other["other desktop targets: shared commands only"]
```

macOS-specific paths must fail clearly or be hidden on unsupported platforms. The notch uses the native macOS window frame and status level so its content can occupy the area adjacent to the hardware notch; other targets retain normal window positioning. User-agent detection may choose layout only; capability decisions belong in Rust.

## Fork branch reconciliation

The fork retains every source branch. They are evidence and rollback points, not branches to merge as snapshots. Current `main` reconciles their portable behavior feature-by-feature.

| Source branch | Reconciled Tauri surface | Current disposition |
| --- | --- | --- |
| `feat/currants-proactive` | ranked tasks, insights, and calendar `Suggested now` cards | ported in `codex/tauri-proactive-events` |
| `feat/meeting-stt-hud` | shared capture, meeting detection, persisted utterances, local meeting insights | already superseded on `main` |
| `feat/proactive-briefings` | consent-gated local briefing, Home/notch delivery | already superseded on `main` |
| `feat/tauri-mobile-runtime` | Android/iOS targets, mobile capture, capability gating, safe onboarding | already superseded on `main` |
| `tauri-app-latest` | original Tauri foundation, gbrain memory, local connectors | already incorporated and advanced on `main` |
| `upstream/rust-backend-auth` | `oauth.rs`, `keychain.rs` with OS-safe storage | already superseded on `main` |
| `upstream/rust-backend-cloud` | Gmail and Firestore clients with fractional Firestore value support | already superseded on `main` |
| `upstream/rust-backend-core` | split memory, profile, and scan modules | already superseded on `main` |
| `upstream/rust-backend-insight` | deterministic local insight engine | already superseded on `main`; direct unmanaged LLM path excluded |
| `upstream/rust-backend-media` | platform-gated capture, VAD, lifecycle persistence | already superseded on `main` |
| `upstream/rust-backend-system` | permission gates and dispatching global shortcuts | already superseded on `main` |

No reconciliation imports upstream Swift, Flutter, or Python service snapshots into the desktop target. It keeps the Tauri product as the authority and preserves upstream behavior only where it has a verified local equivalent.

## Verification boundary

The local commands `bun run check`, `bun run check:contracts`, `bun test`, `bun run build`, `cargo check`, and `cargo test` prove the implemented desktop surfaces. They do not prove hosted backend parity, physical BLE protocol parity, production permissions, or release packaging. Track those separately in `overview.md` and `COMPARISON.md`.
