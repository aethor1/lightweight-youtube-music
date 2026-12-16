#!/bin/sh
# macOS: downloads the sidecar binaries Tauri bundles (yt-dlp + deno) into src-tauri/binaries.
# Run once before `npm run tauri dev` / `npm run tauri build`.
set -eu
dir="$(cd "$(dirname "$0")/.." && pwd)/src-tauri/binaries"
mkdir -p "$dir"
triple="$(rustc -vV | sed -n 's/^host: //p')"

ytdlp="$dir/yt-dlp-$triple"
if [ ! -s "$ytdlp" ]; then
  echo "Downloading yt-dlp..."
  curl -fL --progress-bar -o "$ytdlp" "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp_macos"
  chmod +x "$ytdlp"
fi

deno="$dir/deno-$triple"
if [ ! -s "$deno" ]; then
  echo "Downloading deno..."
  tmp="$(mktemp -d)"
  curl -fL --progress-bar -o "$tmp/deno.zip" "https://github.com/denoland/deno/releases/latest/download/deno-$triple.zip"
  unzip -q "$tmp/deno.zip" -d "$tmp"
  mv "$tmp/deno" "$deno"
  chmod +x "$deno"
  rm -rf "$tmp"
fi

echo "Sidecars ready in $dir"
