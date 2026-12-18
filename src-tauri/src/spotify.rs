//! Spotify import. The `spotify` sidecar (src-tauri/spotify.py, SpotAPI) reads playlists as one-shot
//! JSON; each song is matched on YouTube Music and played by the normal player. Songs YouTube Music
//! doesn't have keep their `spotify:track:` id and play in the Spotify app (macOS, via AppleScript):
//! SpotAPI can't stream audio itself. Browse ids: `spotify:library`, `spotify:liked`, a playlist URI or URL.

use crate::{models::*, resolver, yt::Yt};
use anyhow::{anyhow, bail, Result};
use serde::{de::DeserializeOwned, Deserialize};
use std::{
    collections::HashMap,
    path::Path,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc,
    },
    time::Duration,
};

#[derive(Deserialize, Clone, Default)]
struct Song {
    #[serde(default)]
    uri: String,
    title: String,
    artists: Vec<String>,
    ms: u64,
    #[serde(default)]
    thumb: Option<String>,
}

#[derive(Deserialize)]
struct List {
    name: String,
    thumb: Option<String>,
    songs: Vec<Song>,
}

#[derive(Deserialize)]
struct Saved {
    uri: String,
    name: String,
    #[serde(default)]
    thumb: Option<String>,
}

/// Spotify's own Liked Songs artwork.
const LIKED_ART: &str = "https://misc.scdn.co/liked-songs/liked-songs-300.png";

/// Spotify song -> its YouTube Music match (None: searched, not there), kept so re-imports skip the search.
/// Versioned: a change to matching gets a new file, so misses the old rules cached are searched again.
const MATCHES: &str = "spotify_matches_v3.json";
const OLD_MATCHES: [&str; 2] = ["spotify_matches.json", "spotify_matches_v2.json"];

/// Not a YouTube id: YouTube-only paths (streaming, downloads, radio, playlists) skip these.
pub fn is_spotify(id: &str) -> bool {
    id.starts_with("spotify:") || id.contains("open.spotify.com/")
}

pub async fn browse(dir: &Path, id: &str) -> Result<Page> {
    // Signed out on purpose: one search per song would otherwise fill the user's YouTube search history.
    let yt = &Arc::new(Yt::new());
    match id {
        "spotify:library" => library(dir).await,
        "spotify:liked" => {
            let list: List = sidecar(dir, &["liked"]).await?;
            import(yt, dir, List { thumb: Some(LIKED_ART.into()), ..list }).await
        }
        _ => import(yt, dir, sidecar(dir, &["tracks", id]).await?).await,
    }
}

async fn sidecar<T: DeserializeOwned>(dir: &Path, args: &[&str]) -> Result<T> {
    let bin = std::env::current_exe()?.with_file_name(format!("spotify{}", std::env::consts::EXE_SUFFIX));
    if !bin.exists() {
        bail!("Spotify import isn't included in this build");
    }
    let mut c = resolver::cmd(&bin);
    c.args(args);
    if let Some(cookie) = crate::load_cookie(dir, crate::SPOTIFY_AUTH) {
        c.env("SPOTIFY_COOKIE", cookie); // env, not argv: other processes can read argv
    }
    let out = tokio::time::timeout(Duration::from_secs(300), c.output()).await.map_err(|_| anyhow!("Spotify took too long"))??;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        bail!("{}", err.lines().last().unwrap_or("Spotify import failed"));
    }
    Ok(serde_json::from_slice(&out.stdout)?)
}

async fn library(dir: &Path) -> Result<Page> {
    let saved: Vec<Saved> = sidecar(dir, &["playlists"]).await?;
    let card = |id: String, title: String, thumb: Option<String>| Item { kind: Kind::Playlist, id, title, subtitle: "Spotify".into(), thumb, ..Default::default() };
    let items = std::iter::once(card("spotify:liked".into(), "Liked Songs".into(), Some(LIKED_ART.into())))
        .chain(saved.into_iter().map(|p| card(p.uri, p.name, p.thumb)))
        .collect();
    Ok(Page { shelves: vec![Shelf { layout: "grid".into(), items, ..Default::default() }], ..Default::default() })
}

fn key(s: &Song) -> String {
    format!("{} - {}", s.artists.join(", "), s.title).to_lowercase()
}

/// Lowercased, with typographic apostrophes made plain: YouTube writes "You’re", Spotify "You're".
fn fold(t: &str) -> String {
    t.to_lowercase().replace(['’', '‘'], "'")
}

/// A title without its "(feat. …)", "[From …]" or " - Remastered" tail, lowercased.
fn base_title(t: &str) -> String {
    let t = fold(t);
    let cut = t.find(['(', '[']).into_iter().chain(t.find(" - ")).min().unwrap_or(t.len());
    let base = t[..cut].trim();
    if base.is_empty() { t.trim().to_string() } else { base.to_string() }
}

