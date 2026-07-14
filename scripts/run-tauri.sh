#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."

if ! command -v bun >/dev/null 2>&1; then
  echo "ERROR: bun not found."
  exit 1
fi

branch=$(git branch --show-current)
upstream=$(git rev-parse --abbrev-ref --symbolic-full-name '@{upstream}' 2>/dev/null || true)
if [[ -n "$upstream" ]]; then
  read -r behind ahead < <(git rev-list --left-right --count "$upstream...HEAD")
  printf 'Tauri Omi Desktop (%s; %s ahead, %s behind %s)\n' "$branch" "$ahead" "$behind" "$upstream"
else
  printf 'Tauri Omi Desktop (%s; no upstream configured)\n' "$branch"
fi

if [[ ! -d desktop/tauri-app/node_modules ]]; then
  (cd desktop/tauri-app && bun install --frozen-lockfile)
fi

if command -v lsof >/dev/null 2>&1 && lsof -nP -iTCP:1420 -sTCP:LISTEN >/dev/null 2>&1; then
  echo "ERROR: port 1420 is already in use; leaving its process untouched."
  exit 1
fi

cd desktop/tauri-app
exec bun run tauri:dev
