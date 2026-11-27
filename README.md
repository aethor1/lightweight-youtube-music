# Music

A lightweight YouTube Music desktop client for Windows, built in Rust + Tauri. It isn't a wrapped website: it streams audio straight into memory and uses about 40 MB of RAM.

## Download

**[Download Music for Windows (x64)](https://github.com/aethor1/lightweight-youtube-music/releases/latest/download/Music_0.2.0_x64-setup.exe)**

Run the installer, then pin Music from the Start menu. The installer isn't code-signed, so Windows SmartScreen may warn you. Click **More info → Run anyway**.

## Features

- Search, albums, artists and playlists, plus your library once you sign in with Google
- Streaming playback that starts near-instantly: songs you hover and the next song in the queue are fetched ahead
- Line-synced lyrics that follow the song (from LRCLIB, falling back to YouTube Music)
- Up next keeps your recent history, loads more as you scroll, and can jump to the artist or album
- Create playlists and add songs to them from anywhere
- Offline downloads, only for the songs or playlists you choose
- Mood chips, Quick picks and a Discover page
- Media keys and the Windows media flyout, a tray icon, and a mini player
- A local `http://127.0.0.1:47831/now` endpoint (loopback only) with the current song, position and lyrics, for desktop widgets

## Build from source

Requirements: Node 20+, Rust stable, Windows 10/11.

```powershell
npm install
./scripts/fetch-binaries.ps1   # downloads the yt-dlp and deno sidecars
npm run tauri dev               # or: npm run tauri build
```

## Notes

- Your Google session cookie is stored unencrypted in `%LOCALAPPDATA%\app.music.desktop\auth.json`.
- Audio comes from YouTube via InnerTube and [yt-dlp](https://github.com/yt-dlp/yt-dlp), with [deno](https://deno.com) solving YouTube's JS challenges. If YouTube changes something, playback can break until it's fixed.
- This is not affiliated with YouTube or Google.
