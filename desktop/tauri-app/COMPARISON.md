# Omi Desktop coverage and upstream comparison

This fork ships Omi through a local-first Tauri product. Upstream Omi is a broader multi-surface stack (mobile-native clients, firmware, cloud services, app marketplace). This document records both feature coverage and architectural posture.

## Architecture at a glance

| Dimension | This fork (`desktop/tauri-app`) | Upstream Omi |
|---|---|---|
| Product surface | Single Tauri app (Svelte 5 UI + Rust core) for desktop and generated mobile targets | Multi-stack: Flutter/legacy mobile, firmware, cloud backends, web, and desktop variants |
| Source of truth | Local gbrain + SQLite on device | Cloud-backed account memory with local clients |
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

### Platform boundary
Rust `cfg` gates hide or clearly fail unsupported native paths. Desktop still shares the same command contract with generated Tauri iOS/Android targets. Upstream couples more capability to platform-native trees and Omi hardware/firmware.

## Feature matrix

### Strong in this fork
- Local-first memory graph, notes, tasks, goals, insights, and focus sessions
- Direct provider BYOK + authenticated xAI OAuth catalog
- Local embeddings and profile-safe semantic workspace search
- macOS notch (`NSPanel`), meeting capture policies, Rewind timeline
- Cross-platform BLE via `btleplug` (macOS CoreBluetooth, Linux BlueZ, Windows WinRT)
- Cross-platform local model extraction when the OS exposes an on-device runtime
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
