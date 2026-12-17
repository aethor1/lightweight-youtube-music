#!/bin/sh
# Regenerates every app icon from src-tauri/icons/app-icon.svg, then gives macOS its own icon.icns
# drawn on Apple's icon grid (app-icon-macos.svg) so it matches other Dock icons.
set -eu
cd "$(dirname "$0")/../src-tauri/icons"
npx tauri icon app-icon.svg -o . >/dev/null 2>&1
rm -rf android ios
tmp="$(mktemp -d)"
npx tauri icon app-icon-macos.svg -o "$tmp" >/dev/null 2>&1
cp "$tmp/icon.icns" icon.icns
rm -rf "$tmp"
echo "Icons regenerated"
