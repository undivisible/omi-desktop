# Omi Desktop

Omi Desktop is the product in this fork. It uses Svelte 5 for the UI and Rust through Tauri for local data, native capabilities, and AI provider requests.

## Requirements

- Bun
- Rust toolchain
- Tauri platform prerequisites for the host operating system

## Development

From this directory:

```sh
bun install --frozen-lockfile
bun run tauri:dev
```

## Verification

```sh
cd ..
make preflight
```

This runs the frontend check, command contract check, frontend tests, production build, Rust format check, clippy, and Rust tests.

`../../scripts/run-tauri.sh` installs locked dependencies when needed and launches the same development command from the repository root. It leaves an existing Vite process alone; stop the process using port 1420 before launching another instance.

## Layout

- `src/` — Svelte workspace, onboarding, settings, chat, graph, context, research, projects, and Rewind surfaces.
- `src/lib/tauri.ts` — the frontend-to-native command boundary.
- `src-tauri/src/` — Tauri commands and Rust services.
- `src-tauri/src/memory/` — gbrain-backed local memory.

## Platforms

The generated Tauri iOS and Android targets live in `src-tauri/gen/apple` and `src-tauri/gen/android`. They share the frontend and Rust command layer. The notch, CoreAudio capture, and Bluetooth implementation are desktop-specific and are capability-gated.

See [../../docs/architecture.md](../../docs/architecture.md) for the product pipeline and explicit scope boundary.
