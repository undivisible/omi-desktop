# Omi Desktop

Omi Desktop is a local-first desktop assistant built with Tauri, Svelte 5, and Rust. Its packaged application name is **Omi Desktop** and its Cargo executable is `omi-desktop`.

## Development

```sh
git clone https://github.com/undivisible/omi.git
cd omi/desktop/tauri-app
bun install --frozen-lockfile
bun run tauri:dev
```

Requirements: Bun, Rust, and the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) for your host platform.

## Verification

```sh
cd desktop/tauri-app
bun run check
bun run check:contracts
bun test
bun run build
cd src-tauri && cargo check && cargo test
```

## Layout

- [`desktop/tauri-app/`](desktop/tauri-app/) — the desktop product.
- [`docs/architecture.md`](docs/architecture.md) — product, data, and AI pipeline map.
- [`docs/README.md`](docs/README.md) — feature guide, agent-engine boundary, and known gaps.

The app keeps its memory, chat history, workspace scan results, tasks, goals, insights, and Rewind data locally. Cloud providers are direct, user-configured routes; see the architecture document for the exact boundary. iOS and Android targets are generated inside `desktop/tauri-app/src-tauri/gen` and share the same Svelte and Rust application layers.

## License

MIT — see [LICENSE](LICENSE).
