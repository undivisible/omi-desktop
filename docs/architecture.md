# Omi Desktop architecture

Omi Desktop is a Tauri application: Svelte 5 renders the product UI and Rust owns local data, native capabilities, and provider requests. This fork is local-first; upstream Omi is cloud- and multi-surface-first. See `desktop/tauri-app/COMPARISON.md` for the full matrix.

## Product pipeline

```mermaid
flowchart LR
  User --> UI["Svelte workspace"]
  UI --> Bridge["src/lib/tauri.ts"]
  Bridge --> Commands["Tauri commands"]
  Commands --> Memory["gbrain + SQLite"]
  Commands --> Native["capture, BLE, notch, scan"]
  Commands --> Providers["rs_ai + rs_ai_local"]
  Memory --> UI
  Native --> Memory
  Providers --> Memory
```

`src/lib/tauri.ts` is the frontend-to-native boundary. Rust command registration lives in `desktop/tauri-app/src-tauri/src/lib.rs`; local memory is split under `src-tauri/src/memory/` and stored with the `gbrain` crate.

## AI route

```mermaid
sequenceDiagram
  participant UI as Chat or notch
  participant T as tauri.ts
  participant R as Rust command
  participant P as rs_ai provider SDK
  participant RX as rotary (rx4 agent loop)
  participant L as local_inference / rs_ai_local
  participant M as Local memory
  UI->>T: messages, model, engine
  T->>R: Tauri invoke
  alt engine = direct (default)
    R->>P: provider request
    P-->>R: response or stream
  else engine = rotary
    R->>RX: RotaryEngine agent loop with tools + cu_*
    RX-->>R: streamed deltas + tool calls
  else On-device when available
    R->>L: Foundation Models / Phi Silica / Gemini Nano
    L-->>R: local text
  end
  R->>M: persist conversation data
  R-->>T: content and model
  T-->>UI: render response
```

Providers are selected from saved desktop settings. `rs_ai` routes OpenAI, Anthropic, Gemini, xAI, and OpenAI-compatible BYOK requests with role-preserving history; xAI OAuth uses its dedicated authenticated transport and SDK-owned model catalog. Keys remain on the local machine.

On-device inference is unified in `local_inference`:
- macOS/iOS: Apple Foundation Models (`rs_ai_local` `foundationmodels`)
- Windows: Phi Silica (`phi-silica`)
- Android: Gemini Nano through Tauri's Android JNI hook + Kotlin ML Kit bridge (`gemini-nano`)
- Linux: unavailable (no native on-device runtime in the current SDK)

The fork does not include an Omi-managed gateway, billing, provider metering, or unattended external tool execution.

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
| Memory | Local gbrain/SQLite authority | Cloud account authority |
| Models | BYOK `rs_ai` + optional on-device | Managed cloud routing |
| Hardware | BLE/capture/notch in-app | Firmware + companion devices |
| Mobile | Generated Tauri targets sharing core | First-class native mobile trees |
| Monetization | Local keys only | Hosted billing and metering |

## Scope and verification

Implemented surfaces include onboarding, chat, local memory and context graph, workspace scanning, tasks, goals, insights, focus sessions with active-session foreground-app tracking, Rewind, capture controls, settings, provider configuration, native BLE workflows, cross-platform local inference hooks, and the macOS notch. Permission probes and workspace scans run off the UI command path; provider selectors refresh their authenticated catalog on activation.

Run `bun run check`, `bun run check:contracts`, `bun test`, and `bun run build` in `desktop/tauri-app`, then `cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings`, and `cargo test` in `desktop/tauri-app/src-tauri`. Those checks prove the local build and contracts; they do not prove hardware, production permissions, release signing, or provider credentials.