/// Which " - " part of a YouTube title is `want` (a Spotify base title): 0 for the title itself, 1+ for
/// another part, as in YouTube's "きゅうくらりん - Kyu-kurarin". None if no part is.
fn title_part(title: &str, want: &str) -> Option<usize> {
    let t = fold(title);
    let cut = t.find(['(', '[']).unwrap_or(t.len());
    let head = if t[..cut].trim().is_empty() { &t[..] } else { &t[..cut] };
    head.split(" - ").map(str::trim).position(|p| p == want)
}

/// Version words both titles must agree on, so a remix, live take or slowed edit isn't swapped for another.
const VERSIONS: [&str; 9] = ["remix", "live", "slowed", "sped", "nightcore", "acoustic", "instrumental", "karaoke", "cover"];

fn same_version(a: &str, b: &str) -> bool {
    let words = |t: &str| fold(t).split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_string).collect::<Vec<_>>();
    let (wa, wb) = (words(a), words(b));
    let has = |ws: &[String], v: &str| ws.iter().any(|w| w == v);
    VERSIONS.iter().all(|v| has(&wa, v) == has(&wb, v)) && remixer(&fold(a)).is_none_or(|r| fold(b).contains(&r))
}

/// Who made a remix: "a new kind of love - enkei remix" -> "enkei".
fn remixer(t: &str) -> Option<String> {
    let i = t.find("remix")?;
    let start = t[..i].rfind(['-', '(', '[']).map_or(0, |j| j + 1);
    let r = t[start..i].trim();
    (!r.is_empty()).then(|| r.to_string())
}

/// Whether a title is written in Latin letters ("looping the rooms") rather than another script (ループザルーム).
fn latin(t: &str) -> bool {
    base_title(t).chars().any(|c| c.is_ascii_alphabetic())
}

/// The search result that is this song: a Song with the same title and version by one of its artists,
/// closest in length. Without an artist match (an artist written another way: 柊マグネタイト, Hiiragi
/// Magnetite) the song with the title and the closest length within 3 s counts, but only if no other
/// song is as close: one could be a cover. An unknown length isn't held against a candidate.
/// Last, a title only in another script (ループザルーム for "Looping the Rooms"): the top song counts if it's
/// by one of the artists, the same version and within 2 s.
fn best(page: &Page, s: &Song) -> Option<Item> {
    let title = base_title(&s.title);
    let want: Vec<String> = s.artists.iter().map(|a| a.to_lowercase()).filter(|a| !a.is_empty()).collect();
    let secs = (s.ms / 1000) as i64;
    // A guest credited only in the title counts too: "Chu♡Chu♡Chu (feat. TaSk)". Only the feat. part,
    // not "(Originally Performed By …)".
    let by_artist = |i: &Item| {
        let lower = i.title.to_lowercase();
        let feat = lower.split_once("feat.").or_else(|| lower.split_once("ft.")).map_or("", |(_, f)| f);
        let names = format!("{} {feat}", i.artists.iter().map(|a| a.name.to_lowercase()).collect::<Vec<_>>().join(", "));
        want.iter().any(|w| names.contains(w.as_str()))
    };
    let songs = || page.shelves.iter().flat_map(|sh| &sh.items).filter(|i| i.kind == Kind::Song && same_version(&s.title, &i.title));
    let cands = songs()
        .filter_map(|i| {
            let part = title_part(&i.title, &title)?;
            let near = i.duration.map(|d| (d as i64 - secs).abs() <= 3);
            Some((by_artist(i), near, part, i))
        })
        .collect::<Vec<_>>();
    if let Some(c) = cands.iter().filter(|c| c.0).min_by_key(|c| (c.1 == Some(false), c.2)) {
        return Some(c.3.clone());
    }
    let off = |i: &Item| i.duration.map_or(i64::MAX, |d| (d as i64 - secs).abs());
    if let Some(closest) = cands.iter().filter(|c| c.1 == Some(true)).map(|c| off(c.3)).min() {
        let mut tied = cands.iter().filter(|c| c.1 == Some(true) && off(c.3) == closest);
        let pick = tied.next()?;
        return tied.next().is_none().then(|| pick.3.clone());
    }
    let top = page.shelves.iter().flat_map(|sh| &sh.items).find(|i| i.kind == Kind::Song)?;
    (same_version(&s.title, &top.title) && latin(&top.title) != latin(&s.title) && by_artist(top) && off(top) <= 2).then(|| top.clone())
}

