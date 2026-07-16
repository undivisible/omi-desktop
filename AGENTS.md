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

## rx4 (rotary) integration

- The fork embeds the `rx4` crate (published as `rx4` on crates.io, local path `../../rotary`) as its agent engine. `rotary_engine.rs` wraps rx4's `Agent`.
- New agent capabilities (tools, scopes, session persistence, computer-use) land in the rotary crate first, then are exposed through `RotaryEngine` and the Tauri command layer.
- The `skill_review` and `skill_curator` proactive assistants depend on rx4's `BackgroundReviewer` and `SkillCurator`. Changes to those rx4 modules require updating `assistants.rs`.
- Skills persist in `~/.agents/skills/` as JSON and `SKILL.md` files. Do not change the skill directory or format without coordinating with the rotary crate.
- The `engine` setting (`"direct"` default, `"rotary"` optional) controls whether chat routes through `backend_bridge` or `RotaryEngine`.
- **Dual AI path:** The `"direct"` path uses `rs_ai` / `rs_ai_core` for role-preserving BYOK provider routing; the `"rotary"` path uses `rx4` for the full agent loop with tools, sessions, and skills. The consolidation direction is toward `rx4` — new agent capabilities land in rotary first. The `rs_ai` direct path remains the default for simple chat until feature parity is reached.

## Meeting AI

- Meeting AI is macOS-only for the overlay and audio capture; screen capture works on macOS via `rs_peekaboo` and `screencapture`. Other platforms fail clearly.
- `meeting_overlay.rs` applies stealth (`NSWindowSharingType::None`, `NSApplicationActivationPolicy::Accessory`). Do not remove content protection or Dock hiding — they prevent the overlay from appearing in screen shares and recordings.
- `emergency_erase` must hide the overlay and clear buffered transcript/audio before any other cleanup. It is the safety exit for sensitive content.
- Meeting profiles (`meeting_profiles.rs`) are ported from cheating-daddy's prompt templates. Profile prompts are the product surface for live suggestions; changes to prompts should be tested against the profile test suite.
- Screen vision uses provider precedence: Gemini → OpenAI → Ollama. Audio transcription uses OpenAI Whisper. Both read keys from the keychain.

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
