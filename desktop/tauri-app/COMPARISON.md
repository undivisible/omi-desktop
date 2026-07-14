# Rust Backend — Unique Features vs Native Swift Omi

Only what's **new or different** from the native Swift app (`desktop/macos/Desktop/`). Everything else is a straight port.

## Architecture — Different

| | Native Swift | Rust Backend |
|---|---|---|
| Memory store | Firestore + local GRDB | SQLite via **gbrain** (FTS5 + typed edges + vector) |
| Auth | Firebase Auth + Keychain | Firebase SDK session refresh + OAuth PKCE (ChatGPT, Grok, Claude) + BYOK API keys + macOS Keychain |
| Frontend | SwiftUI | Any (Svelte 5 via Tauri, or Swift via HTTP bridge) |
| Backend | Separate Rust service (gRPC + HTTP) | Embedded Rust modules (same code can serve any frontend) |

## Rust Modules — Portable

| Module | Lines | Purpose | Portable to Swift? |
|--------|-------|---------|-------------------|
| `memory/` | split modules | gbrain BrainEngine: graph CRUD, FTS5, hybrid search, chat history | ✅ Pure Rust, no Tauri |
| `scan.rs` | 402 | Workspace scanning: project/tech detection, file histogram, caching | ✅ Pure Rust |
| `oauth.rs` | 764 | OAuth PKCE for ChatGPT, Grok, Claude | ⚠️ Local web server |
| `keychain.rs` | 70 | macOS Keychain via `security` CLI | ✅ macOS built-in |
| `hotkeys.rs` | 130 | Carbon EventTap global hotkey registration | ⚠️ macOS Carbon |
| `stt.rs` | 140 | Deepgram WebSocket STT streaming | ⚠️ tokio-tungstenite |
| `gmail.rs` | 120 | Google Gmail REST API | ✅ Standalone HTTP |
| `firestore.rs` | 170 | Firestore REST CRUD (read/write/update/delete) | ✅ Standalone HTTP |

## gbrain Memory — Beyond Native

| Feature | Native Swift | Rust (gbrain) |
|---|---|---|
| Graph DB | GRDB custom tables | `pages`, `links`, `tags`, `chunk_vectors`, `facts`, `timeline`, `open_loops` |
| Full-text search | Tablescan | FTS5 virtual table (`pages_fts`) |
| Hybrid search | — | BM25 + `HashEmbedder` vector rank fusion |
| Typed edge inference | manual | `infer_typed_edges()` from body content |
| Dream cycle | — | `close_stale_open_loops()` auto-archive |
| Chat history | Firestore | Local `chat` table (same DB, offline) |
| Brain stats | — | `brain_stats()` page/link/tag/loop/fact count |
| Local file scanning | GRDB custom | gbrain pages + links + tags + file type histogram |

## Settings — 14 vs 10 Native

**New sections (not in native):**
- AI Chat — provider mode, mobile system prompt, backend auth, Firestore toggle
- Memory — DB stats, rescan, 10 creed-style subsections
- Shortcuts — click-to-capture keybinding
- Advanced — system prompt override

**Simplified:**
- Developer Keys → merged into Providers (18 unified API key inputs)
- Assistants → system prompt is SSOT

**Restored parity:**
- Accounts & Billing → authenticated subscription, trial, and customer-portal flows
- Help from Founder → embedded Crisp chat with authenticated unread badge and permission-respecting native notifications

## Connectors — What's Different

| Connector | Implementation | New vs Native |
|---|---|---|
| Local files scan | `scan.rs` filesystem walk → gbrain pages | New: persisted custom roots, project/tech detection, file histogram, caching |
| Calendar (EventKit) | Swift one-shot → Rust graph | Same as native |
| Apple Notes | Direct NoteStore.sqlite read | Same approach |
| Gmail | Atom import plus internal token-based Google REST sync | No user-facing Gmail OAuth flow yet |
| ChatGPT log | Text paste → graph nodes | Same as native |
| Claude log | Text paste → graph nodes | Same as native |

