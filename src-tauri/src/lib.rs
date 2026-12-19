mod audio;
mod catalog;
mod controller;
mod downloads;
mod lyrics;
mod now;
#[cfg(any(target_os = "macos", windows))]
#[cfg_attr(windows, path = "overlay_win.rs")]
mod overlay;
mod media;
mod models;
mod palette;
mod parse;
mod resolver;
mod spotify;
mod stream;
mod vibe;
mod yt;

use controller::{Controller, Repeat};
use models::*;
use parking_lot::Mutex;
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::Arc,
};
use tauri::{
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    webview::PageLoadEvent,
    AppHandle, Emitter, Manager, State, Url, WebviewUrl, WebviewWindowBuilder, WindowEvent,
};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};

pub struct AppState {
    yt: Arc<yt::Yt>,
    ctl: Arc<Controller>,
    dl: Arc<downloads::Downloads>,
    settings: Mutex<Settings>,
    lyrics: Mutex<HashMap<String, lyrics::Lyrics>>,
    data_dir: PathBuf,
}

// ---- settings / global hotkeys -------------------------------------------------

/// Ctrl+Alt+Space, Ctrl+Alt+Right, Ctrl+Alt+Left: toggle, next, prev.
fn hotkeys() -> [Shortcut; 3] {
    let m = Some(Modifiers::CONTROL | Modifiers::ALT);
    [Shortcut::new(m, Code::Space), Shortcut::new(m, Code::ArrowRight), Shortcut::new(m, Code::ArrowLeft)]
}

