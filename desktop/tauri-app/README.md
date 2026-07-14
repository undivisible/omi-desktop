# Omi Tauri Desktop

This is the in-progress Tauri desktop implementation for Omi. It is developed alongside the native Swift macOS application and is not yet a production replacement.

## Requirements

- Bun
- Rust toolchain
- Tauri platform prerequisites for the host operating system

## Development

From this directory:

```sh
bun run check
bun run check:contracts
bun run build
bun run check:launcher
bun run tauri:dev
bun run tauri:bundle:debug
```

Validate the native crate separately:

```sh
cd src-tauri
cargo check
cargo test
```

`../../run-tauri.sh` installs missing locked dependencies and launches the same development command from the repository root. It reports the checked-out branch's ahead/behind counts against its configured upstream. `bun run tauri:dev` launches the development bundle without terminating an existing process using the Vite ports; stop the process that owns those ports or use it directly. Do not use either command as evidence that all native permissions, connector flows, or release packaging are complete; exercise the relevant native path before relying on a feature.

`bun run tauri:bundle:debug` embeds the Swift runtime required by the local Foundation Models build, adds the bundle Frameworks rpath, and ad-hoc signs the debug bundle. It is for local smoke tests only; release artifacts must embed the runtime before their normal Developer ID signing and notarization flow.

## Mobile

The Tauri iOS and Android targets live in `src-tauri/gen/apple` and `src-tauri/gen/android`. They share the frontend and Rust memory/network commands, while the macOS-only tray, notch, CoreAudio capture, and `btleplug` device implementation remain unavailable on mobile. Recreate a target with `bun run tauri:ios init --ci` or `bun run tauri:android init --ci`; build or run it with the matching `tauri:ios` or `tauri:android` script. iOS declares microphone use in `src-tauri/Info.ios.plist`, targets iOS 15 to match the Flutter app, and Android declares `RECORD_AUDIO` in its generated manifest.

## Layout

- `src/` contains the Svelte 5 application and the workspace, onboarding, graph, insight, and note surfaces.
- `src/lib/tauri.ts` is the frontend boundary for native commands.
- `src-tauri/src/` contains the Tauri command layer and Rust services.
- `src-tauri/src/memory/` owns the split gbrain-backed memory store.

## Current Scope

The app includes onboarding, workspace context views, local memory scanning with persisted custom roots including `~/…` paths, graph and live-note views, focus sessions, insights, settings, connector flows, locally persisted chat threads and drafts, capture controls, native BLE discovery/connect/read operations, assistant-result history, Rewind timeline/action/goal/transcript workflows with manual screen-frame capture, exports, and the notch overlay. The command contract check verifies frontend invoke names have registered Tauri handlers; it does not validate payload shapes or runtime behavior.

This is still a development implementation. On macOS, BLE discovery, connection, standard Device Information reads, characteristic reads, storage command/list/stream flows, and Wi-Fi setup use Rust `btleplug`; scan cancellation stops the native adapter and prevents stale results from being applied, while physical-device protocol parity remains incomplete. Capture uses CoreAudio through Rust `cpal` and can stream microphone PCM to Deepgram when a configured key is present, retaining finalized chunks while showing the current interim result; meeting capture can instead use the permitted system-audio tap, which mixes microphone and system PCM before the same Deepgram handoff. Stopping requests provider finalization before the connection closes, and overlapping starts are rejected without leaving capture active. Final transcript segments and bounded local WAV recordings persist into the Rewind timeline. When enabled and already permitted, Rewind captures frames automatically with duplicate suppression, retention, and configured frontmost-app exclusions; expired screenshots and their local observations are removed together, while selected timeline rows can show bounded local JPEG and WAV previews and frame-sequence playback. HEVC video encoding, cloud upload/WAL synchronization, release packaging, and full permission/device end-to-end coverage remain incomplete. See [../../overview.md](../../overview.md) and [COMPARISON.md](COMPARISON.md) for the current implementation boundary.
