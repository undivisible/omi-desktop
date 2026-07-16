# Tauri product and pipeline map

This document describes the Tauri desktop product in this fork. For upstream comparison, see [COMPARISON.md](./COMPARISON.md). For the repo-level architecture note, see [../../docs/architecture.md](../../docs/architecture.md).

## Product map

```mermaid
flowchart LR
  User --> Svelte["Svelte 5 workspace"]
  Svelte --> Bridge["src/lib/tauri.ts"]
  Bridge --> Commands["Tauri commands"]
  Commands --> Memory["gbrain crate + SQLite"]
  Commands --> Capture["capture, scan, BLE, notch"]
  Commands --> Chat["chat completion + local_inference"]
  Memory --> Context["context graph, notes, tasks, goals"]
  Capture --> Context
  Chat --> Context
  Context --> Suggestions["ranked Suggested now events"]
  Context --> Svelte
```

`src/lib/tauri.ts` is the frontend-native boundary. Rust command handlers live in `src-tauri/src/lib.rs`; memory persistence is split under `src-tauri/src/memory/` and uses the crates.io `gbrain` crate.

## AI route

```mermaid
sequenceDiagram
  participant UI as Svelte chat/notch
  participant T as tauri.ts
  participant R as Rust chat / assistants / meeting
  participant A as rs_ai provider SDK
  participant RX as rotary (rx4 agent loop)
  participant L as local_inference
  participant M as local memory
  UI->>T: model, endpoint, key, messages, engine
  T->>R: Tauri invoke
  alt engine = direct (default)
    R->>A: role-preserving BYOK request
    A-->>R: response or stream events
  else engine = rotary
    R->>RX: RotaryEngine.prompt_stream
    RX->>RX: agent loop with tools + cu_* if computer use
    RX-->>R: streamed deltas + tool calls via events
  else Local path
    R->>L: platform on-device model
    L-->>R: extracted text or insight
  end
  R->>M: append user and assistant messages
  R-->>T: content and selected model
  T-->>UI: render response
```

Current providers use `rs_ai` for role-preserving BYOK routing. The selector combines each provider's `/models` response with the SDK-owned xAI OAuth catalog, so authenticated Grok remains usable without treating an OAuth token as an API key. Keys are supplied from the desktop configuration/key storage path.

Local model inference is centralized in `src-tauri/src/local_inference.rs` and used by proactive assistants and meeting insight classification:
- macOS/iOS → Apple Foundation Models
- Windows → Phi Silica
- Android → Gemini Nano (JVM via Tauri `wry` Android dispatch + `com.rs_ai.GeminiNanoBridge`)
- Linux → unavailable

The app does not include a managed gateway, service authorization, metering, or unattended external tool execution.

The rotary engine (`src-tauri/src/rotary_engine.rs`) wraps rx4's `Agent` as the agent harness for omi. When the `engine` setting is `"rotary"`, `chat_completion` routes through `RotaryEngine` instead of the direct `backend_bridge` path. The rotary agent loop provides tool execution, session persistence, memory extraction, insight generation, and skill creation. Streaming is emitted via `chat-stream` Tauri events (MessageDelta and ToolCall events). When `computerUseEnabled` is true, the rotary agent registers rx4's `cu_*` computer-use tools and switches to `Scope::ComputerUse`, giving the model screen capture, click, type, scroll, clipboard, and app/window control capabilities through the agent loop. The `engine` setting is selectable in Settings → AI Chat (default: `"direct"`).

Computer use diagnostics (`src-tauri/src/computer_use.rs`) wraps the `rs_peekaboo` crate for the two remaining diagnostic commands: `computer_use_screenshot` and `computer_use_doctor`. The 14 raw computer-use action commands were removed in favor of rx4's `cu_*` agent tools, which are registered on the rotary agent's `ToolRegistry` when the `computer-use` feature is enabled. The `computerUseEnabled` setting (default: false) gates both the diagnostic commands in Advanced settings and the `cu_*` tool registration on the rotary agent.

