# Omi Desktop

Omi is a local-first desktop assistant built with Tauri, Svelte 5, and Rust.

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
- [`omi/`](omi/) and [`omiGlass/`](omiGlass/) — hardware and firmware references.
- [`plugins/`](plugins/) and [`sdks/`](sdks/) — extension and client SDK sources.

The app keeps its memory, chat history, workspace scan results, tasks, goals, insights, and Rewind data locally. Cloud providers are direct, user-configured routes; see the architecture document for the exact boundary.

## License

MIT — see [LICENSE](LICENSE).
