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
  Memory --> Research["Research: search, ask, graph"]
  Capture --> Context
  Chat --> Context
  Context --> Suggestions["ranked Suggested now events"]
  Context --> Svelte
  Research --> Svelte
```

`src/lib/tauri.ts` is the frontend-native boundary. Rust command handlers live in `src-tauri/src/lib.rs`; memory persistence is split under `src-tauri/src/memory/` and uses the crates.io `gbrain` crate.

Global shortcuts (`recordShortcut` and `agentShortcut`) are registered in `src-tauri/src/lib.rs` through `tauri-plugin-global-shortcut`. The record shortcut starts/stops listening or dictation; the agent shortcut records raw dictation and routes it into the active chat thread as a user message via the `agent-message` event, reusing the normal chat send path (including the `langgraph` provider).

## AI route

```mermaid
sequenceDiagram
  participant UI as Svelte chat/notch
  participant T as tauri.ts
  participant R as Rust chat / assistants / meeting
  participant A as rs_ai provider SDK
  participant RX as rotary (rx4 agent loop)
  participant LG as langgraph adapter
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
  else engine = langgraph
    R->>LG: POST messages to LangGraph service
    LG-->>R: SSE deltas via chat-stream events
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

### Model tiers and context assembly

An explicitly selected chat model has priority. Otherwise `chat-provider.ts` resolves the saved provider's `smartest`, `balanced`, `fastest`, or `cheapest` tier against the authenticated catalog. Task surfaces can select their own tier without changing the main chat's explicit model.

Before a direct chat request, the Rust path adds bounded local memory, relevant conversations, project instructions/sources when a project is active, and semantic workspace hits. The source of truth remains local SQLite/gbrain; provider requests receive only the bounded assembled context.

The rotary engine (`src-tauri/src/rotary_engine.rs`) wraps rx4's `Agent` as the agent harness for omi. When the `engine` setting is `"rotary"`, `chat_completion` routes through `RotaryEngine` instead of the direct `backend_bridge` path. The rotary agent loop provides tool execution, session persistence, memory extraction, insight generation, and skill creation. Streaming is emitted via `chat-stream` Tauri events (MessageDelta and ToolCall events). When `computerUseEnabled` is true, the rotary agent registers rx4's `cu_*` computer-use tools and switches to `Scope::ComputerUse`, giving the model screen capture, click, type, scroll, clipboard, and app/window control capabilities through the agent loop. The `engine` setting is selectable in Settings → AI Chat (default: `"direct"`).

A LangGraph adapter (`src-tauri/src/langgraph.rs`) provides a next-gen cloud agent backend: it POSTs chat state to a configurable LangGraph ReAct service and streams SSE deltas through the same `chat-stream` event channel. `langgraph_chat` is invoked directly from the chat UI when `provider` is set to `langgraph`; it emits `{ thread_id, content, done, interrupted }` events and returns the final content. Endpoint, API key, and enablement are configured in Settings → Providers under `langgraph` (endpoint defaults to `http://localhost:8000`, the API key is stored in the keychain).

Computer use diagnostics (`src-tauri/src/computer_use.rs`) wraps the `rs_peekaboo` crate for the two remaining diagnostic commands: `computer_use_screenshot` and `computer_use_doctor`. The 14 raw computer-use action commands were removed in favor of rx4's `cu_*` agent tools, which are registered on the rotary agent's `ToolRegistry` when the `computer-use` feature is enabled. The `computerUseEnabled` setting (default: false) gates both the diagnostic commands in Advanced settings and the `cu_*` tool registration on the rotary agent.

Meeting screen capture (`src-tauri/src/screen_capture.rs`) gives the meeting overlay live vision of the participant's screen, mirroring cheating-daddy's `getDisplayMedia` + Gemini vision loop. `capture_meeting_screen` grabs the display via `rs_peekaboo`, downscales to ≤1920px, and returns a base64 JPEG; `capture_window_by_id` shells out to the macOS `screencapture` CLI for a specific CGWindowID; `list_capturable_windows` enumerates on-screen windows via `CGWindowListCopyWindowInfo`. `analyze_meeting_screen` sends the base64 frame to a vision-capable model (Gemini `gemini-2.0-flash` → OpenAI `gpt-4o` → local Ollama `llava`, keys read from the keychain) and returns parsed insights. `start_meeting_screen_capture`/`stop_meeting_screen_capture` run a background tokio task that captures every N seconds (default 10, configurable) while a meeting is active and the overlay is visible, emitting `meeting-overlay-suggestion` (so screen insights flow into the existing overlay suggestion list) and `meeting-overlay-screen-analysis` events.

