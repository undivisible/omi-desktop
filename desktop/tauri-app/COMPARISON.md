# Omi Desktop coverage and upstream comparison

This fork ships Omi through a local-first Tauri product. Upstream Omi is a broader multi-surface stack (mobile-native clients, firmware, cloud services, app marketplace). This document records both feature coverage and architectural posture.

## Architecture at a glance

| Dimension | This fork (`desktop/tauri-app`) | Upstream Omi |
|---|---|---|
| Product surface | Single Tauri app (Svelte 5 UI + Rust core) for desktop and generated mobile targets | Multi-stack: Flutter/legacy mobile, firmware, cloud backends, web, and desktop variants |
| Source of truth | Local gbrain + SQLite on device; optional cloud memory sync (opt-out, on by default) | Cloud-backed account memory with local clients |
| AI routing | Direct BYOK via `rs_ai` (+ xAI OAuth); optional on-device models via `rs_ai_local` | Managed cloud LLM routing, billing, and metering |
| Embeddings | Gemini/OpenAI-compatible cloud or FastEmbed local; profile-aware SQLite index | Cloud embeddings tied to hosted services |
| Native capabilities | Rust-gated: notch (macOS), capture, BLE (`btleplug`), Rewind, focus tracking | Platform-native stacks with broader hardware/firmware paths |
| Mobile | Shared Svelte/Rust through Tauri iOS/Android gen targets | First-class native mobile trees and device firmware workflows |
| Extensibility | Local assistants, notes, memory graph, import/export | App ecosystem, webhooks, marketplace integrations |
| Monetization surface | Local keys only; no embedded telemetry or gateway billing | Hosted billing, usage metering, managed features |

```mermaid
flowchart TB
  subgraph fork [This fork]
    FS[Svelte 5 workspace]
    FT[tauri.ts bridge]
    FR[Rust command layer]
    FM[gbrain + SQLite]
    FA[rs_ai / rs_ai_local]
    FN[capture BLE notch Rewind]
    FS --> FT --> FR
    FR --> FM
    FR --> FA
    FR --> FN
  end

  subgraph upstream [Upstream Omi]
    UM[Native / Flutter clients]
    UC[Cloud API + auth]
    UL[Managed LLM + billing]
    UH[Hardware / firmware / apps]
    UM --> UC
    UC --> UL
    UC --> UH
  end
```

## Measured macOS build snapshot

Measured on this Apple-silicon development host on 2026-07-16. Both inputs were warm after dependency resolution: upstream `b92f6bf1` (`desktop/macos/Desktop`) and this fork `6b5eca9e` (`desktop/tauri-app`). These are executable/build-closure measurements, not signed distributable app sizes.

| Measurement | Tauri fork | Upstream macOS desktop | Reading |
|---|---:|---:|---|
| Release executable | 61.6 MB | 127.1 MB | Tauri's standalone executable is 51.5% smaller in this build. |
| Warm native compile | 0.27 s (`cargo build --release`) | 6.18 s (`swift build -c release`) | Native compile only; the fork's frontend build is a separate step. |
| Warm frontend production build | 8.23 s (`bun run build`) | n/a | Upstream has no equivalent web bundle step. |
| Total warm local build path | about 8.5 s | 6.18 s | Different pipelines; do not treat this as a startup or user-visible performance result. |
| Build closure | 2.7 GB `target/release` | 6.5 GB `.build` | Includes cached artifacts and debug symbols; it is not an install size. |

The upstream first build spent more than four minutes resolving/compiling its SwiftPM graph before the warm measurement, including Firebase, Sentry, ONNX Runtime, FluidAudio, Sparkle, and analytics dependencies. The fork's first release build was also executed, but no cold timing is published because its existing target cache and generated platform artifacts make it non-reproducible. Runtime startup, memory use, signed `.app` size, and physical-device capture latency are intentionally unmeasured: upstream's launcher requires signing plus packaged service/runtime configuration, while the Tauri test surface was an already-running development app. Those need an isolated signed-release harness to compare honestly.

## Architectural differences that matter

### Local-first vs cloud-first
This fork treats local gbrain memory as authoritative for chat, graph, tasks, insights, notes, and Rewind. Cloud graph enrichment is bootstrap-only when an authenticated user still has only seed data. Upstream optimizes for synced cloud account memory and multi-device continuity through hosted services.

