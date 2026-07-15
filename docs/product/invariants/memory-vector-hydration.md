# INV-MEM-2: Local search resolves local records

**Status:** locked
**Statement:** Search and graph results must resolve through the local gbrain store before they appear in the desktop UI. A result without its backing local record is filtered rather than rendered as orphaned metadata.

## MUST NOT

- Render an unresolvable search or graph record.
- Treat provider or cloud metadata as local memory content.
- Leave deleted conversation data reachable through a graph projection.

## Surfaces

- `desktop/tauri-app/src-tauri/src/memory/content.rs`
- `desktop/tauri-app/src-tauri/src/commands/conversations.rs`
- `desktop/tauri-app/src/lib/tauri.ts`
- `desktop/tauri-app/src/lib/knowledge-graph.ts`

## Guard

`cargo test` and `bun test` cover local graph and conversation deletion paths.

## PR rule

Name `INV-MEM-2` when changing graph/search hydration or deletion behavior.
