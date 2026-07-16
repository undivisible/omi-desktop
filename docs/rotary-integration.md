# Rotary integration in Omi Desktop

Omi Desktop embeds [rx4](https://crates.io/crates/rx4), the Rotary agent harness. Omi owns product UI, provider settings, local-data policy, and assistant scheduling. Rotary owns agent-loop capabilities: scopes, tool execution, permissions, streamed events, skills, and graph-memory primitives.

## Current request path

```mermaid
flowchart TD
  UI["Svelte chat"] --> Command["chat_completion"]
  Command --> Choice{"engine setting"}
  Choice -->|"direct"| Direct["backend_bridge + rs_ai"]
  Direct --> Context["chat_context + workspace semantic retrieval"]
  Context --> Provider["Provider or xAI OAuth transport"]
  Choice -->|"rotary"| Rotary["new RotaryEngine for this request"]
  Rotary --> Agent["rx4 Agent + tools + scope"]
  Agent --> Compat["OpenAI-compatible provider"]
  Provider --> Persist["Omi chat history + background extraction"]
  Compat --> Persist
```

Both routes save user and assistant messages to Omi's local store and run the same background extraction after a response. They are not yet one unified context or session system.

## What is intentionally split

| Concern | Omi Desktop | Rotary / rx4 |
|---|---|---|
| Product policy | UI, projects, companion, notes, provider selection, scheduling | Exposes capabilities only |
| Conversation record | Omi thread history in local gbrain/SQLite | `Session` APIs and JSONL persistence |
| Provider transport | `rs_ai`, including xAI OAuth-specific handling | OpenAI-compatible, Anthropic, Ollama, and custom routes |
| Agent behavior | Selects when to use the agentic path | Loop, scopes, tools, permissions, events, skills |

## Verified gap: session and retrieval parity

`chat_completion_rotary` currently constructs a new `RotaryEngine` per request. The selected Omi thread is persisted, but its rx4 `Session` is not loaded or saved under that thread identifier. The direct path also performs workspace semantic retrieval before calling the provider; the Rotary path currently supplies `chat_context` but does not make the same embedding search.

That makes the boundary clear rather than broken: direct chat is the richer provider/context path today, while Rotary supplies the agent loop. It is not yet correct to describe Rotary chat as a durable per-thread rx4 session or as having identical workspace retrieval.

## Consolidation sequence

1. Build one Rust `ChatContext` for thread history, project context, automatic Omi context, and workspace retrieval.
2. Give each Omi thread a stable rx4 session location and load/save it around agent turns.
3. Route provider capabilities explicitly: preserve xAI OAuth through the direct transport until Rotary has an equivalent adapter.
4. Share skill and graph-memory handles deliberately between the chat path and proactive assistants.

These are implementation targets, not completed behavior. They preserve the present host/engine split while removing duplicate context assembly and ephemeral agent state.