## Service boundary

The Rust command layer is split into focused modules under `src-tauri/src/`. The boundary below lists the modules that own meeting AI, the rotary engine, and the proactive assistant scheduler.

```mermaid
flowchart LR
  subgraph MeetingAI
    Detector["meeting_detector.rs"]
    Profiles["meeting_profiles.rs"]
    Overlay["meeting_overlay.rs"]
    Screen["screen_capture.rs"]
    Audio["audio_capture.rs"]
    Meeting["meeting.rs"]
  end
  subgraph Rotary
    Engine["rotary_engine.rs"]
    RX4["rx4 crate (Agent, SkillEngine, BackgroundReviewer, SkillCurator, GraphMemory, DreamScheduler)"]
  end
  subgraph Assistants
    Asst["assistants.rs"]
    Insight["insight_engine.rs"]
    Local["local_inference.rs"]
  end
  subgraph Shared
    Memory["memory/ (gbrain + SQLite)"]
    Keys["keychain.rs"]
    Embed["embeddings.rs"]
  end
  MeetingAI --> Shared
  Rotary --> RX4
  Rotary --> Shared
  Assistants --> Rotary
  Assistants --> Shared
```

### Meeting AI modules

| Module | Responsibility |
|---|---|
| `meeting_detector.rs` | Detects active meeting apps (Zoom, Teams, Meet, Webex, GoTo) via mic-owner check and window-title scan; 8s off-grace `MeetingGate` |
| `meeting_profiles.rs` | Six meeting profiles (interview, sales, meeting, presentation, negotiation, exam) with tailored system prompts; process-global current profile |
| `meeting_overlay.rs` | macOS stealth `NSPanel` overlay: always-on-top, click-through, content protection (`NSWindowSharingType::None`), Dock hiding, all-Spaces, emergency erase, position presets, invisible/minimal/full style modes |
| `screen_capture.rs` | Display/window capture via `rs_peekaboo` + `screencapture` CLI; base64 JPEG; vision analysis (Gemini → OpenAI → Ollama); periodic capture loop |
| `audio_capture.rs` | System audio tap via `corti_coreaudio` (macOS); 16 kHz mono PCM resampling; configurable transcription provider (Deepgram WebSocket streaming by default with optional `diarize=true` speaker labeling, OpenAI Whisper, or opt-in local Whisper through CoreML/ANE/Metal via `whispercpp`); feeds `meeting::next_insight_with_local_inference` |
| `local_stt.rs` | `whispercpp`-based transcription of 16 kHz mono f32 PCM (CoreML/ANE/Metal opt-in); cached `Context` with 5-minute idle eviction; gated by the `local-stt` Cargo feature |
| `local_stt_manager.rs` | Model cache in `~/.cache/omi/models/stt`; downloads `ggml-*` checkpoints from ggerganov/whisper.cpp on Hugging Face; list/download/delete commands and `localSttModel` setting resolution |
|| `dictation.rs` | Text insertion at the system cursor via `enigo`; context capture and optional LLM cleanup; deterministic dictionary replacement |
|| `audio_ducking.rs` | macOS system output volume ducking/restoration via AppleScript for push-to-talk dictation |
| `meeting.rs` | Meeting session state, heuristic + local-inference insight classification (decision/action/response), rate limiting, inference permit |

### Rotary engine module

`rotary_engine.rs` embeds rx4 as the agent harness for omi. It wraps rx4's `Agent` and exposes:

- `RotaryEngine`: prompt, `prompt_stream` (emits `chat-stream` Tauri events with `MessageDelta` and `ToolCall` payloads), session save/load (JSONL), model/scope selection, tool listing, and manual compaction.
- `RotaryAssistant`: integrates rx4 with omi's assistant system — `process_message_with_context` injects memories, recent conversations, user preferences, and workspace files into the prompt; `extract_memories` uses rx4's `GraphMemory` + `ConversationExtractor`; `generate_insights` prompts the model for structured JSON insights; `create_skill` uses rx4's `SkillEngine::create_from_conversation`.
- `RotaryConfig`: provider type (OpenAI, Anthropic, Local/Ollama, Rotary), model, scope, data dir, tool/memory/graph-memory toggles, computer-use flag.
- When `computerUseEnabled` is true, the rotary agent registers rx4's `cu_*` computer-use tools and switches to `Scope::ComputerUse`, giving the model screen capture, click, type, scroll, clipboard, and app/window control through the agent loop.

