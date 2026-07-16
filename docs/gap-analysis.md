# Omi Desktop gap analysis

This is a code-backed gap analysis for the Tauri product, not a parity claim against upstream Omi.

## Highest-priority gaps

| Gap | Evidence in current implementation | What closes it |
|---|---|---|
| Rotary thread continuity | A new `RotaryEngine` and `rx4::Session` are created for each Rotary chat request. | Map an Omi thread to a durable rx4 session and reload it before each turn. |
| Context parity | Direct chat adds workspace embedding hits; Rotary chat currently only adds `chat_context`. | Construct a shared context packet and pass it to both execution paths. |
| xAI OAuth parity | Direct chat has a dedicated fresh xAI OAuth token path; Rotary receives a generic OpenAI-compatible provider configuration. | Add an explicit Rotary-compatible xAI OAuth adapter or keep OAuth requests on direct chat. |
| Shared agent state | Omi's scheduler uses rx4 skill/graph capabilities, but main Rotary chat does not explicitly share its session or graph handles with the scheduler. | Make shared handles and persistence ownership explicit. |
| Release proof | Development checks cover source correctness, not signed/notarized release artifacts, hardware permissions, or authenticated provider smoke tests. | Add a release checklist with packaged-app, hardware, and OAuth verification evidence. |

## Product maturity gaps

- Workspace scanning and embeddings need real-user corpus validation for relevance, sensitive-file exclusions, and incremental re-indexing.
- Meeting overlay, screen capture, audio capture, and Bluetooth controls need device-level regression coverage; build success cannot prove macOS permissions or hardware behavior.
- Notes require an end-to-end review flow test that covers assistant-generated updates as well as manual edits.
- Model tiers and saved model choices require live provider-catalog regression coverage for every supported provider.

## What is already in place

Omi Desktop has a local data authority, a direct streaming chat path, optional Rotary agentic chat, workspace scanning and embeddings, Markdown notes with review-before-overwrite, projects and companion context, proactive assistants, native meeting capabilities, and Tauri mobile target generation. The remaining work is primarily integration parity and production proof rather than a missing product foundation.

```mermaid
flowchart LR
  Foundation["Implemented local-first product foundation"] --> Parity["Unify direct and Rotary context/session behavior"]
  Parity --> Proof["Run packaged OAuth, hardware, and corpus smoke tests"]
  Proof --> Release["Signed, reproducible Omi Desktop release"]
```
