TAURI_DIR := desktop/tauri-app

.PHONY: setup check contracts test build rust-check preflight dev

setup:
	cd $(TAURI_DIR) && bun install --frozen-lockfile

check:
	cd $(TAURI_DIR) && bun run check

contracts:
	cd $(TAURI_DIR) && bun run check:contracts

test:
	cd $(TAURI_DIR) && bun test

build:
	cd $(TAURI_DIR) && bun run build

rust-check:
	cargo fmt --manifest-path $(TAURI_DIR)/src-tauri/Cargo.toml --check
	cargo clippy --manifest-path $(TAURI_DIR)/src-tauri/Cargo.toml --all-targets --all-features -- -D warnings
	cargo test --manifest-path $(TAURI_DIR)/src-tauri/Cargo.toml

preflight: check contracts test build rust-check

dev:
	bash scripts/run-tauri.sh