### Single execution plane
Frontend never talks to providers or SQLite directly. `src/lib/tauri.ts` is the only invoke boundary; Rust owns keys, capture, BLE, embeddings, and persistence. Upstream spreads logic across client frameworks and cloud services.

### AI stack
- Cloud chat: `rs_ai` with role-preserving history for OpenAI, Anthropic, Gemini, xAI, and OpenAI-compatible BYOK.
- On-device inference: `local_inference` over `rs_ai_local` (Apple Foundation Models on macOS/iOS, Phi Silica on Windows, Gemini Nano on Android via Tauri Android JNI).
- Embeddings: provider embedding APIs when configured; otherwise FastEmbed. Index writes are atomic and profile-keyed so a model change falls back to FTS instead of mixing vectors.

Upstream focuses on managed cloud models and service-side tool authorization rather than local BYOK + on-device fallbacks.

### Current fork execution model

The default direct engine uses `rs_ai` for role-preserving provider calls and streaming. The optional rotary engine embeds rx4 for tools, computer use, sessions, skills, and graph-memory extraction. This replaced the former `rs_ai_core` duplication: provider routing lives in `rs_ai`, while agent behavior belongs in rx4. xAI OAuth provides both an authenticated chat catalog and the `grok-embedding-small` workspace-index route.

Model selection remains local and provider-specific. An explicit chat model has priority; otherwise Omi resolves the configured `smartest`, `balanced`, `fastest`, or `cheapest` tier. This lets chat, task, and note work use distinct tradeoffs without a hosted routing service.

### Platform boundary
Rust `cfg` gates hide or clearly fail unsupported native paths. Desktop still shares the same command contract with generated Tauri iOS/Android targets. Upstream couples more capability to platform-native trees and Omi hardware/firmware.

## Feature matrix

### Strong in this fork
- Local-first memory graph, notes, tasks, goals, insights, and focus sessions
- General chat with pinning, one dedicated Companion thread, and separate Projects with automatic Omi context and `automatic`/`always`/`exclude` source modes
- Unified Research workspace with cross-source search, AI ask with citations, and an interactive graph of files, emails, and memories
- Local Markdown notes with autosaved drafts, note chat, right-click rename, collapsible panes, and reviewed body diffs
- Direct provider BYOK + authenticated xAI OAuth catalog
- Local embeddings and profile-safe semantic workspace search
- macOS notch (`NSPanel`), meeting capture policies, Rewind timeline
- Cross-platform BLE via `btleplug` (macOS CoreBluetooth, Linux BlueZ, Windows WinRT)
- Cross-platform local model extraction when the OS exposes an on-device runtime
- Push-to-talk dictation with live Notch preview, system cursor insertion, audio ducking, and optional context-aware LLM cleanup
- Local Whisper transcription with model caching, CoreML/ANE/Metal GPU acceleration, and Hugging Face model management
- Responsive mobile layouts and onboarding over shared Svelte/Rust
- Offline-capable export and deterministic local proactive surfaces

### Stronger upstream today
- App marketplace / third-party app ecosystem
- Webhooks and broader hosted automation surfaces
- First-class native mobile and continuous cloud sync as product defaults
- Firmware and wearable/hardware product tracks
- Managed billing, metering, and server-authorized tool execution

### Intentionally outside this fork
- Managed cloud LLM routing, billing, metering, and server-authorized tool execution
- Cloud synchronization as the authoritative memory store
- Hosted service deployment and non-Tauri legacy desktop stacks
- Reviving removed Flutter/Swift-desktop/Python backend paths

## Remaining validation boundaries
- Physical-device BLE protocol coverage beyond adapter scan/connect/read/setup flows
- OS permission coverage for capture and screen recording on every target
- Provider OAuth and credentials against real accounts
- Signed/notarized release packaging
- On-device model readiness varies by OS version and hardware (Apple Intelligence, Copilot+ NPU, AICore)

## Gates

```sh
bun run check
bun run check:contracts
bun test
bun run build
cd src-tauri && cargo check && cargo test
```

See [../../docs/architecture.md](../../docs/architecture.md) and [ARCHITECTURE.md](./ARCHITECTURE.md) for the execution and data-flow map.
