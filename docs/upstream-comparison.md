# Upstream omi AI vs this fork's AI

This document compares the AI capabilities of upstream [omi](https://github.com/BasedHardware/omi) (BasedHardware) against this fork's local-first Tauri desktop product. Research is based on the upstream README, [backend deep dive](https://docs.omi.me/doc/developer/backend/backend_deepdive), [chat system architecture](https://docs.omi.me/doc/developer/backend/chat_system), [transcription pipeline](https://docs.omi.me/doc/developer/backend/transcription), [LLM gateway](https://docs.omi.me/doc/developer/backend/llm_gateway), [agent control plane](https://docs.omi.me/doc/developer/agent-control-plane), and [goal/task lifecycle](https://docs.omi.me/doc/developer/backend/goal_workstream_lifecycle) docs as of July 2026.

## Architectural overview

```mermaid
flowchart TB
  subgraph fork [This fork — local-first]
    direction TB
    FUI["Svelte 5 workspace"]
    FBR["tauri.ts bridge"]
    FCMD["Rust command layer"]
    FMEM["gbrain + SQLite (local authority)"]
    FAI["rs_ai BYOK + rs_ai_local on-device"]
    FRX["rx4 (rotary) agent engine"]
    FMEET["Meeting AI: profiles, overlay, screen+audio capture"]
    FPRO["Proactive scheduler: focus, briefing, dream, scan, skill_review, skill_curator"]
    FUI --> FBR --> FCMD
    FCMD --> FMEM
    FCMD --> FAI
    FCMD --> FRX
    FCMD --> FMEET
    FCMD --> FPRO
    FRX --> FMEM
    FPRO --> FRX
  end

  subgraph upstream [Upstream omi — cloud-first]
    direction TB
    UCLI["Native clients: Flutter mobile, Swift/Rust macOS, Windows"]
    UBLE["Omi wearable / Omi Glass (firmware)"]
    UAPI["Cloud API (FastAPI, Firebase)"]
    USTT["Deepgram / Parakeet STT (cloud WebSocket)"]
    ULLM["Managed LLM gateway (OpenAI, Anthropic, Gemini)"]
    UMEM["Firestore + Pinecone (cloud authority)"]
    UAGENT["LangGraph ReAct agent (22+ tools)"]
    UAPPS["App marketplace + webhooks"]
    UCLI --> UAPI
    UBLE --> UCLI
    UAPI --> USTT
    UAPI --> ULLM
    UAPI --> UMEM
    UAPI --> UAGENT
    UAPI --> UAPPS
  end
```

## 1. AI capabilities

| Capability | Upstream omi | This fork |
|---|---|---|
| Chat | Cloud LangGraph ReAct agent with 22+ retrieval tools, citation system, SSE streaming | Direct BYOK chat (`rs_ai`) + rotary agent loop (`RotaryEngine`) with tool execution + on-device `local_inference` provider |
| Conversation processing | Cloud LLM extracts title, overview, action items, events, memories from transcripts | Local `insight_engine` + `local_inference` extracts tasks, memories, goals, insights on-device |
| Vision | Omi Glass captures photos; cloud LLM processes them | Native screen capture → vision model (Gemini → OpenAI → Ollama) for live meeting insights |
| Transcription | Deepgram cloud STT via WebSocket (`/v4/listen`), speaker diarization, speech profiles | Deepgram WebSocket streaming for capture, listening, and meeting audio; Deepgram REST fallback for ad-hoc audio files |
| Research / unified retrieval | Cloud LangGraph ReAct agent with 22+ retrieval tools and citations across memories, files, and apps | Local Research workspace: search memories, notes, conversations, workspace files, and Gmail-synced emails; ask with cited sources; interactive graph of files, emails, and memories |
| Classification | `requires_context()` routes to no-context / agentic / persona paths | Heuristic `predict_insight` + `local_inference` classifies meeting utterances (decision/action/response) |

## 2. Agent loop

| Dimension | Upstream omi | This fork |
|---|---|---|
| Agent framework | LangGraph ReAct agent in Python backend (`backend/utils/retrieval/agentic.py`) | rx4 (rotary) Rust crate embedded as `RotaryEngine`; on-device `local_inference` provider via `local_device_provider.rs` |
| Tool execution | 22+ cloud-side tools (conversations, memories, calendar, apps) executed server-side | rx4 `ToolRegistry` with builtin FS/shell/find tools + optional `cu_*` computer-use tools |
| Tool authorization | Server-authorized; user enables apps via marketplace | Local only; no unattended external tool execution |
| Session persistence | Firestore chat sessions with `openai_thread_id` | rx4 `Session` JSONL persistence in `~/.agents/` |
| Streaming | SSE (`think:` / `data:` / `done:` frames) | Tauri `chat-stream` events (`MessageDelta`, `ToolCall`) |
| Computer use | Not available | Opt-in `Scope::ComputerUse` with `cu_*` tools (screen capture, click, type, scroll, clipboard, app/window control) via `rs_peekaboo` |
| Agent control plane | Designed: `AgentSession` / `AgentRun` / `RunAttempt` / `AdapterBinding` spec (locked for phased implementation, TypeScript runtime baseline) | Implemented: `RotaryEngine` wraps rx4 `Agent` directly; no separate control-plane service |

Upstream's agent control plane spec (June 2026) defines a multi-adapter architecture where Omi is the control plane and ACP/Hermes/OpenClaw are execution adapters beneath it. This fork's rx4 integration is a single embedded engine without the adapter abstraction.

## 3. Meeting mode

| Dimension | Upstream omi | This fork |
|---|---|---|
| Meeting detection | No native meeting detection; relies on manual recording or wearable capture | `meeting_detector.rs` detects Zoom, Teams, Meet, Webex, GoTo via mic-owner check + window-title scan with 8s off-grace |
| Live overlay | Not available | `meeting_overlay.rs`: macOS stealth `NSPanel`, invisible/minimal/full styles, opacity control, position presets, always-on-top, click-through, content protection, Dock hiding, all-Spaces |
| Meeting profiles | Not available | Six profiles (interview, sales, meeting, presentation, negotiation, exam) with tailored system prompts |
| Screen capture | Omi Glass camera captures photos for cloud processing | `screen_capture.rs`: native display/window capture, vision model analysis, periodic capture loop (default 10s) |
| Audio capture | Wearable streams audio to cloud Deepgram | `audio_capture.rs`: CoreAudio system tap, 16kHz PCM, configurable provider (Deepgram streaming default, OpenAI Whisper, opt-in local Whisper), batched loop feeding live insights |
| Local STT models | Not available | `local_stt_manager.rs`: caches `ggml-*` checkpoints from ggerganov/whisper.cpp in `~/.cache/omi/models/stt`; list/download/delete UI in Settings → Transcription |
| Live suggestions | Post-hoc: cloud LLM processes completed conversations | Real-time: heuristic + on-device inference classifies utterances as decision/action/response and emits `meeting-insight` events |
| Live Q&A | Not available | In-overlay streaming chat using the configured chat provider and the current meeting transcript as context |
| Emergency erase | Not applicable (cloud storage) | `emergency_erase`: hides overlay, clears transcript/audio, optionally quits |

## 4. Proactive assistants

| Assistant | Upstream omi | This fork |
|---|---|---|
| Focus sessions | Not available as a native feature | `focus` (every 1h): summarizes completed sessions, tracks foreground app |
| Morning briefing | Not available | `morning_briefing` (daily after 08:00 local): `proactive_briefing` from local memory |
| Dream / consolidation | Not available | `dream` (every 4h): `gbrain::run_nightly_cycle` graph consolidation |
| Workspace scan | Not available | `scan` (every 30m): workspace scan + file content indexing |
| Skill review | Not available | `skill_review` (every 2h): rx4 `BackgroundReviewer` on recent chat history |
| Skill curator | Not available | `skill_curator` (every 6h): rx4 `SkillCurator` lifecycle audit |
| Action items | Cloud-side: LLM extracts action items from transcripts; backend owns canonical tasks with confidence scoring, capture quality enforcement (≥0.8) | `task` (on-demand): directive extraction from notes with local inference |
| Goals | Cloud-side: backend owns goals with focus rank, metric tracking, append-only progress journal | `goal` (on-demand): directive extraction with local inference |
| Insights | Cloud-side: LLM generates insights from conversations | `insight` (on-demand): `insight_engine::analyze` generates insights from local memory |
| Candidates | Cloud-side: reviewable Candidates with subject discrimination, idempotency keys, account generation | Not available |
| Scheduled notifications | Cloud-side: apps can send proactive notifications | Not available (local-only, no push) |

Upstream's task/candidate lifecycle is more sophisticated: it has capture quality enforcement, confidence floors, typed payloads, idempotency keys, and account generation guards. This fork's task/goal/insight assistants are simpler local executors with directive extraction and duplicate detection.

## 5. Memory

| Dimension | Upstream omi | This fork |
|---|---|---|
| Primary store | Firestore (cloud, per-user document store) | gbrain + SQLite (local, on-device authority) |
| Vector search | Pinecone (cloud vector DB, `text-embedding-3-large` 3072 dims) | Local SQLite vector index with cosine similarity; FastEmbed (AllMiniLML6V2) or Gemini/OpenAI cloud embeddings |
| Full-text search | Not documented as a separate surface | SQLite FTS5 with porter + unicode61 tokenizer (lexical fallback when embeddings unavailable or profile mismatch) |
| Graph memory | Not available as a knowledge graph | rx4 `GraphMemory`: in-memory knowledge graph with PageRank, community detection, conversation extraction, dream consolidation |
| Memory extraction | Cloud LLM extracts structured memories (max 15 words, shareability test, max 2+2 per conversation, no duplicates) | rx4 `ConversationExtractor` extracts nodes/edges from conversations; `insight_engine` generates insights locally |
| Memory categories | `interesting`, `system`, `manual` | Tasks, memories, goals, insights — all local |
| Embedding profiles | Single cloud profile (Pinecone + OpenAI) | Profile-aware: `cloud:provider:endpoint:model` or `local:model`; prevents mixing vectors from different backends |
| Sync | Cloud sync is the default; multi-device continuity | Cloud graph enrichment is bootstrap-only when local graph is seed data; not bidirectional sync |

## 6. Skills

| Dimension | Upstream omi | This fork |
|---|---|---|
| Skill system | Not available | rx4 `SkillEngine`: self-improving skill creation from conversations |
| Skill format | N/A | JSON in `~/.agents/skills/` + `SKILL.md` with YAML frontmatter |
| Confidence | N/A | Bayesian-ish: `(successes + 1) / (total + 2)` |
| Background review | N/A | rx4 `BackgroundReviewer`: detects user corrections, non-trivial techniques, skill gaps, outdated skills |
| Curator | N/A | rx4 `SkillCurator`: lifecycle management (Active → Stale → Archived), pinning, consolidation |
| Trigger patterns | N/A | Keyword-based trigger patterns extracted from first user message |
| Skill search | N/A | Keyword search across name, description, tags, trigger patterns |
| Semantic skill matching | N/A | rx4 embeddings module: Gemini `text-embedding-004` or Ollama `nomic-embed-text` (768 dims) |

Upstream has an app marketplace where third-party apps extend Omi's capabilities (custom chat tools, personas, integrations). This is an extensibility surface, not a self-improving skill system. This fork's skill engine is autonomous: it creates, refines, and prunes skills from the user's own conversations without any marketplace.

## 7. Provider support

| Provider | Upstream omi | This fork |
|---|---|---|
| OpenAI | Managed cloud routing (gpt-5.4-mini, gpt-5.4, gpt-4.1-mini) | BYOK via `rs_ai` (user-supplied key in keychain) |
| Anthropic | Managed cloud routing (claude-sonnet-4-6) | BYOK via `rs_ai` |
| Google Gemini | Managed cloud routing (gemini-2.5-flash-lite) | BYOK via `rs_ai` + used for screen vision (`gemini-2.0-flash`) and embeddings |
| xAI (Grok) | Not documented | BYOK via `rs_ai` with dedicated OAuth transport + SDK-owned model catalog |
| OpenAI-compatible | Not documented | BYOK via custom endpoint + model name |
| Ollama (local) | Not available | Supported via `rs_ai` and rx4 `OpenAIProvider::ollama()`; used for vision (`llava`) and embeddings (`nomic-embed-text`) |
| QoS profiles | `premium`, `max`, `fair_use`, `byok` in `model_config.py` | No QoS tiers; user selects model directly |
| LLM gateway | Designed: separate gateway service with `omi:auto:chat-structured` lane, route artifacts, fallback chains | No gateway; direct provider routing in `rs_ai` |

## 8. Local inference

| Dimension | Upstream omi | This fork |
|---|---|---|
| macOS | Cloud-only (Swift/Rust desktop connects to cloud backend) | Apple Foundation Models via `rs_ai_local` (`foundationmodels`) |
| iOS | Cloud-only | Apple Foundation Models (shared Tauri iOS target) |
| Windows | Cloud-only (Node.js desktop connects to cloud backend) | Phi Silica via `rs_ai_local` (`phi-silica`) |
| Android | Cloud-only (Flutter app connects to cloud backend) | Gemini Nano via Tauri Android JNI + `com.rs_ai.GeminiNanoBridge` (ML Kit) |
| Linux | Not available | Not available (no native on-device runtime in the current SDK) |
| On-device tasks | Not available | Task/memory/goal extraction, meeting insight classification, proactive assistant extractions |
| On-device embeddings | Not available | FastEmbed (AllMiniLML6V2 / AllMiniLML6V2Q) for workspace file indexing |
| Degradation | N/A (cloud-first by design) | Graceful: missing OS runtime or permission → fallback to cloud or heuristic |

## Summary

Upstream omi is a cloud-first, multi-surface product optimized for continuous capture via wearables, cloud transcription, managed LLM routing, and an app marketplace. Its AI is server-side: LangGraph ReAct agent, Pinecone vector search, Firestore memory, Deepgram STT, and a designed (not yet shipped) agent control plane with multi-adapter support.

This fork is a local-first, single-surface desktop product optimized for privacy, on-device inference, BYOK providers, and autonomous self-improvement via the rx4 agent engine. Its AI is client-side: `RotaryEngine` with tool execution and skill creation, local gbrain/SQLite memory with FTS5 + vector search, native meeting AI with stealth overlay and live vision/audio, and a proactive scheduler that runs skill review, curation, and graph consolidation in the background.

The two products share a name and a capture-oriented philosophy but diverge fundamentally on where AI runs (cloud vs local), how memory is owned (account vs device), and whether the agent improves itself (marketplace apps vs autonomous skill engine).