Meeting screen capture (`src-tauri/src/screen_capture.rs`) gives the meeting overlay live vision of the participant's screen, mirroring cheating-daddy's `getDisplayMedia` + Gemini vision loop. `capture_meeting_screen` grabs the display via `rs_peekaboo`, downscales to ≤1920px, and returns a base64 JPEG; `capture_window_by_id` shells out to the macOS `screencapture` CLI for a specific CGWindowID; `list_capturable_windows` enumerates on-screen windows via `CGWindowListCopyWindowInfo`. `analyze_meeting_screen` sends the base64 frame to a vision-capable model (Gemini `gemini-2.0-flash` → OpenAI `gpt-4o` → local Ollama `llava`, keys read from the keychain) and returns parsed insights. `start_meeting_screen_capture`/`stop_meeting_screen_capture` run a background tokio task that captures every N seconds (default 10, configurable) while a meeting is active and the overlay is visible, emitting `meeting-overlay-suggestion` (so screen insights flow into the existing overlay suggestion list) and `meeting-overlay-screen-analysis` events.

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

The current graph source is local first, with a cloud fallback only when the local graph is the initial bootstrap seed. The rendered force simulation is bounded to 64 nodes and excludes edges outside that visible set, so large imported graphs cannot lock the desktop UI. It is not a bidirectional reconciliation system. Focus is local session tracking and records the foreground app only while a session is active, excluding Omi and known sensitive apps; it is not yet a task-linked productivity model or distracted/focused classifier. Computer use automation is available behind an opt-in toggle in Advanced settings (disabled by default), while deterministic local task, insight, briefing, and goal helpers remain available through the command layer.

Semantic file indexing is explicit: the selected provider embeds bounded text files from the configured scan roots when it supports the Gemini or OpenAI-compatible embedding route; otherwise the same files remain searchable through local SQLite FTS without a network request. Index profiles prevent mixing vectors from different embedding backends.

## Proactive surfaces

```mermaid
flowchart LR
  Tasks["incomplete tasks"] --> Rank["proactive::list"]
  Insights["unread, confident insights"] --> Rank
  Calendar["imported calendar pages"] --> Rank
  Rank --> Command["list_proactive_events"]
  Command --> Cards["Suggested now cards"]
  Briefing["consent-gated morning briefing"] --> Notch["notch and home briefing"]
  LocalModel["local_inference extractions"] --> Assistants["task / memory / goal"]
  Assistants --> Cards
```

`proactive::list` is read-only. It ranks overdue/near-due or high-priority tasks, unread high-confidence insights, and active or next-day calendar events; only the top six are exposed. Home keeps the briefing rail above chat, so it remains visible after a conversation starts. It does not schedule work, call providers, or execute tools. When an on-device model is available, assistants can extract structured task/memory/goal directives without leaving the device.

## Platform boundary

```mermaid
flowchart LR
  Shared["Svelte + Rust memory, chat, settings"] --> Mac["macOS: notch, CoreAudio, BLE, screen capture, Foundation Models"]
  Shared --> Win["Windows: cpal, BLE, Phi Silica"]
  Shared --> Linux["Linux: cpal, BLE"]
  Shared --> Mobile["iOS/Android generated Tauri targets"]
  Mobile --> AndroidJNI["Android: Gemini Nano via Tauri JNI"]
```

macOS-specific paths must fail clearly or be hidden on unsupported platforms. The notch rehosts the Tauri webview in a native `NSPanel` at the floating status level so its content can occupy the area adjacent to the hardware notch; it reveals on pointer hover and collapses when the pointer leaves. Other targets retain normal window positioning. User-agent detection may choose layout only; capability decisions belong in Rust.

## Upstream contrast

This fork optimizes for a single shared Svelte/Rust core, local authority for memory, BYOK providers, and opportunistic on-device inference. Upstream Omi optimizes for multi-client surfaces, cloud memory continuity, firmware/hardware products, and a hosted app/billing ecosystem. Those product goals intentionally diverge; they are tracked in [COMPARISON.md](./COMPARISON.md).

## Verification boundary

The local commands `bun run check`, `bun run check:contracts`, `bun test`, `bun run build`, `cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings`, and `cargo test` prove the implemented desktop surfaces. They do not prove physical BLE protocol parity, production permissions, release packaging, provider credentials, or on-device model availability. Track those separately in `COMPARISON.md`.
