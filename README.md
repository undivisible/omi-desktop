# Omi Desktop

Omi Desktop is a local-first desktop assistant built with Tauri, Svelte 5, and Rust. Its packaged application name is **Omi Desktop** and its Cargo executable is `omi-desktop`.

## Development

```sh
git clone https://github.com/undivisible/omi.git
cd omi/app
bun install --frozen-lockfile
bun run tauri:dev
```

Requirements: Bun, Rust, and the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) for your host platform.

## Verification

```sh
make preflight
```

This runs the frontend check, command contract check, frontend tests, production build, Rust format check, clippy, and Rust tests.

## Layout

- [`app/`](app/) — the desktop product.
- [`docs/architecture.md`](docs/architecture.md) — product, data, and AI pipeline map.
- [`docs/README.md`](docs/README.md) — feature guide, agent-engine boundary, and known gaps.

The app keeps its memory, chat history, workspace scan results, tasks, goals, insights, and Rewind data locally. Cloud providers are direct, user-configured routes; see the architecture document for the exact boundary. iOS and Android targets are generated inside `app/src-tauri/gen` and share the same Svelte and Rust application layers.

## Rollback pin

To return to the UI before the top-tabs / omnibar / Paper redesign, check out the pre-redesign commit:

```sh
git checkout b39c5c2f1f
```

You can also use the local `pre-redesign` tag if it exists.

## License

MIT — see [LICENSE](LICENSE).
