#!/usr/bin/env bash
set -euo pipefail

app=${1:?expected macOS app bundle path}
executable="$app/Contents/MacOS/omi-desktop"
frameworks="$app/Contents/Frameworks"

test -x "$executable"
mkdir -p "$frameworks"
"$(xcrun --find swift-stdlib-tool)" --copy --scan-executable "$executable" --platform macosx --destination "$frameworks"
if ! otool -l "$executable" | awk '
  $1 == "cmd" { command = $2; next }
  command == "LC_RPATH" && $1 == "path" { print $2; command = "" }
' | grep -Fxq '@executable_path/../Frameworks'; then
  install_name_tool -add_rpath '@executable_path/../Frameworks' "$executable"
fi
codesign --force --deep --sign - "$app"
