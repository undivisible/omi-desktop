<!-- SINGLE SOURCE OF TRUTH for all agent instructions in this repo (Claude Code, Codex, and any other agent). -->
<!-- CLAUDE.md is a thin pointer to this file. Add or change rules HERE, never in CLAUDE.md. -->
<!-- Format spec: https://agents.md | Codex guidance: https://developers.openai.com/codex/guides/agents-md -->

# Omi Tauri Agent Guide

This fork ships Omi Desktop through `desktop/tauri-app`: Svelte 5 renders the UI and Rust owns local data, native capabilities, and AI routing. `docs/architecture.md` and `desktop/tauri-app/ARCHITECTURE.md` are the architecture source.

## Workflow

- Use Bun for every JavaScript or TypeScript command.
- Run `make setup` before the first build in a fresh checkout.
- Run `make preflight` before committing. It runs the frontend check, command contract, frontend tests, production build, Rust format check, and Rust tests.
- Run `make dev` or `cd desktop/tauri-app && bun run tauri:dev` for local development.
- Run `cd desktop/tauri-app && bun run tauri:bundle:debug` to validate a packaged desktop build.

## Scope

- Implement product behavior in `desktop/tauri-app/src` and `desktop/tauri-app/src-tauri/src`.
- Keep all provider keys local. Do not add telemetry or embed credentials.
- Keep platform-specific capabilities behind their existing platform gates.
- Retain the generated mobile targets in `desktop/tauri-app/src-tauri/gen/apple` and `desktop/tauri-app/src-tauri/gen/android`; they share the Svelte and Rust application layers.
- Do not revive the removed Flutter, Swift desktop, Python backend, Windows, or legacy mobile stacks.

## Quality

- A behavior change needs a focused regression or behavior test.
- Exercise the changed user-facing path when the environment permits; state the limitation plainly when it does not.
- Do not add untracked `TODO`, `FIXME`, or `HACK` markers.
- Update the relevant architecture or development document when a command, service boundary, or product behavior changes.
- Never add purple to the UI.

## Git

- This is the fork product surface. Never push to `upstream`.
- Follow the fork owner's requested branch and landing process.
- Keep commits focused and verify the relevant checks before pushing.