fn load_settings(dir: &PathBuf) -> Settings {
    std::fs::read_to_string(dir.join("settings.json")).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

fn apply_hotkeys(app: &AppHandle, on: bool) {
    let gs = app.global_shortcut();
    for sc in hotkeys() {
        if on != gs.is_registered(sc) {
            let _ = if on { gs.register(sc) } else { gs.unregister(sc) };
        }
    }
}

fn apply_autostart(app: &AppHandle, on: bool) -> R<()> {
    let auto = app.autolaunch();
    if auto.is_enabled().map_err(e)? != on {
        if on { auto.enable() } else { auto.disable() }.map_err(e)?;
    }
    Ok(())
}

type R<T> = Result<T, String>;
fn e<E: std::fmt::Display>(x: E) -> String {
    x.to_string()
}

/// Upscale a googleusercontent thumbnail URL.
pub fn big_thumb(url: &str) -> String {
    if let Some(i) = url.rfind("=w") {
        if url.contains("googleusercontent.com") {
            return format!("{}=w544-h544-l90-rj", &url[..i]);
        }
    }
    url.to_string()
}

// ---- auth -----------------------------------------------------------------

/// Saved sessions in the data dir: YouTube Music's and Spotify's cookies.
const YT_AUTH: &str = "auth.json";
pub const SPOTIFY_AUTH: &str = "spotify.json";

fn save_cookie(dir: &Path, file: &str, cookie: Option<&str>) {
    let p = dir.join(file);
    match cookie {
        Some(c) => {
            let _ = std::fs::write(p, serde_json::json!({ "cookie": c }).to_string());
        }
        None => {
            let _ = std::fs::remove_file(p);
        }
    }
}

pub fn load_cookie(dir: &Path, file: &str) -> Option<String> {
    let s = std::fs::read_to_string(dir.join(file)).ok()?;
    let v: serde_json::Value = serde_json::from_str(&s).ok()?;
    v.get("cookie")?.as_str().map(str::to_string)
}

/// Opens a sign-in window at `url`. Each time a page on `host` finishes loading, its cookies go to
/// `done`, which returns true once they hold a session; the window then closes.
fn sign_in(app: &AppHandle, label: &str, url: &str, host: &'static str, done: impl Fn(&AppHandle, String) -> bool + Send + Sync + 'static) -> R<()> {
    if let Some(w) = app.get_webview_window(label) {
        let _ = w.set_focus();
        return Ok(());
    }
    let handle = app.clone();
    let done = Arc::new(done);
    let builder = WebviewWindowBuilder::new(app, label, WebviewUrl::External(Url::parse(url).map_err(e)?))
        .title("Sign in")
        .inner_size(480.0, 700.0)
        .center();
    #[cfg(windows)]
    let builder = match app.config().app.windows.first().and_then(|w| w.additional_browser_args.clone()) {
        Some(args) => builder.additional_browser_args(&args),
        None => builder,
    };
    // WKWebView's default UA has no Safari token, so music.youtube.com answers "Your browser is deprecated".
    #[cfg(target_os = "macos")]
    let builder = builder.user_agent("Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/27.3 Safari/605.1.15");
    builder
        .on_page_load(move |win, payload| {
            if payload.event() != PageLoadEvent::Finished || payload.url().host_str() != Some(host) {
                return;
            }
            let (app, done) = (handle.clone(), done.clone());
            // Reading cookies from a page-load handler deadlocks on WebView2; hop threads.
            std::thread::spawn(move || {
                let Ok(cookies) = win.cookies() else { return };
                if done(&app, cookie_header(&cookies, host)) {
                    let _ = win.close();
                }
            });
        })
        .build()
        .map_err(e)?;
    Ok(())
}

#[tauri::command]
async fn login(app: AppHandle) -> R<()> {
    let url = "https://accounts.google.com/ServiceLogin?service=youtube&continue=https%3A%2F%2Fmusic.youtube.com%2F";
    sign_in(&app, "login", url, "music.youtube.com", |app, header| {
        let st = app.state::<AppState>();
        let ok = st.yt.set_cookie(Some(header.clone()));
        if ok {
            save_cookie(&st.data_dir, YT_AUTH, Some(&header));
            let _ = app.emit("auth", true);
        }
        ok
    })
}

/// Spotify sign-in for importing playlists; the user signs in themselves, we keep the cookies (sp_dc).
#[tauri::command]
async fn spotify_login(app: AppHandle) -> R<()> {
    let url = "https://accounts.spotify.com/login?continue=https%3A%2F%2Fopen.spotify.com%2F";
    sign_in(&app, "spotify-login", url, "open.spotify.com", |app, header| {
        let ok = header.split("; ").any(|c| c.starts_with("sp_dc="));
        if ok {
            save_cookie(&app.state::<AppState>().data_dir, SPOTIFY_AUTH, Some(&header));
            let _ = app.emit("spotify-auth", true);
        }
        ok
    })
}

/// `Cookie` header for `host`: a `.youtube.com` cookie counts for music.youtube.com.
/// Not `cookies_for_url`: on macOS wry keeps exact-domain matches only, which drops SAPISID.
fn cookie_header(cookies: &[tauri::webview::Cookie], host: &str) -> String {
    cookies
        .iter()
        .filter(|c| c.domain().map(|d| d.trim_start_matches('.')).is_some_and(|d| host == d || host.ends_with(&format!(".{d}"))))
        .map(|c| format!("{}={}", c.name(), c.value()))
        .collect::<Vec<_>>()
        .join("; ")
}

#[tauri::command]
fn set_cookie(app: AppHandle, st: State<AppState>, cookie: String) -> bool {
    let ok = st.yt.set_cookie(Some(cookie.trim().to_string()));
    if ok {
        save_cookie(&st.data_dir, YT_AUTH, Some(cookie.trim()));
        let _ = app.emit("auth", true);
    }
    ok
}

#[tauri::command]
fn logout(app: AppHandle, st: State<AppState>) {
    st.yt.set_cookie(None);
    save_cookie(&st.data_dir, YT_AUTH, None);
    // Clear the webview's Google session too, so the next login is a fresh one.
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.clear_all_browsing_data();
    }
    let _ = app.emit("auth", false);
}

#[tauri::command]
async fn account(st: State<'_, AppState>) -> R<Option<Account>> {
    st.yt.account().await.map_err(e)
}

// ---- catalog ----------------------------------------------------------------

#[tauri::command]
async fn home(st: State<'_, AppState>, params: Option<String>) -> R<Page> {
    st.yt.browse_with("FEmusic_home", params.as_deref()).await.map_err(e)
}

/// Radio picks seeded by a song (Quick picks refresh fills its gaps from these).
#[tauri::command]
async fn radio(st: State<'_, AppState>, id: String) -> R<Vec<Item>> {
    st.yt.radio(&id).await.map_err(e)
}

#[tauri::command]
async fn discover(st: State<'_, AppState>) -> R<Page> {
    catalog::discover(&st.yt).await.map_err(e)
}

#[tauri::command]
async fn my_playlists(st: State<'_, AppState>) -> R<Vec<Item>> {
    catalog::my_playlists(&st.yt).await.map_err(e)
}

#[tauri::command]
async fn create_playlist(st: State<'_, AppState>, title: String, video_ids: Vec<String>) -> R<String> {
    let ids: Vec<String> = video_ids.into_iter().filter(|id| !spotify::is_spotify(id)).collect();
    catalog::create_playlist(&st.yt, &title, &ids).await.map_err(e)
}

