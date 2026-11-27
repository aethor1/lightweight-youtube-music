# AGENTS.md — Music (lightweight YouTube Music desktop client)

Windows-only Tauri 2 app: Rust backend in `src-tauri/src`, Svelte 5 (runes) + SvelteKit SPA in `src/`. Repo: https://github.com/aethor1/lightweight-youtube-music

## Owner preferences (must follow)
- Be concise and casual. Ask before big changes, or anything that changes the end product.
- **Never add AI attribution**: no Co-Authored-By lines, no "Generated with" footers, in commits, PRs or anything else.
- Commit and push only when asked. Commit in small steps, so every step can be rolled back.
- The app must stay fast, minimal and clean. The owner loves how quick it feels; don't add bloat.
- Stop any node or dev processes you start when you finish.

## Commands
PowerShell blocks `npm.ps1`, so use `npm.cmd` / `npx.cmd`.
- `npm.cmd install`, then `./scripts/fetch-binaries.ps1`. That downloads the yt-dlp and deno sidecars into `src-tauri/binaries`, which are gitignored.
- `npm.cmd run tauri dev`: dev loop.
- `npm.cmd run tauri build`: NSIS installer at `src-tauri/target/release/bundle/nsis/Music_<ver>_x64-setup.exe`.
- `npx.cmd svelte-check --threshold warning`: frontend type check. Keep it at 0 errors / 0 warnings.
- `cargo test --lib` (in src-tauri): 30 tests pass. The `live` test is `#[ignore]`; run it with `-- --ignored --nocapture`. It hits YouTube and streams one song in memory.
- Install locally: run the setup .exe with `/S` (installs per-user to `%LOCALAPPDATA%\Music`). Kill `music.exe` first.
- **Release:**
  1. Bump the version in `package.json`, `src-tauri/tauri.conf.json` and `src-tauri/Cargo.toml`. Write them as UTF-8 **without BOM**; PowerShell 5's `Set-Content -Encoding utf8` adds a BOM, so don't use it.
  2. Build, tag `vX.Y.Z`, and create the GitHub release with the installer as an asset.
  3. Update the README download link name.

## Architecture
- **Streaming** (`resolver.rs`, `stream.rs`): playback NEVER writes audio to disk.
  - The InnerTube ANDROID_VR URL serves the first 1 MiB of a song. A background `yt-dlp -g` URL (TV client) serves the rest. They're joined only if file size and last-modified match.
  - Fetching uses 1 MiB ranged chunks held in memory. itag 140 (AAC) is decoded as non-seekable fragmented MP4. A seek rebuilds the decoder, prepared off the audio thread (`controller.seek` → `audio::Cmd::Replace`).
  - Hover prewarm resolves URLs; the next song is prewarmed. Cold first audio is ~0.2–0.6 s, prewarmed ~4 ms.
- **Offline downloads** (`downloads.rs`): only songs the user chooses go to disk, in `<app_local_data>/downloads`. Playback prefers the local file when one exists.
- **Controller** (`controller.rs`):
  - Owns the queue and keeps ≤ 50 played items before `index`; the UI shows them as "Played".
  - `base` marks where the user's list starts, and repeat-all wraps there.
  - Radio autoplay runs at the end of the queue; `queue_more` extends it.
- **Catalog** (`yt.rs` InnerTube WEB_REMIX client, `parse.rs`, `catalog.rs`): chips, Discover (Kind::Category tiles), my playlists, create/add playlist. `browse("id|params")` is supported.
- **`now.rs`**: `GET http://127.0.0.1:47831/now` (loopback only) returns the current song, position, `at` and lyrics. The owner's **dockbar** taskbar app reads it for its media-panel lyrics (`..\dockbar\src\bar\Lyrics.tsx`, `..\dockbar\src-tauri\src\lyrics.rs`).
- **Settings** (`models::Settings`, persisted to settings.json): hotkeys, startup/tray, autoplay, prewarm, accent-from-art, reduce motion, greeting, the /now endpoint.
- **Frontend:**
  - No sidebar. Top bar (`Titlebar.svelte`): avatar/account menu (far left), back/forward, Home/Discover/Library tabs with icons, search icon, window controls (full bar height so everything shares one centre line).
  - Search: on Home the titlebar icon slides out into a bar (`SearchPopup.svelte` with `bar`, non-modal, fixed in the titlebar; it widens when `ui.pastGreeting`). Elsewhere it's a centred popup. Enter opens the full search page. Text fields never show a focus outline (global rule in `app.css`).
  - Greeting (`src/lib/greeting.ts`, Home.svelte): short phrase split around the name; typed out with a caret that blinks 3 times then fades. Bricolage Grotesque with the name in Fraunces italic. Gradient follows the song's `--accent` while playing, time-of-day colours otherwise.
  - Song changes slide in the direction of travel (`player.dir`) in the bar and the queue (flip). The bar art morphs into Now Playing (FLIP). All of it honours `reduceMotion`.
  - Up next rows show a blank duration when unknown: queues started from Home/Discover shelves have no lengths (radio items do).
