# Omi Desktop feature guide

Omi Desktop is an MIT-licensed, local-first desktop assistant. Local gbrain and SQLite storage are authoritative; provider credentials stay on the machine.

## Product surfaces

| Surface | Current capability |
|---|---|
| Chat | Streaming provider chat, Markdown rendering, saved conversations, pinning, companion, projects, and per-provider model tiers. |
| Context | Workspace scanning for supported text/document formats, local FTS and embeddings, notes, recordings, chats, and automatic Omi context. |
| Notes | Live Markdown editing, review-before-overwrite, inline titles, tree navigation, and note-scoped chat. |
| Memory | Local memory graph, semantic search, background extraction, and proactive dream consolidation. |
| Meetings | macOS overlay, screen capture, system-audio capture, live transcript, profiles, and generated meeting artifacts. |
| Assistants | Local scheduler for focus, briefing, dream, workspace scan, skill review, and skill curation. |
| Hardware | Bluetooth onboarding and device controls through the desktop capability layer. |
| Providers | Local keychain-backed BYOK configuration, xAI OAuth, authenticated model catalogs, and on-device runtimes where the platform supports them. |

## AI execution paths

```mermaid
flowchart TD
  Chat["Chat request"] --> Select{"Engine"}
  Select -->|"direct (default)"| Direct["rs_ai role-preserving provider request"]
  Select -->|"rotary"| Agent["rx4 tools, scopes, and streamed events"]
  Direct --> Store["Persist Omi conversation and local memory"]
  Agent --> Store
```

The direct path is the default for provider-specific chat and OAuth handling. The Rotary path adds the rx4 agent loop and opt-in computer-use tools. See [Rotary integration](rotary-integration.md) for the current boundary and [gap analysis](gap-analysis.md) for the work required to make the paths fully equivalent.
