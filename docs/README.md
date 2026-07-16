# Omi Desktop documentation

Omi Desktop is the MIT-licensed local-first desktop product in this repository. Its packaged application name is **Omi Desktop** and its Cargo executable is `omi-desktop`.

```mermaid
flowchart LR
  UI["Svelte 5 desktop UI"] --> Bridge["Tauri command bridge"]
  Bridge --> Local["Local gbrain + SQLite"]
  Bridge --> Direct["rs_ai direct chat"]
  Bridge --> Rotary["rx4 Rotary agent loop"]
  Direct --> Providers["User-configured providers"]
  Rotary --> Providers
```

## Product and engineering

- [Architecture](architecture.md) — product, local-data, AI, and native-capability boundaries.
- [Feature guide](features.md) — implemented product surfaces and their boundaries.
- [Rotary integration](rotary-integration.md) — the direct and agentic chat paths, with the current consolidation plan.
- [Gap analysis](gap-analysis.md) — verified product and production-readiness gaps.
- [Desktop development](../desktop/tauri-app/README.md) — setup, verification, and generated mobile targets.
