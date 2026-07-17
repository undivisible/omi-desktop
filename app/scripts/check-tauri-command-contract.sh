#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."

frontend_commands=$(mktemp)
registered_commands=$(mktemp)
trap 'rm -f "$frontend_commands" "$registered_commands"' EXIT

rg -INo --replace '$1' 'invoke(?:<[^>]+>)?\("([^"]+)"' src | sort -u > "$frontend_commands"
awk '/invoke_handler\(tauri::generate_handler!\[/{inside=1;next} inside && /\]\)/{exit} inside{gsub(/^[[:space:]]+|,[[:space:]]*$/, ""); if ($0 ~ /^[a-zA-Z_][a-zA-Z0-9_]*$/) print}' src-tauri/src/lib.rs | sort -u > "$registered_commands"

missing=$(comm -23 "$frontend_commands" "$registered_commands")
if [[ -n "$missing" ]]; then
  printf 'Frontend commands without registered Tauri handlers:\n%s\n' "$missing" >&2
  exit 1
fi

printf 'Tauri command contract: %s frontend commands registered.\n' "$(wc -l < "$frontend_commands" | tr -d ' ')"