/// `rating`: "LIKE", "DISLIKE" or "INDIFFERENT" (clear).
#[tauri::command]
async fn rate(st: State<'_, AppState>, id: String, rating: String) -> R<()> {
    if spotify::is_spotify(&id) {
        return Err("Spotify songs can't be rated on YouTube Music".into());
    }
    catalog::rate(&st.yt, &id, &rating).await.map_err(e)
}

#[tauri::command]
async fn rating(st: State<'_, AppState>, id: String) -> R<String> {
    if spotify::is_spotify(&id) {
        return Ok("INDIFFERENT".into());
    }
    catalog::rating(&st.yt, &id).await.map_err(e)
}

/// Drops the web view's in-memory cache: decoded art and images no longer on screen, which WebKit
/// otherwise keeps until memory runs short. Called when Now Playing closes. macOS only.
#[tauri::command]
fn trim_memory(win: tauri::WebviewWindow) {
    #[cfg(target_os = "macos")]
    let _ = win.with_webview(|w| unsafe {
        use objc2_foundation::{NSDate, NSSet};
        use objc2_web_kit::{WKWebView, WKWebsiteDataTypeMemoryCache};
        let view = &*(w.inner() as *const WKWebView);
        let types = NSSet::from_slice(&[WKWebsiteDataTypeMemoryCache]);
        view.configuration().websiteDataStore().removeDataOfTypes_modifiedSince_completionHandler(&types, &NSDate::distantPast(), &block2::RcBlock::new(|| {}));
    });
    #[cfg(not(target_os = "macos"))]
    let _ = win;
}

#[tauri::command]
async fn rename_playlist(st: State<'_, AppState>, playlist_id: String, name: String) -> R<()> {
    catalog::rename_playlist(&st.yt, &playlist_id, &name).await.map_err(e)
}

#[tauri::command]
async fn delete_playlist(st: State<'_, AppState>, playlist_id: String) -> R<()> {
    catalog::delete_playlist(&st.yt, &playlist_id).await.map_err(e)
}

#[tauri::command]
async fn remove_from_playlist(st: State<'_, AppState>, entry: String, video_id: String) -> R<()> {
    catalog::remove_from_playlist(&st.yt, &entry, &video_id).await.map_err(e)
}

#[tauri::command]
async fn add_to_playlist(st: State<'_, AppState>, playlist_id: String, video_ids: Vec<String>) -> R<()> {
    let ids: Vec<String> = video_ids.into_iter().filter(|id| !spotify::is_spotify(id)).collect();
    catalog::add_to_playlist(&st.yt, &playlist_id, &ids).await.map_err(e)
}

// ---- streaming / downloads / settings (owned by the playback engine) --------

/// Resolve the stream for `id` ahead of time (hover / queued next).
#[tauri::command]
fn prewarm(st: State<AppState>, id: String) {
    st.ctl.prewarm(id)
}

/// Extend the up-next queue (radio continuation) when the user scrolls down.
#[tauri::command]
fn queue_more(st: State<AppState>) {
    st.ctl.queue_more()
}

/// Save these songs for offline. Progress arrives as "download" events (DownloadEvt).
#[tauri::command]
fn download(st: State<AppState>, items: Vec<Item>) {
    // Songs that play in the Spotify app can't be downloaded.
    st.dl.start(items.into_iter().filter(|i| !spotify::is_spotify(&i.id)).collect())
}

#[tauri::command]
fn downloads(st: State<AppState>) -> Vec<Item> {
    st.dl.list()
}

#[tauri::command]
fn remove_download(st: State<AppState>, id: String) -> R<()> {
    st.dl.remove(&id).map_err(e)
}

#[tauri::command]
fn downloads_size(st: State<AppState>) -> u64 {
    st.dl.size()
}

#[tauri::command]
fn remove_all_downloads(st: State<AppState>) -> R<()> {
    st.dl.remove_all().map_err(e)
}

#[tauri::command]
fn clear_cache(st: State<AppState>) {
    st.lyrics.lock().clear();
}

#[tauri::command]
fn get_settings(st: State<AppState>) -> Settings {
    st.settings.lock().clone()
}

