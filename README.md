# Music

A lightweight YouTube Music desktop client for Windows and macOS, built in Rust + Tauri. It isn't a wrapped website: audio streams straight into memory, and the UI is a small native-webview app.

## Download

**[Download Music for Windows (x64)](https://github.com/aethor1/lightweight-youtube-music/releases/latest/download/Music_0.4.1_x64-setup.exe)**

Run the installer, then pin Music from the Start menu. The installer isn't code-signed, so Windows SmartScreen may warn you. Click **More info → Run anyway**.

## Features

- Search, albums, artists and playlists, plus your library once you sign in with Google
- Streaming playback that starts near-instantly: songs you hover and the next song in the queue are fetched ahead
- Line-synced lyrics that follow the song (from LRCLIB, falling back to YouTube Music)
- Up next keeps your recent history, loads more as you scroll, and can jump to the artist or album
- Create playlists and add songs to them from anywhere
- Offline downloads, only for the songs or playlists you choose
- macOS: a Spotify library (Settings → Library): your Spotify playlists and liked songs play from YouTube Music, and songs YouTube Music doesn't have play in the Spotify app, which Music controls
- Mood chips, Quick picks and a Discover page
- Media keys and the Windows media flyout / macOS Now Playing, a tray (menu bar) icon, and a mini player
- A local `http://127.0.0.1:47831/now` endpoint (loopback only) with the current song, position and lyrics, for desktop widgets

## Resource usage

> These numbers were only tested on my computer (Windows 11). Yours may differ depending on hardware, display scaling, drivers and your WebView2 version.

The totals cover every process the app uses: `music.exe` plus all of its WebView2 child processes.

| State | CPU | GPU | RAM |
|---|---|---|---|
| Idle on Home | ~0.03% | 0% | ~251 MB |
| Playing, with Now Playing + lyrics open | ~4.75% | 0% | ~350 MB |

Per process, while playing:

| Process | CPU | GPU | RAM |
|---|---|---|---|
| music.exe (Rust: audio, streaming, YouTube client) | 0.14% | 0% | 19 MB |
| WebView2 GPU process | 2.97% | 0% | 201 MB |
| WebView2 renderer (the UI) | 1.64% | 0% | 77 MB |
| WebView2 browser + helpers | ~0% | 0% | ~52 MB |

The fetch-ahead playback timings, from the same machine:

| Case | Click → sound |
|---|---|
| Next song in the queue | ~4 ms |
| Song you hovered first | ~0.1–0.2 s |
| Cold click | ~0.2–0.6 s |

How these were measured:
- CPU: the processor-time delta over 10 s, divided by the core count.
- GPU: Windows `GPU Engine` utilization counters.
- RAM: private bytes.
- CPU while playing is still being worked on; the target is ≤ 2%.

## Build from source

Requirements: Node 20+, Rust stable, Windows 10/11.

```powershell
npm install
./scripts/fetch-binaries.ps1   # downloads the yt-dlp and deno sidecars
npm run tauri dev               # or: npm run tauri build
```

### macOS

Requirements: Node 20+, Rust stable, Xcode command line tools, macOS 11+, and [uv](https://docs.astral.sh/uv/) to build the Spotify reader.

```sh
npm install
./scripts/fetch-binaries.sh     # downloads yt-dlp and deno, builds the Spotify reader
npm run tauri dev               # or: npm run tauri build
```

`npm run tauri build` writes `src-tauri/target/release/bundle/macos/Music.app` and a `.dmg` next to it in `bundle/dmg`. The build is ad-hoc signed without the hardened runtime (re-signing yt-dlp with it breaks its bundled Python), and not notarized: it runs on the Mac that built it; on another Mac, open it once, then allow it in System Settings → Privacy & Security → Open Anyway. macOS settings live in `src-tauri/tauri.macos.conf.json` (native traffic lights, app/dmg targets) and are merged over `tauri.conf.json` automatically.

## Notes

- Your Google session cookie is stored unencrypted in `%LOCALAPPDATA%\app.music.desktop\auth.json` (macOS: `~/Library/Application Support/app.music.desktop/auth.json`).
- Audio comes from YouTube via InnerTube and [yt-dlp](https://github.com/yt-dlp/yt-dlp), with [deno](https://deno.com) solving YouTube's JS challenges. If YouTube changes something, playback can break until it's fixed.
- Spotify import uses [SpotAPI](https://github.com/Aran404/SpotAPI) (GPL-3.0, Spotify's unofficial web-player API), built from `src-tauri/spotify.py` into a separate `spotify` helper that only runs while importing. Spotify can change or block it, and using it is against Spotify's terms. The Spotify session cookie is stored unencrypted in `spotify.json` next to `auth.json`.
- This is not affiliated with YouTube, Google or Spotify.
