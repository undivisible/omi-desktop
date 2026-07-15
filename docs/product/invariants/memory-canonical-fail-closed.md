# INV-MEM-3: No cloud fallback for local memory

**Status:** locked
**Statement:** Local gbrain memory is the desktop authority. A cloud graph may enrich an empty bootstrap graph, but a failed cloud request must not replace or discard established local memory.

## MUST NOT

- Treat cloud graph data as the primary local-memory store.
- Clear local memory because cloud enrichment fails.
- Fall back to a second local memory database when the gbrain store is unavailable.

## Surfaces

- `desktop/tauri-app/src-tauri/src/memory/`
- `desktop/tauri-app/src/lib/knowledge-graph.ts`
- `desktop/tauri-app/src/lib/tauri.ts`

## Guard

`cargo test` and `bun test` cover the local memory and graph boundary.

## PR rule

Name `INV-MEM-3` when changing cloud graph enrichment or local-memory fallback behavior.