#[tauri::command]
fn set_settings(app: AppHandle, st: State<AppState>, s: Settings) -> R<()> {
    apply_autostart(&app, s.launch_at_startup)?;
    std::fs::write(st.data_dir.join("settings.json"), serde_json::to_string(&s).map_err(e)?).map_err(e)?;
    apply_hotkeys(&app, s.global_hotkeys);
    st.ctl.apply_settings(&s);
    *st.settings.lock() = s;
    Ok(())
}

#[tauri::command]
async fn search(st: State<'_, AppState>, q: String) -> R<Page> {
    st.yt.search(&q).await.map_err(e)
}

#[tauri::command]
async fn browse(st: State<'_, AppState>, id: String) -> R<Page> {
    if spotify::is_spotify(&id) {
        return spotify::browse(&st.data_dir, &id).await.map_err(e);
    }
    st.yt.browse(&id).await.map_err(e)
}

#[tauri::command]
async fn more(st: State<'_, AppState>, token: String) -> R<Page> {
    st.yt.more(&token).await.map_err(e)
}

#[tauri::command]
async fn get_lyrics(st: State<'_, AppState>, item: Item) -> R<lyrics::Lyrics> {
    Ok(lyrics_for(&st, &item).await)
}

/// Cached per song; shared by the lyrics view and the /now endpoint.
async fn lyrics_for(st: &AppState, item: &Item) -> lyrics::Lyrics {
    if let Some(l) = st.lyrics.lock().get(&item.id).cloned() {
        return l;
    }
    let dur = match item.duration {
        Some(d) if d > 0 => d as f64,
        _ => st.ctl.duration_of(&item.id).await,
    };
    let l = lyrics::fetch(&st.yt, item, dur).await;
    st.lyrics.lock().insert(item.id.clone(), l.clone());
    l
}

/// Installed font families, for the lyrics overlay's font picker (macOS and Windows; none elsewhere).
#[tauri::command]
async fn lyric_fonts(app: AppHandle) -> Vec<String> {
    #[cfg(target_os = "macos")]
    {
        let (tx, rx) = tokio::sync::oneshot::channel();
        let _ = app.run_on_main_thread(move || {
            if let Some(mtm) = objc2::MainThreadMarker::new() {
                let _ = tx.send(overlay::families(mtm));
            }
        });
        rx.await.unwrap_or_default()
    }
    #[cfg(windows)]
    {
        let _ = app;
        overlay::families()
    }
    #[cfg(not(any(target_os = "macos", windows)))]
    {
        let _ = app;
        Vec::new()
    }
}

/// While a song plays, draws its current lyric line over every app, lit word by word (macOS and Windows). Checks
/// 20 times a second while playing and redraws only when the line, a word or a setting changes.
#[cfg(any(target_os = "macos", windows))]
fn spawn_lyrics_overlay(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        // Lyrics lead the audio slightly, as in the lyrics view: it feels more in time to the eye.
        const LEAD: f64 = 0.2;
        const CORNERS: [&str; 4] = ["top-left", "top-right", "bottom-right", "bottom-left"];
        let (mut shown, mut song, mut lines) = (None::<overlay::Look>, String::new(), Vec::new());
        let mut vibe = None::<vibe::Vibe>;
        let (mut line_start, mut corner, mut tick) = (f64::NAN, 0, 1000);
        // Random spot per line: a corner, where in its zone, and a tilt.
        let (mut seed, mut jitter, mut tilt) = (chrono::Utc::now().timestamp_nanos_opt().unwrap_or(1) as u64 | 1, (0.0, 0.0), 0.0);
        let mut rand = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed >> 11) as f64 / (1u64 << 53) as f64
        };
        loop {
            tokio::time::sleep(std::time::Duration::from_millis(tick)).await;
            let st = app.state::<AppState>();
            let s = st.settings.lock().clone();
            let mut want = None;
            let now = st.ctl.now().filter(|_| s.lyrics_overlay);
            // 20 times a second while it can show something, once a second otherwise.
            tick = if now.as_ref().is_some_and(|n| n.3) { 50 } else { 1000 };
            if let Some((item, pos, _, playing, at)) = now {
                if item.id != song {
                    if shown.take().is_some() {
                        let _ = app.run_on_main_thread(|| overlay::show(None));
                    }
                    song = item.id.clone();
                    lines = lyrics_for(&st, &item).await.synced.unwrap_or_default();
                    vibe = None;
                }
                if s.lyrics_match_song && vibe.is_none() && !lines.is_empty() {
                    vibe = Some(vibe_of(&st, &item).await);
                }
                let v = vibe.clone().filter(|_| s.lyrics_match_song).unwrap_or_default();
                let p = pos + LEAD + if playing { (chrono::Utc::now().timestamp_millis() - at) as f64 / 1000.0 } else { 0.0 };
                if let Some((text, t, next)) = lyrics::line_at(&lines, p).filter(|_| playing) {
                    if t != line_start {
                        line_start = t;
                        // A different corner from the last line's.
                        corner = (corner + 1 + (rand() * 3.0) as usize) % 4;
                        jitter = (rand(), rand());
                        tilt = (2.0 + rand() * 3.0) * if rand() < 0.5 { -1.0 } else { 1.0 };
                    }
                    // Words light up over most of the line's time, at most 6 s: a long gap after it is instrumental.
                    let span = ((next - t) * 0.8).min(6.0);
                    // Each word fades up over 0.3 s from when it's sung, in tenths so it redraws a few times.
                    let light = lyrics::words(text)
                        .into_iter()
                        .map(|(a, b, share)| (a, b, (((p - t - share * span) / 0.3).clamp(0.0, 1.0) * 10.0).round() / 10.0))
                        .filter(|w| w.2 > 0.0)
                        .collect();
                    want = Some(overlay::Look {
                        text: text.to_string(),
                        light,
                        font: v.font.unwrap_or(s.lyrics_font),
                        size: s.lyrics_size,
                        color: v.color.unwrap_or(s.lyrics_color),
                        style: v.style.unwrap_or(s.lyrics_style),
                        effect: v.effect.unwrap_or(s.lyrics_effect),
                        jitter: if s.lyrics_position == "random" { jitter } else { (0.0, 0.0) },
                        tilt: if s.lyrics_position == "random" { tilt } else { 0.0 },
                        place: if s.lyrics_position == "random" { CORNERS[corner].into() } else { s.lyrics_position },
                    });
                }
            }
            if want != shown {
                let w = want.clone();
                let _ = app.run_on_main_thread(move || overlay::show(w.as_ref()));
                shown = want;
            }
        }
    });
}

