# Omi Desktop architecture

Omi Desktop is a Tauri application: Svelte 5 renders the product UI and Rust owns local data, native capabilities, and provider requests. This fork is local-first; upstream Omi is cloud- and multi-surface-first. See `app/COMPARISON.md` for the full matrix.

## Product pipeline

```mermaid
flowchart LR
  User --> UI["Svelte workspace"]
  User --> Research["Research workspace"]
  UI --> Bridge["src/lib/tauri.ts"]
  Research --> Bridge
  Bridge --> Commands["Tauri commands"]
  Commands --> Memory["gbrain + SQLite"]
  Commands --> Native["capture, BLE, notch, scan"]
  Commands --> Providers["rs_ai + rs_ai_local"]
  Memory --> UI
  Memory --> Research
  Native --> Memory
  Providers --> Memory
```

`src/lib/tauri.ts` is the frontend-to-native boundary. Rust command registration lives in `app/src-tauri/src/lib.rs`; local memory is split under `src-tauri/src/memory/` and stored with the `gbrain` crate.

## AI route

```mermaid
sequenceDiagram
  participant UI as Chat or notch
  participant T as tauri.ts
  participant R as Rust command
  participant P as rs_ai provider SDK
  participant RX as rotary (rx4 agent loop)
  participant LD as local_device_provider
  participant L as local_inference / rs_ai_local
  participant M as Local memory
  UI->>T: messages, model, engine, provider
  T->>R: Tauri invoke
  alt engine = direct (default)
    R->>P: provider request
    P-->>R: response or stream
  else engine = rotary
    R->>RX: RotaryEngine agent loop with tools + cu_*
    RX->>LD: provider = device
    LD-->>RX: on-device response
    RX-->>R: streamed deltas + tool calls
  else provider = device
    R->>LD: prompt
    LD-->>R: on-device response
  end
  R->>M: persist conversation data
  R-->>T: content and model
  T-->>UI: render response
```

Providers are selected from saved desktop settings. `rs_ai` routes OpenAI, Anthropic, Gemini, xAI, and OpenAI-compatible BYOK requests with role-preserving history; xAI OAuth uses its dedicated authenticated transport and SDK-owned model catalog. Keys remain on the local machine.

Model choice is provider-local. An explicit chat model wins; otherwise Omi resolves the configured `smartest`, `balanced`, `fastest`, or `cheapest` tier against that provider's authenticated catalog. Tasks and note chat can choose different tiers without moving keys or context out of the local command layer.

On-device inference is unified in `local_inference`:
- macOS/iOS: Apple Foundation Models (`rs_ai_local` `foundationmodels`)
- Windows: Phi Silica (`phi-silica`)
- Android: Gemini Nano through Tauri's Android JNI hook + Kotlin ML Kit bridge (`gemini-nano`)
- Linux: unavailable (no native on-device runtime in the current SDK)

The fork does not include an Omi-managed gateway, billing, provider metering, or unattended external tool execution.

## Rotary (rx4) integration

The current host/engine boundary and the remaining consolidation work are documented in [Rotary integration](rotary-integration.md). The concise, code-backed production gap list is in [Gap analysis](gap-analysis.md).

