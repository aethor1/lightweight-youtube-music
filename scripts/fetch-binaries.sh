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

# macOS only (tauri.macos.conf.json): the Spotify import reader, src-tauri/spotify.py built with SpotAPI.
# Needs uv (https://docs.astral.sh/uv/). Delete the binary to rebuild it after editing spotify.py.
spotify="$dir/spotify-$triple"
if [ ! -s "$spotify" ]; then
  echo "Building the Spotify reader..."
  tmp="$(mktemp -d)"
  uv run -q --no-project --python 3.12 --with spotapi==2.1.3 --with pyinstaller \
    pyinstaller -y --log-level WARN --onefile --collect-all spotapi --name "spotify-$triple" \
    --distpath "$dir" --workpath "$tmp" --specpath "$tmp" "$dir/../spotify.py"
  rm -rf "$tmp"
fi

echo "Sidecars ready in $dir"