async fn art_colors(st: &AppState, url: String) -> R<Vec<[u8; 3]>> {
    let small = url.rfind("=w").filter(|_| url.contains("googleusercontent")).map(|i| format!("{}=w120-h120-l90-rj", &url[..i])).unwrap_or(url);
    palette::extract(st.yt.http(), &small).await.map_err(e)
}

#[tauri::command]
async fn get_palette(st: State<'_, AppState>, url: String) -> R<Vec<[u8; 3]>> {
    art_colors(&st, url).await
}

fn installed_fonts() -> &'static [String] {
    static FONTS: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    FONTS.get_or_init(|| {
        #[cfg(windows)]
        return overlay::families();
        #[cfg(not(windows))]
        Vec::new()
    })
}

async fn vibe_of(st: &AppState, item: &Item) -> vibe::Vibe {
    let lines = lyrics_for(st, item).await.synced.unwrap_or_default();
    let art = match item.thumb.clone() {
        Some(url) => art_colors(st, url).await.unwrap_or_default(),
        None => Vec::new(),
    };
    vibe::read(&item.title, &lines, &art, installed_fonts())
}

#[tauri::command]
async fn song_vibe(st: State<'_, AppState>) -> R<Option<vibe::Vibe>> {
    match st.ctl.now() {
        Some((item, ..)) => Ok(Some(vibe_of(&st, &item).await)),
        None => Ok(None),
    }
}

// ---- player -------------------------------------------------------------------

#[tauri::command]
fn player_state(st: State<AppState>) -> controller::Snapshot {
    st.ctl.state()
}
#[tauri::command]
fn play(st: State<AppState>, items: Vec<Item>, index: usize, radio: bool) {
    st.ctl.play_items(items, index, radio)
}
#[tauri::command]
async fn play_playlist(st: State<'_, AppState>, id: String, shuffle: bool) -> R<()> {
    st.ctl.play_playlist(id, shuffle).await.map_err(e)
}
#[tauri::command]
fn toggle(st: State<AppState>) {
    st.ctl.toggle()
}
#[tauri::command]
fn next(st: State<AppState>) {
    st.ctl.next()
}
#[tauri::command]
fn prev(st: State<AppState>) {
    st.ctl.prev()
}
#[tauri::command]
fn seek(st: State<AppState>, s: f64) {
    st.ctl.seek(s)
}
#[tauri::command]
fn volume(st: State<AppState>, v: f32) {
    st.ctl.set_volume(v)
}
#[tauri::command]
fn jump(st: State<AppState>, i: usize) {
    st.ctl.jump(i)
}
#[tauri::command]
fn remove(st: State<AppState>, i: usize) {
    st.ctl.remove(i)
}
#[tauri::command]
fn move_item(st: State<AppState>, from: usize, to: usize) {
    st.ctl.move_item(from, to)
}
#[tauri::command]
fn enqueue(st: State<AppState>, items: Vec<Item>, next: bool) {
    st.ctl.enqueue(items, next)
}
#[tauri::command]
fn set_repeat(st: State<AppState>, r: Repeat) {
    st.ctl.set_repeat(r)
}
#[tauri::command]
fn shuffle(st: State<AppState>) {
    st.ctl.toggle_shuffle()
}

fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // Use the Start-menu shortcut's AppUserModelID, so Windows (media flyout, tray, other
    // taskbars) can relaunch Music via shell:AppsFolder instead of a generated placeholder id.
    #[cfg(windows)]
    {
        #[link(name = "shell32")]
        unsafe extern "system" {
            fn SetCurrentProcessExplicitAppUserModelID(id: *const u16) -> i32;
        }
        let id: Vec<u16> = "app.music.desktop\0".encode_utf16().collect();
        unsafe { SetCurrentProcessExplicitAppUserModelID(id.as_ptr()) };
    }
    tauri::Builder::default()
        // Must be first: a second launch (Start menu, dockbar, autostart) focuses this
        // instance instead of starting another player.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| show_main(app)))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_autostart::init(MacosLauncher::LaunchAgent, Some(vec!["--minimized"])))
        .plugin(
            // Registered at runtime from settings (off by default), see apply_hotkeys.
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(move |app, sc, ev| {
                    if ev.state() != ShortcutState::Pressed {
                        return;
                    }
                    let [toggle_sc, next_sc, prev_sc] = hotkeys();
                    let Some(st) = app.try_state::<AppState>() else { return };
                    let ctl = st.ctl.clone();
                    if sc == &toggle_sc {
                        ctl.toggle()
                    } else if sc == &next_sc {
                        ctl.next()
                    } else if sc == &prev_sc {
                        ctl.prev()
                    }
                })
                .build(),
        )
        .setup(|app| {
            let handle = app.handle().clone();
            let data_dir = app.path().app_local_data_dir()?;
            std::fs::create_dir_all(&data_dir)?;
            let bin_dir = std::env::current_exe()?.parent().unwrap().to_path_buf();

            let yt = Arc::new(yt::Yt::new());
            yt.set_cookie(load_cookie(&data_dir, YT_AUTH));
            let resolver = Arc::new(resolver::Resolver::new(yt.clone(), bin_dir, data_dir.clone()));
            {
                let r = resolver.clone();
                tauri::async_runtime::spawn(async move { r.maintain().await });
            }
            let dl = downloads::Downloads::new(handle.clone(), resolver.clone(), &data_dir);
            let ctl = Controller::new(handle.clone(), yt.clone(), resolver, dl.clone());
            let settings = load_settings(&data_dir);
            apply_hotkeys(&handle, settings.global_hotkeys);
            apply_autostart(&handle, settings.launch_at_startup)?;
            ctl.apply_settings(&settings);
            let minimized = settings.start_minimized || std::env::args().any(|a| a == "--minimized");

            // OS media controls (media keys, flyout).
            if let Some(win) = app.get_webview_window("main") {
                // Set the icon explicitly: without WM_SETICON the taskbar shows Windows' cached exe icon.
                if let Some(icon) = app.default_window_icon() {
                    let _ = win.set_icon(icon.clone());
                }
                // Windows ties SMTC to the window handle; macOS (MPRemoteCommandCenter) needs none.
                #[cfg(windows)]
                let hwnd = win.hwnd().ok().map(|h| h.0 as usize);
                #[cfg(not(windows))]
                let hwnd = None;
                let c = ctl.clone();
                if let Some(tx) = media::spawn(hwnd, move |a| match a {
                    media::Action::Play => c.set_playing(true),
                    media::Action::Pause => c.set_playing(false),
                    media::Action::Toggle => c.toggle(),
                    media::Action::Next => c.next(),
                    media::Action::Prev => c.prev(),
                    media::Action::Seek(s) => c.seek(s),
                }) {
                    let _ = ctl.media.set(tx);
                }
            }

            // Tray
            let toggle_i = MenuItem::with_id(app, "toggle", "Play / Pause", true, None::<&str>)?;
            let next_i = MenuItem::with_id(app, "next", "Next", true, None::<&str>)?;
            let prev_i = MenuItem::with_id(app, "prev", "Previous", true, None::<&str>)?;
            let show_i = MenuItem::with_id(app, "show", "Show Music", true, None::<&str>)?;
            let quit_i = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
            let sep = PredefinedMenuItem::separator(app)?;
            let menu = Menu::with_items(app, &[&toggle_i, &next_i, &prev_i, &sep, &show_i, &quit_i])?;
            TrayIconBuilder::with_id("tray")
                .icon(app.default_window_icon().unwrap().clone())
                .tooltip("Music")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, ev| {
                    let ctl = app.state::<AppState>().ctl.clone();
                    match ev.id.as_ref() {
                        "toggle" => ctl.toggle(),
                        "next" => ctl.next(),
                        "prev" => ctl.prev(),
                        "show" => show_main(app),
                        "quit" => app.exit(0),
                        _ => {}
                    }
                })
                .on_tray_icon_event(|tray, ev| {
                    if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = ev {
                        show_main(tray.app_handle());
                    }
                })
                .build(app)?;

            app.manage(AppState { yt, ctl, dl, settings: Mutex::new(settings), lyrics: Mutex::new(HashMap::new()), data_dir });
            now::spawn(handle.clone());
            #[cfg(any(target_os = "macos", windows))]
            spawn_lyrics_overlay(handle.clone());
            if !minimized {
                show_main(&handle);
            }
            Ok(())
        })
        .on_window_event(|win, ev| {
            if let WindowEvent::CloseRequested { api, .. } = ev {
                if win.label() == "main" {
                    api.prevent_close();
                    let app = win.app_handle();
                    let close_to_tray = app.state::<AppState>().settings.lock().close_to_tray;
                    if close_to_tray {
                        let _ = win.hide();
                    } else {
                        app.exit(0);
                    }
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            login, spotify_login, set_cookie, logout, account, home, search, browse, more, get_lyrics, lyric_fonts, song_vibe, get_palette, player_state, play,
            play_playlist, toggle, next, prev, seek, volume, jump, remove, move_item, enqueue, set_repeat, shuffle,
            discover, radio, my_playlists, create_playlist, add_to_playlist, rate, rating, remove_from_playlist,
            rename_playlist, delete_playlist, trim_memory,
            prewarm, queue_more, download, downloads, remove_download, downloads_size, remove_all_downloads,
            clear_cache, get_settings, set_settings
        ])
        .build(tauri::generate_context!())
        .expect("error while running tauri application")
        .run(|app, ev| {
            if let tauri::RunEvent::Exit = ev {
                let ours = app.try_state::<AppState>().is_some_and(|st| st.ctl.release_spotify());
                tauri::async_runtime::block_on(spotify::release_now(ours));
            }
            // Dock icon click after close-to-tray hid the window.
            #[cfg(target_os = "macos")]
            if let tauri::RunEvent::Reopen { .. } = ev {
                show_main(app);
            }
        });
}

#[test]
fn cookie_header_matches_parent_domains() {
    use tauri::webview::Cookie;
    let c = |n: &'static str, d: &'static str| Cookie::build((n, "v")).domain(d).build();
    let all = [c("SAPISID", ".youtube.com"), c("PREF", "music.youtube.com"), c("SID", ".google.com"), c("X", "notyoutube.com")];
    assert_eq!(cookie_header(&all, "music.youtube.com"), "SAPISID=v; PREF=v");
}

#[cfg(test)]
mod live {
    use super::*;
    use rodio::Source;
    use std::time::{Duration, Instant};

    /// Open + decode the first samples, as the controller does. Returns (open ms, first audio ms).
    async fn first_audio(r: &Arc<resolver::Resolver>, pre: Option<Arc<stream::Stream>>, id: &str) -> (Arc<stream::Stream>, stream::StreamSource, u128, u128) {
        let t = Instant::now();
        let s = match pre {
            Some(s) => s,
            None => stream::Stream::open(r.clone(), id.to_string(), true).await.unwrap(),
        };
        s.activate();
        let open = t.elapsed().as_millis();
        let s2 = s.clone();
        let mut src = tokio::task::spawn_blocking(move || stream::StreamSource::new(s2)).await.unwrap().unwrap();
        assert!(src.next().is_some());
        (s, src, open, t.elapsed().as_millis())
    }

    /// Clock check: decoded audio length vs. the real track length, as the player counts it.
    #[tokio::test(flavor = "multi_thread")]
    #[ignore]
    async fn decoded_length() {
        let y = Arc::new(yt::Yt::new());
        let bin = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/debug");
        let r = Arc::new(resolver::Resolver::new(y.clone(), bin, std::env::temp_dir().join("music-e2e")));
        for id in ["krYY1inL06M", "5NV6Rdv1a3I"] {
            let s = stream::Stream::open(r.clone(), id.to_string(), true).await.unwrap();
            s.activate();
            let s2 = s.clone();
            let (n, rate, ch, pos, total) = tokio::task::spawn_blocking(move || {
                let src = stream::StreamSource::new(s2).unwrap();
                let (rate, ch, total) = (src.sample_rate(), src.channels(), src.total_duration());
                let mut tp = src.track_position();
                let mut n = 0u64;
                while tp.next().is_some() {
                    n += 1;
                }
                (n, rate, ch, tp.get_pos(), total)
            })
            .await
            .unwrap();
            let secs = n as f64 / (rate.get() as f64 * ch.get() as f64);
            eprintln!("{id}: {rate}Hz x{ch}  decoded {secs:.2}s  track_position {:.2}s  reported total {:?}", pos.as_secs_f64(), total);
            s.cancel();
        }
    }

    #[tokio::test(flavor = "multi_thread")]
    #[ignore]
    async fn streaming() {
        let y = Arc::new(yt::Yt::new());
        let s = y.search("get lucky daft punk").await.unwrap();
        let song = s.shelves.iter().flat_map(|s| &s.items).find(|i| i.kind == Kind::Song).unwrap().clone();
        let radio = y.radio(&song.id).await.unwrap();
        let next = radio.iter().find(|i| i.id != song.id).unwrap().clone();
        eprintln!("song: {} {} | next: {} {}", song.title, song.id, next.title, next.id);

        let bin = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/debug");
        let tmp = std::env::temp_dir().join("music-e2e"); // yt-dlp self-update copy only, no audio
        let r = Arc::new(resolver::Resolver::new(y.clone(), bin, tmp));

        // Cold click: nothing resolved yet (open = InnerTube ANDROID_VR resolve).
        let (st, mut src, open, first) = first_audio(&r, None, &song.id).await;
        eprintln!("COLD     resolve {open}ms, first decoded samples {first}ms ({}Hz, {:?})", src.sample_rate(), src.total_duration());

        // Meanwhile the controller prewarms the next song (URLs + first chunk, inactive).
        let pre = stream::Stream::open(r.clone(), next.id.clone(), false).await.unwrap();

        // Full URL (yt-dlp) arrives in the background; then seek past the 1 MiB head.
        let t = Instant::now();
        r.full(&song.id).await.unwrap();
        eprintln!("resolve full (yt-dlp -g, in background): {}ms after first audio", t.elapsed().as_millis());
        let t = Instant::now();
        let mut src = tokio::task::spawn_blocking(move || {
            src.try_seek(Duration::from_secs(150)).unwrap();
            assert!(src.next().is_some());
            src
        })
        .await
        .unwrap();
        eprintln!("seek to 150s (past the head): {}ms", t.elapsed().as_millis());
        // Decode to the end: the whole file must come through.
        let t = Instant::now();
        let (n, mut src) = tokio::task::spawn_blocking(move || (src.by_ref().count(), src)).await.unwrap();
        eprintln!("decoded the rest: {n} samples in {}ms, stream error: {:?}", t.elapsed().as_millis(), st.error());
        assert!(st.error().is_none());
        // Common case: seeking within an already-buffered song (rebuilds the decoder from memory).
        let t = Instant::now();
        src.try_seek(Duration::from_secs(30)).unwrap();
        assert!(src.next().is_some());
        eprintln!("seek back to 30s (buffered): {}ms", t.elapsed().as_millis());
        st.cancel();

        tokio::time::sleep(Duration::from_millis(1500)).await;
        let (st2, _src2, open, first) = first_audio(&r, Some(pre), &next.id).await;
        eprintln!("PREWARMED resolve {open}ms, first decoded samples {first}ms");
        st2.cancel();

        // Hover prewarm (URL only), then click.
        let third = radio.iter().rev().find(|i| i.id != song.id && i.id != next.id).unwrap();
        let _ = r.head(&third.id).await;
        let (st3, _src3, open, first) = first_audio(&r, None, &third.id).await;
        eprintln!("HOVERED  resolve {open}ms, first decoded samples {first}ms");
        st3.cancel();
    }
}