async fn import(yt: &Arc<Yt>, dir: &Path, list: List) -> Result<Page> {
    let path = dir.join(MATCHES);
    for old in OLD_MATCHES {
        let _ = std::fs::remove_file(dir.join(old));
    }
    let mut matches: HashMap<String, Option<Item>> = std::fs::read(&path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();

    // Search what isn't matched yet, a few at a time so YouTube Music doesn't throttle us.
    let sem = Arc::new(tokio::sync::Semaphore::new(6));
    let mut jobs = tokio::task::JoinSet::new();
    for s in &list.songs {
        let k = key(s);
        if matches.contains_key(&k) {
            continue;
        }
        let (yt, sem, q) = (yt.clone(), sem.clone(), format!("{} {}", s.title, s.artists.first().map_or("", String::as_str)));
        let s = s.clone();
        jobs.spawn(async move {
            let _p = sem.acquire().await;
            // A failed search isn't remembered as "not there": it's tried again next import.
            // Songs-only search: its rows carry lengths, so an artist spelled another way (柊マグネタイト,
            // Hiiragi Magnetite) still matches on the same title and length.
            yt.search_songs(&q).await.ok().map(|page| (k, best(&page, &s)))
        });
    }
    let searched = !jobs.is_empty();
    while let Some(r) = jobs.join_next().await {
        if let Ok(Some((k, m))) = r {
            matches.insert(k, m);
        }
    }
    if searched {
        let _ = std::fs::write(&path, serde_json::to_vec(&matches)?);
    }

    let found = list.songs.iter().filter(|s| matches.get(&key(s)).is_some_and(Option::is_some)).count();
    let items: Vec<Item> = list
        .songs
        .iter()
        .map(|s| match matches.get(&key(s)).cloned().flatten() {
            // A search's top-result card shows plays, not length: Spotify's length is the same song's.
            Some(mut it) => {
                it.duration.get_or_insert((s.ms / 1000) as u32);
                it
            }
            None => in_spotify(s),
        })
        .collect();
    let header = Header {
        title: list.name,
        subtitle: format!("Spotify · {found} of {} songs on YouTube Music, the rest play in the Spotify app", list.songs.len()),
        thumb: list.thumb,
        ..Default::default()
    };
    Ok(Page { header: Some(header), shelves: vec![Shelf { layout: "list".into(), items, ..Default::default() }], ..Default::default() })
}

/// A song YouTube Music lacks: it keeps its Spotify id and plays in the Spotify app.
fn in_spotify(s: &Song) -> Item {
    Item {
        kind: Kind::Song,
        id: s.uri.clone(),
        title: s.title.clone(),
        artists: s.artists.iter().map(|a| Link { name: a.clone(), id: None }).collect(),
        album: Some(Link { name: "Plays in Spotify".into(), id: None }),
        duration: Some((s.ms / 1000) as u32),
        thumb: s.thumb.clone(),
        ..Default::default()
    }
}

// ---- the Spotify app (macOS AppleScript) ----------------------------------------

async fn osa(script: &str) -> Result<String> {
    let out = tokio::process::Command::new("osascript").arg("-e").arg(script).kill_on_drop(true).output().await?;
    if !out.status.success() {
        bail!("{}", String::from_utf8_lossy(&out.stderr).trim());
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// Musically opened the Spotify app (so it closes it again), and a count bumped whenever Musically wants
/// the app (a song starts there, or one is up next), so a pending close knows to leave it open.
static LAUNCHED: AtomicBool = AtomicBool::new(false);
static PLAYS: AtomicU64 = AtomicU64::new(0);
/// Opening, starting a song and closing the app take turns, so a close can't land mid-open.
static APP: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
/// How long an app opened ahead for an up-next song stays open if that song never starts.
const IDLE: Duration = Duration::from_secs(60);

async fn running() -> bool {
    osa(r#"return application "Spotify" is running"#).await.is_ok_and(|r| r == "true")
}

/// Opens the Spotify app if it's closed, in the background and minimized (its start-at-login mode), so it
/// shows no window and doesn't take focus. True if it opened it.
async fn ensure_running() -> bool {
    if running().await {
        return false;
    }
    let _ = tokio::process::Command::new("open").args(["-g", "-j", "-a", "Spotify", "--args", "--minimized"]).status().await;
    LAUNCHED.store(true, Ordering::SeqCst);
    true
}

/// Closes the app if Musically opened it and nothing wanted it since `plays`; waits until it's gone,
/// so an open right after starts it afresh (hidden) instead of finding it mid-quit.
async fn close_unless_wanted(plays: u64) {
    let _app = APP.lock().await;
    if PLAYS.load(Ordering::SeqCst) != plays || !LAUNCHED.swap(false, Ordering::SeqCst) {
        return;
    }
    command("quit").await;
    for _ in 0..40 {
        if !running().await {
            return;
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
}

const SPOTIFY_ID: &str = "com.spotify.client";

/// The app you're in, by bundle id.
async fn front_app() -> String {
    let js = "ObjC.import('AppKit'); $.NSWorkspace.sharedWorkspace.frontmostApplication.bundleIdentifier.js";
    let out = tokio::process::Command::new("osascript").args(["-l", "JavaScript", "-e", js]).output().await;
    out.map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default()
}

/// Spotify's own command-line remote (Spotify 1.3.14 and later). It starts songs in the running app
/// without bringing its window up, which AppleScript's `play` does.
// shortcut: assumes Spotify is in /Applications; look it up by bundle id if it's ever installed elsewhere.
const CLI: &str = "/Applications/Spotify.app/Contents/MacOS/spotify_cli";

/// Plays `uri`, or resumes with None, without Spotify taking focus. Without the CLI (an older Spotify)
/// through AppleScript, hiding the window that brings up.
async fn start(uri: Option<&str>) {
    if Path::new(CLI).exists() {
        let args = uri.map_or(vec!["resume"], |u| vec!["play", u]);
        let _ = tokio::process::Command::new(CLI).args(args).kill_on_drop(true).output().await;
    } else {
        keep_hidden(&front_app().await);
        let c = uri.map_or("play".into(), |u| format!(r#"play track "{u}""#));
        let _ = osa(&format!(r#"if application "Spotify" is running then tell application "Spotify" to {c}"#)).await;
    }
}

/// AppleScript's `play` brings Spotify's window up and takes focus. For 6 s this hides it each time it
/// shows and gives focus back to `you` (the app you were in), through NSRunningApplication via JavaScript
/// for Automation: no permission needed. Not when you were in Spotify yourself. Hiding it lets macOS pick
/// the next app (often Finder), so for 2 s after a hide, focus anywhere but `you` goes back to `you`.
fn keep_hidden(you: &str) {
    if you == SPOTIFY_ID || !you.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-') {
        return;
    }
    let js = format!(
        r#"ObjC.import("AppKit");
const first = (id) => {{ const a = $.NSRunningApplication.runningApplicationsWithBundleIdentifier(id); return a.count > 0 ? a.objectAtIndex(0) : null; }};
let hid = -99;
for (let i = 0; i < 24; i++) {{ const s = first("{SPOTIFY_ID}"), you = first("{you}");
  if (s && !s.hidden) {{ s.hide; hid = i; }}
  if (you && !you.active && i - hid <= 8) you.activateWithOptions(0);
  delay(0.25); }}"#
    );
    if let Ok(mut child) = tokio::process::Command::new("osascript").args(["-l", "JavaScript", "-e", &js]).spawn() {
        tauri::async_runtime::spawn(async move { child.wait().await });
    }
}

/// A Spotify-only song is up next: open the app now, hidden, so it's ready when that song starts.
/// Closed again if the song doesn't start within `IDLE` (the queue changed, or you paused).
pub async fn open_ahead() {
    let plays = PLAYS.fetch_add(1, Ordering::SeqCst) + 1;
    {
        let _app = APP.lock().await;
        ensure_running().await;
    }
    tokio::time::sleep(IDLE).await;
    close_unless_wanted(plays).await;
}

/// The next song isn't in Spotify: pause it, and if Musically opened it, close it at once so it stops
/// using memory.
pub async fn release() {
    let plays = PLAYS.load(Ordering::SeqCst);
    {
        let _app = APP.lock().await;
        if PLAYS.load(Ordering::SeqCst) != plays {
            return; // a Spotify song started meanwhile: don't pause it
        }
        command("pause").await;
    }
    close_unless_wanted(plays).await;
}

/// Musically is quitting: close Spotify if Musically opened it, else just pause it if it was playing for us.
pub async fn release_now(playing_ours: bool) {
    if LAUNCHED.swap(false, Ordering::SeqCst) {
        command("quit").await;
    } else if playing_ours {
        command("pause").await;
    }
}

/// Plays `uri` in the Spotify app (opening it hidden) and returns once that song is really playing: right
/// after launch Spotify drops or replaces the request, or pauses it, and a free account may play an ad first.
/// Gives up (Ok(false)) as soon as `wanted` says the song was skipped meanwhile.
pub async fn play(uri: &str, wanted: impl Fn() -> bool) -> Result<bool> {
    if uri.is_empty() || !uri.chars().all(|c| c.is_ascii_alphanumeric() || c == ':') {
        bail!("not a Spotify song");
    }
    PLAYS.fetch_add(1, Ordering::SeqCst);
    let _app = APP.lock().await;
    ensure_running().await;
    for i in 0..60 {
        if !wanted() {
            return Ok(false);
        }
        let now = match osa(r#"tell application "Spotify" to return (id of current track) & "|0|" & (player state as string)"#).await {
            Ok(now) => parse(&now),
            // -1743: the user declined "Music wants to control Spotify".
            Err(e) if e.to_string().contains("-1743") => bail!("allow Music to control Spotify in System Settings → Privacy & Security → Automation"),
            Err(_) => None, // still launching
        };
        let cur = now.as_ref().map_or("", |n| n.id.as_str());
        if cur == uri && now.as_ref().is_some_and(|n| n.playing) {
            return Ok(true);
        }
        if i % 3 == 0 && !cur.starts_with("spotify:ad:") {
            // Retrying on our song, paused: resume it. The first try always starts it from the top, since
            // a song replayed (repeat one) sits paused just before its end.
            start(if i > 0 && cur == uri { None } else { Some(uri) }).await;
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
    bail!("Spotify didn't start it. Is the Spotify app signed in?")
}

pub struct Now {
    pub id: String,
    pub pos: f64,
    pub playing: bool,
    /// The track's exact length, when reported.
    pub dur: Option<f64>,
}

/// Reports what the Spotify app plays once a second, as `id|ms|state|length ms` lines on stderr ("quit" once it
/// has quit). One long-lived osascript: a process per poll would cost ~6% of a core.
/// Checks `is running` first, since addressing Spotify would relaunch it. Killed when dropped.
pub fn watch() -> Result<tokio::process::Child> {
    let script = r#"repeat
if application "Spotify" is running then
tell application "Spotify" to set s to (id of current track) & "|" & ((player position * 1000) as integer) & "|" & (player state as string) & "|" & (duration of current track)
else
set s to "quit"
end if
log s
delay 1
end repeat"#;
    Ok(tokio::process::Command::new("osascript").arg("-e").arg(script).stderr(std::process::Stdio::piped()).kill_on_drop(true).spawn()?)
}

/// One `watch` line; None once Spotify has quit.
pub fn parse(line: &str) -> Option<Now> {
    let mut p = line.splitn(4, '|');
    let (Some(id), Some(ms), Some(state)) = (p.next(), p.next(), p.next()) else { return None };
    let dur = p.next().and_then(|d| d.parse::<f64>().ok()).filter(|d| *d > 0.0).map(|d| d / 1000.0);
    Some(Now { id: id.into(), pos: ms.parse::<f64>().unwrap_or(0.0) / 1000.0, playing: state == "playing", dur })
}

/// `pause`, `play`, `set player position to 30`, ... Does nothing if Spotify isn't running.
pub async fn command(c: &str) {
    if c == "play" {
        return start(None).await;
    }
    let _ = osa(&format!(r#"if application "Spotify" is running then tell application "Spotify" to {c}"#)).await;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn song(id: &str, artist: &str, secs: Option<u32>) -> Item {
        let title = if id == "other" { "Starving Artist" } else { "Get Lucky (feat. Pharrell Williams)" };
        Item { kind: Kind::Song, id: id.into(), title: title.into(), artists: vec![Link { name: artist.into(), id: None }], duration: secs, ..Default::default() }
    }

    #[test]
    fn base_titles() {
        assert_eq!(base_title("VOGUE (feat. Tame Impala & FKA Twigs)"), "vogue");
        assert_eq!(base_title("Flower In A Hurricane [From GTAVI] (feat. SZA)"), "flower in a hurricane");
        assert_eq!(base_title("Song - Remastered 2011"), "song");
        assert_eq!(base_title("(I Can't Get No) Satisfaction"), "(i can't get no) satisfaction");
    }

    #[test]
    fn versions() {
        assert!(same_version("kyu-kurarin", "きゅうくらりん - Kyu-kurarin"));
        assert!(!same_version("Lover Girl (Kasane Teto)", "Lover Girl (Kasane Teto) (Slowed & Reverb)"));
        assert!(!same_version("anybody can find love (except you.)", "anybody can find love (except you.) [Glitch Cat Remix]"));
        assert!(!same_version("a new kind of love - Enkei Remix", "a new kind of love (wiv & 68+1 remix)"));
        assert!(same_version("a new kind of love - Enkei Remix", "a new kind of love (Enkei Remix)"));
        assert!(same_version("Stayin' Alive", "Stayin' Alive")); // "live" is a word, not part of "alive"
        assert!(!same_version("Stayin' Alive", "Stayin' Alive (Live)"));
    }

    #[test]
    fn a_cover_with_the_same_length_is_not_taken_for_the_song() {
        let row = |id: &str, title: &str, artist: &str| Item { kind: Kind::Song, id: id.into(), title: title.into(), artists: vec![Link { name: artist.into(), id: None }], duration: Some(143), ..Default::default() };
        let page = Page { shelves: vec![Shelf { items: vec![row("cover", "Tetoris", "Keith Shinoda"), row("original", "テトリス - Tetoris", "Hiiragi Magnetite")], ..Default::default() }], ..Default::default() };
        let s = Song { title: "Tetoris".into(), artists: vec!["柊マグネタイト".into()], ms: 143_500, ..Default::default() };
        assert!(best(&page, &s).is_none(), "two same-length songs by other names: either could be a cover");
        let one = Page { shelves: vec![Shelf { items: vec![row("original", "テトリス - Tetoris", "Hiiragi Magnetite")], ..Default::default() }], ..Default::default() };
        assert_eq!(best(&one, &s).unwrap().id, "original");
    }

    #[test]
    fn a_guest_credited_in_the_title_counts_as_the_artist() {
        let row = Item { kind: Kind::Song, id: "song".into(), title: "Chu♡Chu♡Chu (feat. TaSk)".into(), artists: vec![Link { name: "Ganeme".into(), id: None }], duration: Some(185), ..Default::default() };
        let other = Item { kind: Kind::Song, id: "other".into(), title: "Chu♡Chu♡Chu".into(), artists: vec![Link { name: "Someone".into(), id: None }], duration: Some(184), ..Default::default() };
        let page = Page { shelves: vec![Shelf { items: vec![other, row], ..Default::default() }], ..Default::default() };
        let s = Song { title: "Chu♡Chu♡Chu".into(), artists: vec!["ガネメ".into(), "TaSk".into()], ms: 184_750, ..Default::default() };
        assert_eq!(best(&page, &s).unwrap().id, "song");
    }

    #[test]
    fn an_original_artist_named_in_the_title_is_not_the_artist() {
        let row = Item { kind: Kind::Song, id: "tribute".into(), title: "Tetoris (Originally Performed By 柊マグネタイト)".into(), artists: vec![Link { name: "Tribute Band".into(), id: None }], duration: Some(170), ..Default::default() };
        let page = Page { shelves: vec![Shelf { items: vec![row], ..Default::default() }], ..Default::default() };
        let s = Song { title: "Tetoris".into(), artists: vec!["柊マグネタイト".into()], ms: 143_500, ..Default::default() };
        assert!(best(&page, &s).is_none());
    }

    #[test]
    fn title_parts() {
        assert_eq!(title_part("きゅうくらりん - Kyu-kurarin", "kyu-kurarin"), Some(1));
        assert_eq!(title_part("Kyu-kurarin (feat. KAFU)", "kyu-kurarin"), Some(0));
        assert_eq!(title_part("Kyu-kurarin - Slowed + Reverb", "kyu-kurarin"), Some(0));
        assert_eq!(title_part("Something Else - Live", "kyu-kurarin"), None);
        assert_eq!(title_part("You’re Under Arrest", &base_title("You're Under Arrest")), Some(0));
        assert_eq!(title_part("(I Can't Get No) Satisfaction", "(i can't get no) satisfaction"), Some(0));
    }

    #[test]
    fn bilingual_youtube_titles_match() {
        // Real search rows for Spotify's "kyu-kurarin" by Iyowa: the Song is titled in Japanese and romaji.
        let row = |id: &str, title: &str, artist: &str| Item { kind: Kind::Song, id: id.into(), title: title.into(), artists: vec![Link { name: artist.into(), id: None }], ..Default::default() };
        let page = Page {
            shelves: vec![Shelf {
                items: vec![
                    row("song", "きゅうくらりん - Kyu-kurarin", "Iyowa"),
                    row("karaoke", "きゅうくらりん（カラオケ）[Originally Performed By いよわ] - Kyu-kurarin (Karaoke) [Originally Performed By Iyowa]", "Karaoke Manekineko"),
                ],
                ..Default::default()
            }],
            ..Default::default()
        };
        let s = Song { title: "kyu-kurarin".into(), artists: vec!["Iyowa".into()], ms: 217_090, ..Default::default() };
        assert_eq!(best(&page, &s).unwrap().id, "song");
    }

    #[test]
    fn a_title_only_in_another_script_matches_the_top_song_by_the_artist() {
        // Real songs-only search rows for Spotify's "Looping the Rooms (feat. HATSUNE MIKU)" by rusino (2:15).
        let row = |id: &str, title: &str, artist: &str, secs: u32| Item { kind: Kind::Song, id: id.into(), title: title.into(), artists: vec![Link { name: artist.into(), id: None }], duration: Some(secs), ..Default::default() };
        let page = |items| Page { shelves: vec![Shelf { items, ..Default::default() }], ..Default::default() };
        let s = |title: &str, ms| Song { title: title.into(), artists: vec!["rusino".into(), "HATSUNE MIKU".into()], ms, ..Default::default() };
        let found = page(vec![row("song", "ループザルーム (feat. Hatsune Miku)", "rusino", 135), row("other", "Static", "Shuu Sakurai", 244)]);
        assert_eq!(best(&found, &s("Looping the Rooms (feat. HATSUNE MIKU)", 135_384)).unwrap().id, "song");
        assert!(best(&found, &s("Looping the Rooms (feat. HATSUNE MIKU)", 140_000)).is_none(), "another length");
        assert!(best(&found, &s("Looping the Rooms (feat. HATSUNE MIKU) - Slowed", 135_384)).is_none(), "another version");
        // Not when it isn't the top song, nor when both titles are in Latin letters (another song by them).
        let second = page(vec![row("other", "Static", "Shuu Sakurai", 244), row("song", "ループザルーム (feat. Hatsune Miku)", "rusino", 135)]);
        assert!(best(&second, &s("Looping the Rooms (feat. HATSUNE MIKU)", 135_384)).is_none());
        let latin = page(vec![row("other", "Lambent Aria", "rusino", 135)]);
        assert!(best(&latin, &s("Looping the Rooms (feat. HATSUNE MIKU)", 135_384)).is_none());
    }

    #[test]
    fn best_prefers_the_artist_then_the_closest_length() {
        let page = Page {
            shelves: vec![Shelf {
                items: vec![
                    Item { kind: Kind::Video, ..song("video", "Daft Punk", Some(369)) },
                    song("other", "Daft Punk", Some(369)),
                    song("no-length", "Daft Punk", None),
                    song("cover", "Some Band", Some(250)),
                    song("radio-edit", "Daft Punk", Some(248)),
                    song("album", "Daft Punk", Some(369)),
                ],
                ..Default::default()
            }],
            ..Default::default()
        };
        let s = |artist: &str, ms| Song { title: "Get Lucky [Radio Edit]".into(), artists: vec![artist.into()], ms, ..Default::default() };
        // Same artist and length but another title never wins; an unknown length isn't a penalty.
        assert_eq!(best(&page, &s("Daft Punk", 369_626)).unwrap().id, "no-length");
        assert_eq!(best(&page, &s("DAFT PUNK", 248_000)).unwrap().id, "no-length");
        // No artist match: only a near-identical length is trusted, and only a uniquely closest one.
        assert_eq!(best(&page, &s("Unknown", 252_000)).unwrap().id, "cover");
        // The cover (250) is 1 s from 251, the radio edit (248) 3 s: the closer one wins.
        assert_eq!(best(&page, &s("Unknown", 251_000)).unwrap().id, "cover");
        assert!(best(&page, &s("Unknown", 300_000)).is_none());
    }

    #[test]
    fn watch_lines() {
        let n = parse("spotify:track:abc|61234|playing|217090").unwrap();
        assert_eq!((n.id.as_str(), n.pos, n.playing, n.dur), ("spotify:track:abc", 61.234, true, Some(217.09)));
        assert_eq!(parse("spotify:track:abc|0|paused").unwrap().dur, None);
        assert!(!parse("spotify:ad:x|0|paused").unwrap().playing);
        assert!(parse("quit").is_none());
    }

    #[test]
    fn missing_songs_play_in_spotify() {
        let s = Song { uri: "spotify:track:abc".into(), title: "Nicole Kidman".into(), artists: vec!["ADÉLA".into()], ms: 181_500, thumb: None };
        let it = in_spotify(&s);
        assert!(is_spotify(&it.id) && it.id == "spotify:track:abc");
        assert_eq!((it.kind, it.duration, it.artists[0].name.as_str()), (Kind::Song, Some(181), "ADÉLA"));
    }
}

#[cfg(test)]
mod live {
    use super::*;

    /// Needs the sidecar next to the test binary: cp target/debug/spotify target/debug/deps/
    #[tokio::test(flavor = "multi_thread")]
    #[ignore]
    async fn public_playlist() {
        let dir = std::env::temp_dir().join("music-spotify-e2e");
        std::fs::create_dir_all(&dir).unwrap();
        let t = std::time::Instant::now();
        let p = browse(&dir, "https://open.spotify.com/playlist/37i9dQZF1DXcBWIGoYBM5M?si=x").await.unwrap();
        let h = p.header.unwrap();
        eprintln!("{} | {} | {}ms", h.title, h.subtitle, t.elapsed().as_millis());
        for i in &p.shelves[0].items {
            eprintln!("  {} - {} ({:?}s)", i.artists.iter().map(|a| a.name.as_str()).collect::<Vec<_>>().join(", "), i.title, i.duration);
        }
        assert!(p.shelves[0].items.len() >= 40);
    }
}

// Not named live_*: `cargo test spotify::live` would drive the real Spotify app too.
#[cfg(test)]
mod spotify_app_control {
    use super::*;
    use tokio::io::AsyncBufReadExt;

    /// Drives the real Spotify app: play, pause, a track's end, and giving up when skipped.
    #[tokio::test(flavor = "multi_thread")]
    #[ignore]
    async fn spotify_app() {
        let (a, dur) = ("spotify:track:5Rxt8qv4DGDbypKLHSDI5i", 364.0);
        let t = std::time::Instant::now();
        assert!(play(a, || true).await.unwrap());
        eprintln!("playing after {}ms", t.elapsed().as_millis());
        let mut w = watch().unwrap();
        let mut lines = tokio::io::BufReader::new(w.stderr.take().unwrap()).lines();
        eprintln!("1: {}", lines.next_line().await.unwrap().unwrap());
        command("pause").await;
        lines.next_line().await.unwrap().unwrap();
        eprintln!("after pause: {}", lines.next_line().await.unwrap().unwrap());
        command("play").await;
        command(&format!("set player position to {}", dur - 6.0)).await;
        lines.next_line().await.unwrap().unwrap();
        for i in 0..15 {
            let l = lines.next_line().await.unwrap().unwrap();
            eprintln!("end {i}: {l}");
            if !l.starts_with(a) {
                break;
            }
        }
        // A skip while Spotify is starting a song stops the attempt at once.
        let t = std::time::Instant::now();
        assert!(!play("spotify:track:3UAB5IGVkLgBHxn5vzEn2w", || false).await.unwrap());
        assert!(t.elapsed().as_millis() < 100);
        command("pause").await;
    }
}

// Drives the real Spotify app (opens it, plays a muted song, closes it): run only on purpose.
#[cfg(test)]
mod spotify_app_hidden {
    use super::*;
    use tokio::io::AsyncBufReadExt;

    /// Every 50 ms, until killed: the app in front, whether Spotify is active, and Spotify's windows on
    /// screen. Spins the run loop so NSWorkspace sees app switches.
    const SAMPLER: &str = r#"ObjC.import("AppKit"); ObjC.import("CoreGraphics");
for (;;) {
  const front = $.NSWorkspace.sharedWorkspace.frontmostApplication.bundleIdentifier.js;
  const a = $.NSRunningApplication.runningApplicationsWithBundleIdentifier("com.spotify.client");
  const wins = (ObjC.deepUnwrap(ObjC.castRefToObject($.CGWindowListCopyWindowInfo($.kCGWindowListOptionOnScreenOnly, 0))) || [])
    .filter(w => w.kCGWindowOwnerName === "Spotify" && w.kCGWindowLayer === 0).length;
  console.log(front + " " + (a.count > 0 && a.objectAtIndex(0).active) + " " + wins);
  $.NSRunLoop.currentRunLoop.runUntilDate($.NSDate.dateWithTimeIntervalSinceNow(0.05));
}"#;

    async fn state() -> String {
        osa(r#"tell application "Spotify" to return (id of current track) & " " & (player state as string)"#).await.unwrap_or_default()
    }

    #[tokio::test(flavor = "multi_thread")]
    #[ignore]
    async fn plays_without_a_window_or_focus_and_closes_when_done() {
        assert!(!running().await, "close Spotify first");
        let mut sampler = tokio::process::Command::new("osascript").args(["-l", "JavaScript", "-e", SAMPLER]).stderr(std::process::Stdio::piped()).kill_on_drop(true).spawn().unwrap();
        let mut samples = tokio::io::BufReader::new(sampler.stderr.take().unwrap()).lines();
        let before = samples.next_line().await.unwrap().unwrap();
        let collect = tokio::spawn(async move {
            let mut seen = std::collections::BTreeMap::<String, usize>::new();
            while let Ok(Some(l)) = samples.next_line().await {
                *seen.entry(l).or_default() += 1;
            }
            seen
        });

        tokio::spawn(open_ahead());
        // Muted before it plays anything. Not asked before open_ahead() has opened it (a `tell` would open
        // it itself), nor before it has loaded its player (it reports volume 0 until then).
        let mut vol = String::new();
        for _ in 0..60 {
            if LAUNCHED.load(Ordering::SeqCst) && osa(r#"if application "Spotify" is running then tell application "Spotify" to return player state as string"#).await.unwrap_or_default() == "paused" {
                vol = osa(r#"tell application "Spotify" to return sound volume"#).await.unwrap();
                break;
            }
            tokio::time::sleep(Duration::from_millis(500)).await;
        }
        eprintln!("volume {vol}");
        assert!(!vol.is_empty() && vol != "0", "volume {vol:?}");
        command("set sound volume to 0").await;
        let uri = "spotify:track:72wehM3q2RVZb4XLmAkyTr";
        assert!(play(uri, || true).await.unwrap());
        tokio::time::sleep(Duration::from_secs(3)).await;
        eprintln!("playing: {}", state().await);
        command("pause").await;
        tokio::time::sleep(Duration::from_secs(1)).await;
        eprintln!("paused: {}", state().await);
        command("play").await;
        tokio::time::sleep(Duration::from_secs(2)).await;
        let resumed = state().await;
        eprintln!("resumed: {resumed}");
        command("set player position to 30").await;
        tokio::time::sleep(Duration::from_secs(1)).await;
        command(&format!("set sound volume to {vol}")).await;
        release().await;
        let closed = !running().await;
        drop(sampler);
        let seen = collect.await.unwrap();
        eprintln!("before: {before}");
        for (l, n) in &seen {
            eprintln!("  {n:>4} × {l}");
        }
        assert!(closed, "Spotify still open after release");
        assert_eq!(resumed, format!("{uri} playing"));
        let (front, _) = before.split_once(' ').unwrap();
        assert!(seen.keys().all(|l| *l == format!("{front} false 0")), "Spotify showed a window or took focus");
    }
}