The fork embeds the [rx4](https://crates.io/crates/rx4) (rotary) agent framework as its agentic engine. `rotary_engine.rs` wraps rx4's `Agent` and exposes prompt, streaming, graph memory extraction, insight generation, and skill creation to the Tauri command layer. When the `engine` setting is `"rotary"`, `chat_completion` routes through `RotaryEngine` instead of the direct `backend_bridge` path. `RotaryConfig.provider_type` selects the LLM backend; `ProviderType::Device` routes prompts through `local_device_provider.rs`, which wraps `local_inference` for on-device Apple Foundation Models, Phi Silica, or Gemini Nano.

```mermaid
flowchart TD
  Chat["chat_completion command"] --> Engine{"engine setting"}
  Engine -->|"direct (default)"| Backend["backend_bridge → rs_ai"]
  Engine -->|"rotary"| Rotary["RotaryEngine"]
  Rotary --> Agent["rx4 Agent loop"]
  Agent --> Tools["ToolRegistry + builtin tools"]
  Agent --> CU["cu_* computer-use tools (opt-in)"]
  Agent --> Provider["rx4 Provider (OpenAI/Anthropic/Ollama/Device)"]
  Agent --> Device["local_device_provider → rs_ai_local"]
  Agent --> Graph["GraphMemory (opt-in)"]
  Agent --> Skills["SkillEngine"]
  Skills --> SkillDir["~/.agents/skills/*.json + SKILL.md"]
  Agent -->|"stream events"| Events["chat-stream Tauri events"]
```

### Skill engine

rx4's `SkillEngine` distills reusable skills from conversations. Each skill carries a Bayesian-ish confidence score (`(successes + 1) / (total + 2)`), trigger patterns, tags, and step-by-step instructions. Skills persist as JSON in `~/.agents/skills/` and can also be authored as `SKILL.md` files with YAML frontmatter. The engine supports keyword search, confidence updates, merging, pinning, and pruning.

### Rotary skill lifecycle

```mermaid
flowchart LR
  Conv["Conversation"] --> Review["Background review (every 2h)"]
  Review -->|"user correction / technique / gap"| Create["Skill creation or update"]
  Create --> Engine["SkillEngine (~/.agents/skills)"]
  Engine --> Curator["Skill curator (every 6h)"]
  Curator -->|"stale > 30d"| Stale["Mark Stale"]
  Curator -->|"archive > 90d"| Archive["Archive"]
  Curator -->|"overlap"| Consolidate["Consolidate into umbrella"]
  Stale --> Engine
  Archive --> Engine
  Consolidate --> Engine
```

### Background review

`BackgroundReviewer` analyzes recent chat history for learning signals: user corrections (style, workflow, approach), non-trivial techniques (3+ tool-call sequences), skill gaps (no existing skill matched the intent), and outdated skills. It prefers updating existing skills over creating new ones. Guardrails skip environment-dependent failures, session-specific errors, and one-off narratives.

### Skill curator

`SkillCurator` audits skill lifecycle states (`Active → Stale → Archived`). Pinned skills bypass all auto-transitions; archived skills are never auto-deleted. The curator marks skills stale after 30 days of inactivity, archives after 90, flags empty descriptions, and can consolidate skills with overlapping trigger patterns (off by default). The curator is inactivity-triggered — the host decides when to call `audit`.

### Dream scheduler

`DreamScheduler` runs `DreamConsolidator` cycles against the graph memory, pruning low-confidence edges and consolidating the knowledge graph. The fork wires this into the `dream` proactive assistant (every 4h). The scheduler tracks run count and last-run timestamp; the host owns the scheduling policy.

### Embeddings

rx4 provides its own embedding module for semantic skill matching: Gemini `text-embedding-004` (free tier) or local Ollama `nomic-embed-text`, both at 768 dimensions. This is separate from the fork's workspace file embeddings (`embeddings.rs`), which use Gemini/OpenAI-compatible cloud embeddings or local FastEmbed with a profile-aware SQLite index.

## Meeting AI

The fork ships a native meeting assistant with live on-screen suggestions, screen capture vision, and system audio transcription. Meeting detection, overlay, profiles, screen capture, and audio capture are each isolated in their own Rust modules.

```mermaid
flowchart LR
  subgraph Detection
    Detector["meeting_detector.rs"] -->|"mic owner + window title"| Active["meeting::is_active"]
  end
  subgraph Overlay
    Profiles["meeting_profiles.rs"] -->|"system prompt"| Overlay["meeting_overlay.rs"]
    Overlay -->|"stealth NSPanel"| Screen["meeting-overlay window"]
  end
  subgraph ScreenVision
    Capture["screen_capture.rs"] -->|"base64 JPEG"| Vision["vision model"]
    Vision -->|"insights"| Suggestions["meeting-overlay-suggestion events"]
  end
  subgraph AudioInsight
    Audio["audio_capture.rs"] -->|"16kHz PCM"| Whisper["Whisper API"]
    Whisper -->|"transcript"| MeetingInsight["meeting::next_insight"]
    MeetingInsight -->|"local_inference or heuristic"| Insights["meeting-insight events"]
  end
  Active --> Overlay
  Active --> ScreenVision
  Active --> AudioInsight
```

### Meeting profiles

`meeting_profiles.rs` defines six profiles (interview, sales, meeting, presentation, negotiation, exam), each with a tailored system prompt that drives live on-screen suggestions. Profiles are selectable from the UI and stored as a process-global `MeetingProfile`.

### Stealth overlay

`meeting_overlay.rs` creates an always-on-top, click-through `NSPanel` positioned at the top-right of the screen. On macOS it applies content protection (`NSWindowSharingType::None` so the overlay is invisible to screen recording/sharing), hides the app from the Dock (`NSApplicationActivationPolicy::Accessory`), and joins all Spaces. `emergency_erase` hides the overlay, clears buffered transcript/audio, and optionally quits the app.

### Screen capture

`screen_capture.rs` captures the display via `rs_peekaboo`, downscales to ≤1920px, and returns a base64 JPEG. `analyze_frame` sends the frame to a vision-capable model with provider precedence: Gemini `gemini-2.0-flash` → OpenAI `gpt-4o` → local Ollama `llava`. A background tokio task captures every N seconds (default 10) while a meeting is active and the overlay is visible, emitting `meeting-overlay-suggestion` and `meeting-overlay-screen-analysis` events (insights/errors only; raw frames stay in Rust).

### Audio capture

`audio_capture.rs` taps system audio via `corti_coreaudio` (macOS), resamples to 16 kHz mono 16-bit PCM, and exposes the stream through an `AudioCapture` struct. `run_transcription_loop` supports multiple providers: Deepgram WebSocket streaming (default), OpenAI Whisper API (cloud), and an opt-in local `whispercpp` path (CoreML/ANE on Apple Silicon). The local path is managed by `local_stt_manager.rs`, which caches `ggml-*` checkpoints in `~/.cache/omi/models/stt` and downloads them from the ggerganov/whisper.cpp Hugging Face repository. The loop drains the buffer in ~30s batches, transcribes, and feeds the transcript into `meeting::next_insight_with_local_inference`, emitting `meeting-audio-transcript` and `meeting-insight` events.

## Proactive assistants

The fork runs a background scheduler (`assistants.rs`) that dispatches due assistants every second. Each assistant has an enabled flag, a schedule interval, and a local executor. Run leases prevent concurrent execution of the same assistant.

```mermaid
flowchart TD
  Scheduler["start_scheduler (1s tick)"] --> Dispatch["dispatch_due_assistants"]
  Dispatch --> State{"schedule_state"}
  State -->|"Due"| Claim["claim run lease"]
  Claim --> Exec["execute_local_assistant"]
  Exec --> Record["record_assistant_run"]
  Record --> Release["release lease"]
  State -->|"NotScheduled"| Skip["skip"]
```

| Assistant | Schedule | Executor |
|---|---|---|
| `focus` | every 1h | summarizes completed focus sessions and total time |
| `morning_briefing` | daily after 08:00 local | `proactive_briefing` from local memory |
| `dream` | every 4h (14400s) | `gbrain::run_nightly_cycle` graph consolidation |
| `scan` | every 30m (1800s) | workspace scan + file content indexing |
| `skill_review` | every 2h (7200s) | rx4 `BackgroundReviewer` on recent chat history |
| `skill_curator` | every 6h (21600s) | rx4 `SkillCurator` audit + apply suggestions |
| `task` / `memory` / `goal` / `insight` | on-demand | directive extraction + local inference |

The `skill_review` assistant loads recent chat messages as `ConversationTurn`s, runs `BackgroundReviewer::review_conversation`, applies the review to the `SkillEngine`, saves, and emits `skills-updated`. The `skill_curator` assistant loads the skill engine, runs `SkillCurator::audit`, applies suggestions (archive/stale/consolidate), saves, and emits `skills-updated`.

## Interop between multimodal AI and rotary agent

The fork's AI surface has three complementary engines that share the same provider keychain and local conversation store:

- **Direct path** (`backend_bridge` → `rs_ai`): role-preserving BYOK chat completion with streaming. Used for meeting overlay suggestions, proactive assistant extractions, and the default chat engine.
- **Rotary path** (`RotaryEngine` → rx4 `Agent`): local agent loop with tool execution, skills, and streamed events. Used when `engine = "rotary"` is selected in Settings → AI Chat. A stable rx4 session per Omi thread is not wired yet.
- **Device provider path** (`local_device_provider` → `local_inference` → `rs_ai_local`): on-device model routing that works within either the direct or rotary flow when `provider` is set to `"device"`. It uses Apple Foundation Models on macOS/iOS, Phi Silica on Windows, and Gemini Nano on Android.

Meeting AI uses the direct path for vision analysis (screen capture) and a configurable transcription provider (Deepgram streaming by default, OpenAI Whisper, or opt-in local Whisper through CoreML/ANE), then feeds results into the local `meeting` insight pipeline. The meeting overlay is a macOS stealth `NSPanel` with invisible/minimal/full styles, opacity control, position presets, click-through, emergency erase, and an in-overlay live Q&A stream backed by the configured chat provider. The Rotary and device provider paths are available for chat threads that benefit from tool use, on-device inference, or skill creation. All paths persist conversation data to the same local gbrain/SQLite store. Cloud memory sync is opt-out (enabled by default) and gated by `cloudMemorySyncEnabled` in Settings → Privacy. Sharing of agent session and graph-memory handles with proactive assistants remains an explicit integration task.

## Local data and context

```mermaid
flowchart TD
  Scan["Workspace scan"] --> Store["Local gbrain store"]
  Chat["Chat threads"] --> Store
  Capture["Notes, transcripts, tasks, goals"] --> Store
  Store --> Graph["Context graph"]
  Store --> Rewind["Rewind timeline"]
  Store --> Suggestions["Tasks, insights, briefing"]
  Graph --> UI["Svelte surfaces"]
  Rewind --> UI
  Suggestions --> UI
```

The local graph is authoritative for the desktop UI. A cloud graph request is only used to enrich an initial bootstrap graph when an authenticated user has no meaningful local graph; it is not synchronization or source-of-truth replacement.

## Workspace, companion, projects, research, and notes

General chat persists independent threads and supports pinning. Companion is one dedicated unpinned long-running thread; its system context is consolidated through the existing dream/memory flow. Projects are separate workspaces with user instructions, linked chats, and file or conversation sources. The project context builder includes Omi's local context automatically, includes small or `always` sources directly, and retrieves larger `automatic` sources through the local index. A dedicated **Research** workspace unifies search across memories, notes, conversations, workspace files, and Gmail-synced emails; it can ask questions against the assembled local sources and render an interactive graph of connected files, emails, and memories. Research Ask uses the same BYOK or on-device provider path as chat and does not add any Omi-managed gateway, metering, or paid tier.

Notes are local Markdown records in the same SQLite authority. The Notes surface is a live editor with local drafts, an inline title, searchable tree, and note-scoped Omi chat through the shared bottom Omnibar; the latest response floats above that input. A body write must use `propose_note_overwrite` followed by `apply_note_overwrite` with the reviewed previous body; title changes use the separate `rename_note` metadata command. This keeps assistant and navigation-triggered edits reviewable without treating a title rename as a file move.

## File embeddings

```mermaid
flowchart LR
  Scan["Workspace scan"] --> Resolver["Embedding provider resolver"]
  Resolver -->|"Gemini or OpenAI key"| Cloud["Provider embedding API"]
  Resolver -->|"Custom endpoint plus embedding model"| Cloud
  Resolver -->|"Otherwise"| Local["FastEmbed local model"]
  Cloud --> Index["Atomic SQLite index write"]
  Local --> Index
  Index --> Profile["Profile and vector dimension"]
  Query --> Resolver
  Resolver --> QueryVector["Query embedding"]
  Profile -->|"matching profile"| Search["Vector search"]
  Profile -->|"different profile"| Lexical["FTS fallback"]
```

The provider resolver never sends a chat model to an embedding endpoint. Gemini and OpenAI use their embedding defaults, a custom OpenAI-compatible endpoint must explicitly name its embedding model, and every other configured provider uses local FastEmbed. Workspace documents, FTS rows, vectors, and their profile are replaced in one SQLite transaction. A query can only compare vectors from the same profile; a changed provider or dimension falls back to local or lexical search until the workspace is indexed again.

xAI OAuth is also an embedding path: when an authenticated Grok session is available, it resolves to `grok-embedding-small` at `https://api.x.ai/v1`. File scanning only indexes supported text/document formats; unsupported or sensitive content remains outside the embedding path.

## Platform boundary

```mermaid
flowchart LR
  Shared["Svelte + Rust"] --> Desktop["Desktop: memory, chat, settings, scan"]
  Desktop --> Mac["macOS: notch, CoreAudio, Foundation Models"]
  Desktop --> Win["Windows: cpal, Phi Silica, WinRT BLE"]
  Desktop --> Linux["Linux: cpal, BlueZ BLE"]
  Shared --> Mobile["Tauri iOS + Android targets"]
  Mobile --> iOS["iOS: Foundation Models"]
  Mobile --> Android["Android: Gemini Nano JNI + ML Kit"]
```

Platform-specific capabilities are gated in Rust. Unsupported capabilities must be hidden or fail clearly rather than being inferred from frontend user-agent checks.

On macOS, notch mode rehosts the Tauri webview in a native `NSPanel` at the floating status level; it is not a normal window positioned below the menu bar. The compact notch reveals its controls and context on pointer hover, then collapses after the pointer leaves.

BLE uses `btleplug` on all desktop targets. Local inference and capture degrade gracefully when the OS runtime or permission is missing.

## How this fork differs from upstream

| Concern | Fork | Upstream |
|---|---|---|
| Runtime | Tauri 2 + Svelte 5 + Rust | Multi-client + cloud services |
| Memory | Local gbrain/SQLite authority; optional cloud memory sync (opt-out, on by default) | Cloud account authority |
| Models | BYOK `rs_ai` + optional on-device | Managed cloud routing |
| Agent engine | rx4 (rotary) embedded as `RotaryEngine`; on-device `local_inference` provider via `local_device_provider.rs` | LangGraph ReAct agent in Python backend |
| Skills | rx4 skill engine with SKILL.md, background review, curator | No self-improving skill system |
| Meeting AI | Native profiles, stealth overlay, screen+audio capture | Cloud transcription + post-hoc processing |
| Proactive | Local scheduler: focus, briefing, dream, scan, skill_review, skill_curator | Cloud-side action items, goals, candidates |
| Hardware | BLE/capture/notch in-app | Firmware + companion devices |
| Mobile | Generated Tauri targets sharing core | First-class native mobile trees |
| Monetization | Local keys only | Hosted billing and metering |

## Scope and verification

Implemented surfaces include onboarding, chat, local memory and context graph, workspace scanning, a Research workspace with unified memory/file/email search, AI ask with cited sources, and an interactive graph, project workspaces with source context modes, tasks, goals, insights, focus sessions with active-session foreground-app tracking, Rewind, capture controls, settings, provider configuration, native BLE workflows, cross-platform local inference hooks, the macOS notch, rotary (rx4) agent engine with skill engine and background review, meeting AI with profiles, a stealth overlay (invisible/minimal/full modes, opacity, position presets, live Q&A), screen capture vision, system audio transcription with configurable providers (Deepgram, OpenAI Whisper, local `whispercpp` with CoreML/ANE and a managed model cache), and proactive assistants (focus, morning briefing, dream, scan, skill_review, skill_curator). Permission probes and workspace scans run off the UI command path; provider selectors refresh their authenticated catalog on activation.

Run `bun run check`, `bun run check:contracts`, `bun test`, and `bun run build` in `app`, then `cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings`, and `cargo test` in `app/src-tauri`. Those checks prove the local build and contracts; they do not prove hardware, production permissions, release signing, or provider credentials.
