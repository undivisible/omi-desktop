# INV-MEM-1: One local memory authority

**Status:** locked
**Statement:** gbrain-backed local storage is the authoritative memory store for Omi Desktop. Pages, links, notes, tasks, goals, and conversation content share that store and are projected into the UI from Rust commands.

## MUST NOT

- Create a second authoritative local memory database for one UI surface.
- Make frontend cache data the source of truth for graph or task state.
- Replace established local memory with cloud data.

## Surfaces

- `desktop/tauri-app/src-tauri/src/memory/`
- `desktop/tauri-app/src-tauri/src/commands/conversations.rs`
- `desktop/tauri-app/src/lib/tauri.ts`
- `desktop/tauri-app/src/lib/components/MemoryGraph.svelte`

## Guard

`cargo test` exercises local memory operations; `bun test` covers graph and memory adapters.

## PR rule

Name `INV-MEM-1` when changing local-memory ownership or persistence.