The `engine` setting is selectable in Settings → AI Chat (default: `"direct"`). When `"rotary"`, `chat_completion` routes through `RotaryEngine` instead of the direct `backend_bridge` path.

### Assistants module

`assistants.rs` is the proactive assistant registry and scheduler. It uses a single-table SQLite store (`assistants.db`) with `name`, `enabled`, `schedule_seconds`, `config_json`, `last_run_at`, and `run_count`. A background thread (`start_scheduler`) ticks every second and dispatches due assistants with run-lease concurrency protection.

The `skill_review` assistant (every 2h) and `skill_curator` assistant (every 6h) are the rotary-integrated assistants:

- `skill_review`: loads recent chat messages as rx4 `ConversationTurn`s, runs `BackgroundReviewer::review_conversation` with `SkillOutcome::Success`, applies the review to the `SkillEngine`, saves, and emits `skills-updated`.
- `skill_curator`: loads the skill engine, runs `SkillCurator::audit` with default config (stale after 30d, archive after 90d, max 3 suggestions/run), applies suggestions (archive/stale/consolidate), saves, and emits `skills-updated`.

The other assistants (`focus`, `morning_briefing`, `dream`, `scan`, `task`, `memory`, `goal`, `insight`) are local executors that do not require rx4.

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

The current graph source is local first, with a cloud fallback only when the local graph is the initial bootstrap seed. The rendered force simulation is bounded to 64 nodes and excludes edges outside that visible set, so large imported graphs cannot lock the desktop UI. It is not a bidirectional reconciliation system. Focus is local session tracking and records the foreground app only while a session is active, excluding Omi and known sensitive apps; it is not yet a task-linked productivity model or distracted/focused classifier. Computer use automation is available behind an opt-in toggle in Advanced settings (disabled by default), while deterministic local task, insight, briefing, and goal helpers remain available through the command layer. Cloud memory sync (`cloud_sync`) is opt-out: it is enabled by default and can be disabled with `cloudMemorySyncEnabled` in Settings → Privacy.

## Workspace, research, and notes

General chat stores independent threads, with pinned threads sorted first. Companion is a single dedicated unpinned thread whose memory is consolidated by the existing dream path. Projects are a separate workspace screen: each project has user instructions, linked chats, and file/conversation sources with `automatic`, `always`, or `exclude` context modes. Omi context is automatically available to every project.

The **Research** workspace searches across local memories, notes, conversations, workspace files, and Gmail-synced emails; the Ask tab sends the assembled sources to the configured BYOK provider with source citations; the Map tab renders an interactive graph of connected files, emails, and memories using `MemoryGraph`. Research uses the same local BYOK or on-device path as chat and does not introduce any Omi-managed gateway, metering, or paid tier.

Notes are local Markdown records. The editor has no preview/save mode: it keeps a debounced local draft, exposes formatting helpers, and uses the shared bottom Omnibar for note-scoped chat, with the latest response floating above it. Switching away from a changed body or pressing `⌘S` opens the existing review diff. `apply_note_overwrite` rejects stale or unreviewed bodies; `rename_note` updates only note metadata and preserves the Markdown path. Notes can also be summarized and have actionable tasks extracted through the configured LLM (`summarize_note` and `extract_note_tasks`), and imported calendar events can be turned into notes via `create_note_from_calendar_event`.

Semantic file indexing is explicit: the selected provider embeds bounded text files from the configured scan roots when it supports the Gemini or OpenAI-compatible embedding route; otherwise the same files remain searchable through local SQLite FTS without a network request. Index profiles prevent mixing vectors from different embedding backends.

An authenticated Grok OAuth session can use xAI's `grok-embedding-small` endpoint without an API key. The scan path indexes only supported, non-sensitive document formats.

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

The background scheduler (`start_scheduler`) also dispatches rotary-integrated assistants on a fixed cadence: `skill_review` (every 2h) runs rx4's `BackgroundReviewer` on recent chat history to extract learning signals and apply them to the skill engine; `skill_curator` (every 6h) runs rx4's `SkillCurator` to audit skill lifecycle and apply suggestions (archive stale, mark old, consolidate overlapping). The `dream` assistant (every 4h) runs `gbrain::run_nightly_cycle` for graph consolidation. These assistants emit `skills-updated` and `graph-updated` events so the UI can refresh.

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