- **WebView2 flags** live in `tauri.conf.json` `additionalBrowserArgs`. They must keep Tauri's default `--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection`.
  - `--disable-gpu-rasterization` cut the GPU process from 324 MB to ~143 MB.
  - Test flags without rebuilding by setting `$env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS` before launching the installed exe.

## Resource budget
Targets: GPU < 1%, CPU ≤ ~2%, RAM < ~250 MB, summed across music.exe and all msedgewebview2 children of `app.music.desktop`.

No backdrop-filter, no always-on requestAnimationFrame, no infinite CSS animations except while loading or playing. Only animate transform and opacity.

To measure:
- RAM: per-process `PrivateMemorySize64`.
- CPU: the `TotalProcessorTime` delta over 10 s, divided by the core count.
- GPU: the `\GPU Engine(pid_<pid>_*)\Utilization Percentage` counters.
- Webview processes: `msedgewebview2.exe` whose command line contains `app.music.desktop`.

Last measured, playing, with Now Playing and lyrics open (installed build plus the env flags):

| Process | CPU | GPU | RAM |
|---|---|---|---|
| music.exe | 0.14% | 0% | 19 MB |
| gpu-process | 2.97% | 0% | 201 MB |
| renderer | 1.64% | 0% | 77 MB |
| **Total** | **4.75%** | **0.00%** | **350 MB** |

Idle on Home: ~0.03% CPU, 0% GPU, ~251 MB.

## Open work (in priority order)
1. **CPU while playing is 4.75%; target ≤ 2%.**
   - GPU rasterization is off, so anything that repaints every frame is now rasterized on the CPU, and that shows up as gpu-process CPU.
   - Find what repaints continuously while playing: the lyrics glide (Lyrics.svelte rAF), the Eq bars (Eq.svelte), the scrubber fill.
   - Make lyrics move with a CSS transform transition between lines, with a timer scheduled for the next line time, instead of per-frame JS.
   - Make sure animated elements are composited (transform/opacity only) so they don't re-raster.
   - Re-measure with the table method above.
2. **RAM grows to ~350 MB with Now Playing open** (gpu-process 201 MB). Check the art-glow image size and large composited layers; aim for ~250 MB.
3. **v0.3.0 is released.** The README "Resource usage" tables hold the measured stats; update them when you re-measure. Windows may keep showing the old Tauri icon for `music.exe` from its icon cache. The fix is to clear `%LOCALAPPDATA%\Microsoft\Windows\Explorer\iconcache_*.db` and restart Explorer, but ask first, because dockbar replaces the taskbar.
4. **Untested against a real account:** `create_playlist`, `add_to_playlist`, and the `my_playlists` "editable" heuristic (`catalog.rs`). Never create junk playlists on the owner's account without asking.
5. **Known small issues:**
   - Seeking past ~65 s in the first ~5 s of a song waits up to ~2 s for the yt-dlp URL.
   - Un-shuffle drops radio items added while shuffled.
6. **New bolder icon** (`src-tauri/icons/app-icon.svg`, regenerated with `npm.cmd run tauri icon src-tauri/icons/app-icon.svg`; delete the generated android/ios folders). It's committed but not built or released yet. Rebuild, reinstall, and re-upload the v0.3.0 asset or cut v0.3.1.
7. **Dockbar shows the old or blurry Music icon.**
   - Dockbar caches icons per path in `%APPDATA%\<dockbar config>\icons_cache.json`. The user can clear it: right-click the dock and choose the "clear icon cache" item (`handleClearIconCache` in `..\dockbar\src\Dock.tsx`).
   - It's blurry because dockbar extracts icons with `SHGetFileInfoW(SHGFI_LARGEICON)` (32 px) in `..\dockbar\src-tauri\src\commands.rs` around line 1575. Switch to a 256 px source (`SHGetImageList(SHIL_JUMBO)`, or `IShellItemImageFactory::GetImage` as `icon_from_aumid` already does) for sharp icons.
8. The **dockbar** lyrics widget is written but needs dockbar rebuilt and restarted. That briefly hides the owner's taskbar, so ask first. Dockbar has no git repo.