## OAuth — Same 3 Providers

| Provider | Client | Flow |
|---|---|---|
| OpenAI / ChatGPT | `app_EMoamEEZ73f0CkXaXp7hrann` | PKCE S256, localhost:1455 |
| xAI / Grok | `b1a00492-073a-47ea-816f-4c329264a828` | PKCE S256, 127.0.0.1:56121 |
| Anthropic / Claude | setup-token import | Token or credential file |

Same providers as native Swift app. Only difference: our OAuth runs in-process (Rust HTTP server), native uses `CloudConnectorFormAutomation` (Safari WebViewController).

## Scan — Extended

| | Native Swift | Rust |
|---|---|---|
| Project markers | basic set | 17 markers (+ Docker, Nix, Bun, pnpm, Gradle) |
| Tech detection | — | 10 techs from markers |
| File types | — | histogram output |
| Caching | — | 30s in-memory TTL |
| Duration | — | `duration_ms` tracked |

## Current Implementation Status

- The memory store is organized into `memory/db.rs`, `memory/content.rs`, `memory/assist.rs`, `memory/tasks.rs`, and shared types in `memory/structs.rs`.
- Onboarding keeps permission and AI-provider step state in dedicated Svelte components.
- The workspace context surface is isolated in `src/lib/components/ContextPanel.svelte`; it owns graph, focus, insight, and live-note tabs.
- Memory, assistant configuration and results, exports, local imports, capture controls, native BLE discovery/connect/read operations, and Rewind timeline/action/goal/transcript operations are exposed through compact Svelte workflows.
- Rewind captures permitted frames automatically when enabled, with duplicate suppression and retention pruning. Chat streaming handles fragmented SSE and interrupted responses; startup classifies expired Keychain sessions for recovery.
- Backend conversation lists preserve recent local titles and active recordings when their response shape is recognized; unknown server payloads pass through unchanged.
- Chat threads and drafts reload locally per active thread, and the Tauri command contract checks frontend invoke names against the native registry.
- A debug Tauri process and the development web surface have been launched locally; this verifies launch and rendering, not external permissions, real hardware, or cloud-provider credentials.
- This branch remains a development implementation. It is not a declared replacement for the native app and is not release-ready.

## Still Missing

- Insight ML engine
- Full Gmail API push/subscription
- Device-specific BLE protocol parity beyond the implemented storage command/list/stream flow and Wi-Fi setup.
- Sustained physical-device and screen-permission end-to-end coverage for system-audio capture. The macOS tap mixes microphone and system PCM into Deepgram, and finalized transcript segments persist locally.
- Full Rewind index parity and HEVC video encoding. Vision OCR, automatic JPEG capture with frame-sequence playback, finalized transcript segments, and bounded WAV recordings persist locally; selected persisted JPEG frames and WAV recordings have bounded local previews.
- Broader autonomous assistant planning and provider-backed execution. The compact local `focus` executor records deterministic summaries without network calls, while explicit task/memory/goal extraction can use Foundation Models after AI consent.

## Branch Structure

| Branch | Contains |
|--------|----------|
| **`tauri-app-latest`** | Everything — monolithic PR branch |
| `feat/tauri-core` | Core skeleton + routing |
| `feat/tauri-settings` | 14 settings sections |
| `feat/tauri-gbrain` | memory store + scan.rs |
| `feat/tauri-pages` | Feature pages |
| `feat/tauri-notch` | Notch overlay |
| `feat/tauri-connectors` | OAuth + connectors |

## Gates

```
cd desktop/tauri-app && bun run check
cd desktop/tauri-app && bun run check:contracts
cd desktop/tauri-app && bun run build
cd desktop/tauri-app/src-tauri && cargo check
cd desktop/tauri-app/src-tauri && cargo test
cd desktop/tauri-app && bun run tauri:dev
```
