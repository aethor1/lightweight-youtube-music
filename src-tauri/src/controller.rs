//! Playback controller: queue, repeat/shuffle, autoplay radio, and glue between
//! the resolver, the audio thread, the UI and the OS media controls.

use crate::{
    audio,
    downloads::Downloads,
    media,
    models::{Item, Settings},
    resolver::Resolver,
    spotify,
    stream::{Stream, StreamSource},
    yt::Yt,
};
use anyhow::{anyhow, Result};
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::sync::{
    atomic::{AtomicBool, AtomicU64, Ordering},
    mpsc::Sender,
    Arc, OnceLock,
};
use tauri::{AppHandle, Emitter};

/// Played items kept behind the current one in Up next.
const MAX_PLAYED: usize = 50;
/// Radio extension tops the queue up to about this many items ahead.
const RADIO_AHEAD: usize = 50;
/// Seconds before a song ends at which the Spotify app is opened for a Spotify-only song after it.
const SPOTIFY_AHEAD: f64 = 30.0;

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum Repeat {
    #[default]
    Off,
    All,
    One,
}

#[derive(Default)]
struct State {
    queue: Vec<Item>,
    unshuffled: Option<Vec<Item>>,
    index: Option<usize>,
    /// Where the list the user last started begins (items before it are kept history).
    /// Repeat-all wraps here, not into that history.
    base: usize,
    token: u64,
    playing: bool,
    loading: bool,
    volume: f32,
    repeat: Repeat,
    error: Option<String>,
    pos: f64,
    /// Unix ms when `pos` was last updated by the audio thread.
    pos_at: i64,
    /// (token, seconds): once that load is in, seek there. A song resumed after its stream dropped.
    resume_at: Option<(u64, f64)>,
    dur: f64,
    autoplay_radio: bool,
    prewarm_next: bool,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    queue: Vec<Item>,
    index: Option<usize>,
    playing: bool,
    loading: bool,
    volume: f32,
    repeat: Repeat,
    shuffle: bool,
    error: Option<String>,
    dur: f64,
}

#[derive(Serialize, Clone)]
pub struct Pos {
    pos: f64,
    dur: f64,
    playing: bool,
}

pub struct Controller {
    app: AppHandle,
    yt: Arc<Yt>,
    res: Arc<Resolver>,
    dl: Arc<Downloads>,
    audio: Sender<audio::Cmd>,
    st: Mutex<State>,
    /// The playing song's stream, and the next song's prewarmed one. Nothing else is kept.
    cur: Mutex<Option<Arc<Stream>>>,
    next_up: Mutex<Option<Arc<Stream>>>,
    extending: AtomicBool,
    /// Bumped per seek so only the newest prepared seek is applied.
    seek_serial: Arc<AtomicU64>,
    /// Serial of a seek still being prepared (0 = none); position reports wait for it.
    seek_pending: Arc<AtomicU64>,
    pub media: OnceLock<Sender<media::Upd>>,
    /// The current song plays in the Spotify app (YouTube Music doesn't have it), not here.
    spotify: AtomicBool,
    /// Token of the song during which the Spotify app was opened ahead for the next one.
    spotify_ahead: AtomicU64,
}

/// The next song plays in Spotify and this one, not in Spotify itself, ends within `SPOTIFY_AHEAD`
/// (or its length isn't known).
fn spotify_up_next(st: &State, pos: f64) -> bool {
    let Some(i) = st.index else { return false };
    let in_spotify = |j: usize| st.queue.get(j).is_some_and(|it| spotify::is_spotify(&it.id));
    !in_spotify(i) && in_spotify(i + 1) && st.repeat != Repeat::One && (st.dur <= 0.0 || st.dur - pos < SPOTIFY_AHEAD)
}

fn trim_played(st: &mut State) {
    if let Some(i) = st.index {
        if i > MAX_PLAYED {
            let cut = i - MAX_PLAYED;
            st.queue.drain(..cut);
            st.index = Some(i - cut);
            st.base = st.base.saturating_sub(cut);
        }
    }
}

fn rand_u64() -> u64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    static SEED: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let mut x = SEED.load(std::sync::atomic::Ordering::Relaxed)
        ^ SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos() as u64;
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    SEED.store(x, std::sync::atomic::Ordering::Relaxed);
    x
}

impl Controller {
    pub fn new(app: AppHandle, yt: Arc<Yt>, res: Arc<Resolver>, dl: Arc<Downloads>) -> Arc<Self> {
        let (etx, mut erx) = tokio::sync::mpsc::unbounded_channel();
        let audio = audio::spawn(etx);
        let ctl = Arc::new(Self {
            app,
            yt,
            res,
            dl,
            audio,
            st: Mutex::new(State { volume: 0.8, autoplay_radio: true, prewarm_next: true, ..Default::default() }),
            cur: Mutex::new(None),
            next_up: Mutex::new(None),
            extending: AtomicBool::new(false),
            seek_serial: Arc::new(AtomicU64::new(0)),
            seek_pending: Arc::new(AtomicU64::new(0)),
            media: OnceLock::new(),
            spotify: AtomicBool::new(false),
            spotify_ahead: AtomicU64::new(0),
        });
        let _ = ctl.audio.send(audio::Cmd::Volume(0.8));
        let c = ctl.clone();
        tauri::async_runtime::spawn(async move {
            while let Some(e) = erx.recv().await {
                c.on_audio(e);
            }
        });
        ctl
    }

    pub fn apply_settings(self: &Arc<Self>, s: &Settings) {
        {
            let mut st = self.st.lock();
            st.autoplay_radio = s.autoplay_radio;
            st.prewarm_next = s.prewarm_next;
            if !s.prewarm_next {
                if let Some(next) = self.next_up.lock().take() {
                    next.cancel();
                }
            }
        }
        self.prefetch_next();
    }

    fn snapshot(st: &State) -> Snapshot {
        Snapshot {
            queue: st.queue.clone(),
            index: st.index,
            playing: st.playing,
            loading: st.loading,
            volume: st.volume,
            repeat: st.repeat,
            shuffle: st.unshuffled.is_some(),
            error: st.error.clone(),
            dur: st.dur,
        }
    }

    fn emit(&self) {
        let snap = Self::snapshot(&self.st.lock());
        let _ = self.app.emit("player", snap);
        self.push_media_state();
    }

    pub fn state(&self) -> Snapshot {
        Self::snapshot(&self.st.lock())
    }

    /// Current song, position (s), duration (s), playing, and unix ms when `pos` was read.
    pub fn now(&self) -> Option<(Item, f64, f64, bool, i64)> {
        let st = self.st.lock();
        let it = st.index.and_then(|i| st.queue.get(i).cloned())?;
        Some((it, st.pos, st.dur, st.playing && !st.loading, st.pos_at))
    }

    /// Real length of a track in seconds: the decoder's for the playing song, else the
    /// stream's reported length (cached by prewarm). Home/Discover items carry none.
    pub async fn duration_of(&self, id: &str) -> f64 {
        {
            let st = self.st.lock();
            if st.dur > 0.0 && st.index.and_then(|i| st.queue.get(i)).is_some_and(|it| it.id == id) {
                return st.dur;
            }
        }
        if let Some(p) = self.dl.path(id) {
            return tauri::async_runtime::spawn_blocking(move || {
                use rodio::Source;
                std::fs::File::open(p).ok().and_then(|f| rodio::Decoder::try_from(f).ok()).and_then(|d| d.total_duration())
            })
            .await
            .ok()
            .flatten()
            .map_or(0.0, |d| d.as_secs_f64());
        }
        self.res.head(id).await.map_or(0.0, |s| s.dur)
    }

    fn current(&self) -> Option<Item> {
        let st = self.st.lock();
        st.index.and_then(|i| st.queue.get(i).cloned())
    }

    fn push_media_state(&self) {
        if let Some(tx) = self.media.get() {
            let st = self.st.lock();
            let _ = tx.send(media::Upd::Playback { playing: st.playing, pos: st.pos, stopped: st.index.is_none() });
        }
    }

    fn push_media_meta(&self) {
        if let (Some(tx), Some(it)) = (self.media.get(), self.current()) {
            let _ = tx.send(media::Upd::Meta {
                title: it.title.clone(),
                artist: it.artists.iter().map(|a| a.name.as_str()).collect::<Vec<_>>().join(", "),
                album: it.album.as_ref().map(|a| a.name.clone()).unwrap_or_default(),
                cover: it.thumb.as_deref().map(crate::big_thumb),
                dur: it.duration.unwrap_or(0) as f64,
            });
        }
    }

    // ---- loading ---------------------------------------------------------

    fn load(self: &Arc<Self>, paused: bool) {
        let (token, item) = {
            let mut st = self.st.lock();
            trim_played(&mut st);
            let Some(item) = st.index.and_then(|i| st.queue.get(i).cloned()) else { return };
            st.token += 1;
            st.loading = true;
            st.error = None;
            st.playing = !paused;
            st.pos = 0.0;
            st.dur = item.duration.unwrap_or(0) as f64;
            (st.token, item)
        };
        self.stop_stream();
        self.seek_pending.store(0, Ordering::SeqCst);
        let _ = self.audio.send(audio::Cmd::Stop);
        let in_spotify = spotify::is_spotify(&item.id);
        if self.spotify.swap(in_spotify, Ordering::SeqCst) && !in_spotify {
            tauri::async_runtime::spawn(spotify::release());
        }
        self.emit();
        self.push_media_meta();
        let me = self.clone();
        tauri::async_runtime::spawn(async move {
            if in_spotify {
                return me.play_in_spotify(item, token).await;
            }
            let res = me.open_source(&item.id, token).await;
            let mut st = me.st.lock();
            if st.token != token {
                return;
            }
            match res {
                Ok(src) => {
                    let paused = !st.playing;
                    drop(st);
                    let _ = me.audio.send(audio::Cmd::Load { src, token, paused });
                }
                Err(e) => {
                    st.loading = false;
                    st.playing = false;
                    st.error = Some(format!("Couldn't play \"{}\": {e}", item.title));
                    drop(st);
                    me.emit();
                }
            }
        });
    }

    /// Plays a song YouTube Music lacks in the Spotify app, then follows it there once a second,
    /// feeding the same position / loaded / ended events the audio thread sends.
    async fn play_in_spotify(self: Arc<Self>, item: Item, token: u64) {
        match spotify::play(&item.id, || self.st.lock().token == token).await {
            Ok(true) => {}
            // Skipped while Spotify was starting it: unless the new song plays there too, stop it.
            Ok(false) => {
                if !self.spotify.load(Ordering::SeqCst) {
                    spotify::release().await;
                }
                return;
            }
            Err(e) => return self.on_audio(audio::Evt::Failed { token, msg: format!("Couldn't play \"{}\" in Spotify: {e}", item.title) }),
        }
        if !self.st.lock().playing {
            spotify::command("pause").await;
        }
        let dur = item.duration.unwrap_or(0) as f64;
        self.on_audio(audio::Evt::Loaded { token, dur });
        let Ok(mut watch) = spotify::watch() else {
            return self.on_audio(audio::Evt::Failed { token, msg: "Couldn't follow the Spotify app".into() });
        };
        let mut lines = tokio::io::AsyncBufReadExt::lines(tokio::io::BufReader::new(watch.stderr.take().unwrap()));
        let mut last = 0.0;
        let mut nudged = false;
        while let Ok(Some(line)) = lines.next_line().await {
            if self.st.lock().token != token {
                return; // dropping `watch` ends it
            }
            match spotify::parse(&line) {
                Some(n) if n.id == item.id => {
                    // A lone track that finishes stops back at 0:00 (Spotify autoplay off).
                    if !n.playing && n.pos < 1.0 && dur > 0.0 && last > dur - 3.0 {
                        break;
                    }
                    // Stop it right as it ends, before Spotify moves on to a song of its own.
                    let end = n.dur.unwrap_or(dur);
                    if n.playing && end > 0.0 && end - n.pos <= 1.2 {
                        tokio::time::sleep(std::time::Duration::from_secs_f64((end - n.pos - 0.1).max(0.0))).await;
                        if self.st.lock().token != token {
                            return;
                        }
                        break;
                    }
                    // Spotify sometimes pauses a song a second or two after starting it: resume it once.
                    if !n.playing && !nudged && n.pos < 5.0 && self.st.lock().playing {
                        nudged = true;
                        spotify::command("play").await;
                    }
                    last = n.pos;
                    self.on_audio(audio::Evt::Pos { pos: n.pos, dur, playing: n.playing });
                }
                Some(n) if n.id.starts_with("spotify:ad:") => {}
                // Spotify moved on to a song of its own: ours is over.
                Some(_) => break,
                None => {
                    self.spotify.store(false, Ordering::SeqCst);
                    return self.on_audio(audio::Evt::Failed { token, msg: "Spotify was closed".into() });
                }
            }
        }
        if self.st.lock().token == token {
            // Free accounts autoplay something else; the next song (if in Spotify) starts it again.
            spotify::command("pause").await;
            self.on_audio(audio::Evt::Ended { token });
        }
    }

    /// Stopping or quitting: true if the Spotify app was playing for us (the caller pauses it,
    /// so it isn't left playing on its own).
    pub fn release_spotify(&self) -> bool {
        self.spotify.swap(false, Ordering::SeqCst)
    }

    fn stop_stream(&self) {
        if let Some(s) = self.cur.lock().take() {
            s.cancel();
        }
    }

    /// A ready-to-play source: the downloaded file if there is one, else a memory stream
    /// (reusing the prewarmed one when it matches). The decoder is built off the audio thread.
    async fn open_source(self: &Arc<Self>, id: &str, token: u64) -> Result<audio::Src> {
        if let Some(p) = self.dl.path(id) {
            let src = tauri::async_runtime::spawn_blocking(move || -> Result<audio::Src> {
                Ok(Box::new(rodio::Decoder::try_from(std::fs::File::open(p)?)?))
            });
            return src.await?;
        }
        let pre = {
            let mut n = self.next_up.lock();
            if n.as_ref().is_some_and(|s| s.id == id) { n.take() } else { None }
        };
        let s = match pre {
            Some(s) => s,
            None => Stream::open(self.res.clone(), id.to_string(), true).await?,
        };
        s.activate();
        {
            let st = self.st.lock();
            if st.token != token {
                s.cancel();
                return Err(anyhow!("superseded"));
            }
            *self.cur.lock() = Some(s.clone());
        }
        let src = tauri::async_runtime::spawn_blocking(move || StreamSource::new(s)).await?.map_err(|e| anyhow!("{e}"))?;
        Ok(Box::new(src))
    }

    /// Prewarm the song after the current one (URLs + first chunk); drop any other prewarm.
    fn prefetch_next(self: &Arc<Self>) {
        let next = {
            let st = self.st.lock();
            if !st.prewarm_next {
                return;
            }
            st.index.and_then(|i| st.queue.get(i + 1)).map(|i| i.id.clone())
        };
        let next = next.filter(|id| self.dl.path(id).is_none() && !spotify::is_spotify(id));
        {
            let mut n = self.next_up.lock();
            if n.as_ref().map(|s| &s.id) == next.as_ref() {
                return;
            }
            if let Some(old) = n.take() {
                old.cancel();
            }
        }
        let Some(id) = next else { return };
        let me = self.clone();
        tauri::async_runtime::spawn(async move {
            let Ok(s) = Stream::open(me.res.clone(), id.clone(), false).await else { return };
            let st = me.st.lock();
            let still_next = st.prewarm_next && st.index.and_then(|i| st.queue.get(i + 1)).is_some_and(|i| i.id == id);
            let mut n = me.next_up.lock();
            if still_next && n.is_none() {
                *n = Some(s);
            } else {
                s.cancel();
            }
        });
    }

    /// Hover warm-up from the UI: resolve the fast URL only (no yt-dlp process).
    pub fn prewarm(&self, id: String) {
        if !self.st.lock().prewarm_next || spotify::is_spotify(&id) {
            return;
        }
        let r = self.res.clone();
        tauri::async_runtime::spawn(async move {
            let _ = r.head(&id).await;
        });
    }

    fn on_audio(self: &Arc<Self>, e: audio::Evt) {
        match e {
            audio::Evt::Pos { pos, dur, playing } => {
                let mut st = self.st.lock();
                if st.loading {
                    return;
                }
                // A stream seek is in flight: drop reports until one lands near its target.
                if self.seek_pending.load(Ordering::SeqCst) != 0 {
                    if (pos - st.pos).abs() > 1.5 {
                        return;
                    }
                    self.seek_pending.store(0, Ordering::SeqCst);
                }
                st.pos = pos;
                st.pos_at = chrono::Utc::now().timestamp_millis();
                if dur > 0.0 {
                    st.dur = dur;
                }
                let d = st.dur;
                let ahead = spotify_up_next(&st, pos) && self.spotify_ahead.swap(st.token, Ordering::SeqCst) != st.token;
                drop(st);
                if ahead {
                    tauri::async_runtime::spawn(spotify::open_ahead());
                }
                let _ = self.app.emit("pos", Pos { pos, dur: d, playing });
            }
            audio::Evt::Loaded { token, dur } => {
                let resume;
                {
                    let mut st = self.st.lock();
                    if st.token != token {
                        return;
                    }
                    st.loading = false;
                    st.pos_at = chrono::Utc::now().timestamp_millis(); // the lyrics overlay counts from here
                    resume = st.resume_at.take().filter(|r| r.0 == token).map(|r| r.1);
                    if dur > 0.0 {
                        st.dur = dur;
                        // Home/Discover items arrive without a length; fill in the real one.
                        if let Some(it) = st.index.and_then(|i| st.queue.get_mut(i)) {
                            it.duration.get_or_insert(dur.round() as u32);
                        }
                    }
                }
                self.emit();
                self.push_media_meta();
                self.prefetch_next();
                if let Some(at) = resume {
                    self.seek(at);
                }
            }
            audio::Evt::Ended { token } => {
                if self.st.lock().token != token {
                    return;
                }
                // A stream that died mid-song ends the decoder too: report it, don't skip on.
                let err = self.cur.lock().as_ref().and_then(|s| s.error());
                if let Some(e) = err {
                    let mut st = self.st.lock();
                    st.playing = false;
                    st.error = Some(format!("Playback stopped: {e}"));
                    drop(st);
                    self.emit();
                    return;
                }
                self.advance(true);
            }
            audio::Evt::Failed { token, msg } => {
                let mut st = self.st.lock();
                if token != 0 && st.token != token {
                    return;
                }
                st.loading = false;
                st.playing = false;
                st.error = Some(msg);
                drop(st);
                self.emit();
            }
        }
    }

    // ---- public controls --------------------------------------------------

    pub fn play_items(self: &Arc<Self>, items: Vec<Item>, index: usize, radio: bool) {
        let items: Vec<Item> = items.into_iter().filter(|i| i.kind.playable()).collect();
        if items.is_empty() {
            return;
        }
        let index = index.min(items.len() - 1);
        let seed = items[index].id.clone();
        {
            let mut st = self.st.lock();
            // Keep what was already played (through the current song) visible in front.
            let mut played: Vec<Item> = match st.index {
                Some(c) => st.queue.iter().take(c + 1).cloned().collect(),
                None => vec![],
            };
            played.retain(|p| !items.iter().any(|i| i.id == p.id));
            let start = played.len();
            played.extend(items);
            st.queue = played;
            st.unshuffled = None;
            st.index = Some(start + index);
            st.base = start;
            trim_played(&mut st);
        }
        self.load(false);
        if radio {
            self.extend_with_radio(seed, false);
        }
    }

    pub async fn play_playlist(self: &Arc<Self>, playlist_id: String, shuffle: bool) -> anyhow::Result<()> {
        let items = self.yt.playlist_queue(&playlist_id).await?;
        self.play_items(items, 0, false);
        if shuffle {
            self.toggle_shuffle();
        }
        Ok(())
    }

    /// Extend Up next with radio from the last queued song (user scrolled to the bottom).
    pub fn queue_more(self: &Arc<Self>) {
        if !self.st.lock().autoplay_radio {
            return;
        }
        let seed = self.st.lock().queue.last().map(|i| i.id.clone());
        let Some(seed) = seed else { return };
        if self.extending.swap(true, Ordering::SeqCst) {
            return;
        }
        let me = self.clone();
        tauri::async_runtime::spawn(async move {
            if let Ok(radio) = me.yt.radio(&seed).await {
                if me.append_radio(radio, None) {
                    me.emit();
                    me.prefetch_next();
                }
            }
            me.extending.store(false, Ordering::SeqCst);
        });
    }

    /// Append unseen radio items, up to `cap` items ahead of the current one. True if any were added.
    fn append_radio(&self, radio: Vec<Item>, cap: Option<usize>) -> bool {
        let mut st = self.st.lock();
        if !st.autoplay_radio {
            return false;
        }
        let before = st.queue.len();
        let mut ahead = before.saturating_sub(st.index.map_or(0, |i| i + 1));
        for it in radio {
            if cap.is_some_and(|c| ahead >= c) {
                break;
            }
            if !st.queue.iter().any(|q| q.id == it.id) {
                st.queue.push(it);
                ahead += 1;
            }
        }
        st.queue.len() > before
    }

    fn extend_with_radio(self: &Arc<Self>, seed: String, then_advance: bool) {
        if !self.st.lock().autoplay_radio {
            if then_advance {
                self.stop_at_end();
            }
            return;
        }
        let me = self.clone();
        tauri::async_runtime::spawn(async move {
            let Ok(radio) = me.yt.radio(&seed).await else {
                if then_advance {
                    me.stop_at_end();
                }
                return;
            };
            let added = me.append_radio(radio, Some(RADIO_AHEAD));
            if then_advance {
                if added {
                    {
                        let mut st = me.st.lock();
                        st.index = st.index.map(|i| i + 1);
                    }
                    me.load(false);
                } else {
                    me.stop_at_end();
                }
            } else {
                me.emit();
                me.prefetch_next();
            }
        });
    }

    fn stop_at_end(&self) {
        let mut st = self.st.lock();
        st.playing = false;
        st.pos = 0.0;
        drop(st);
        if self.release_spotify() {
            tauri::async_runtime::spawn(spotify::release());
        }
        self.emit();
    }

    fn advance(self: &Arc<Self>, auto: bool) {
        let mut st = self.st.lock();
        let Some(i) = st.index else { return };
        if auto && st.repeat == Repeat::One {
            drop(st);
            self.load(false);
            return;
        }
        if i + 1 < st.queue.len() {
            st.index = Some(i + 1);
            drop(st);
            self.load(false);
        } else if st.repeat == Repeat::All && !st.queue.is_empty() {
            st.index = Some(st.base.min(i));
            drop(st);
            self.load(false);
        } else {
            let seed = st.queue[i].id.clone();
            drop(st);
            self.extend_with_radio(seed, true);
        }
    }

    pub fn toggle(self: &Arc<Self>) {
        let mut st = self.st.lock();
        if st.index.is_none() {
            return;
        }
        // Finished playback restarts the track; a song that stopped mid-way (its stream dropped) picks up
        // where it stopped.
        if !st.playing && !st.loading && (st.error.is_some() || (st.dur > 0.0 && st.pos <= 0.0)) {
            let at = if st.error.is_some() { st.pos } else { 0.0 };
            drop(st);
            self.load(false);
            if at > 1.0 {
                let mut st = self.st.lock();
                st.resume_at = Some((st.token, at));
            }
            return;
        }
        st.playing = !st.playing;
        let cmd = if st.playing { audio::Cmd::Play } else { audio::Cmd::Pause };
        if self.spotify.load(Ordering::SeqCst) {
            tauri::async_runtime::spawn(spotify::command(if st.playing { "play" } else { "pause" }));
        }
        drop(st);
        let _ = self.audio.send(cmd);
        self.emit();
    }

    pub fn set_playing(self: &Arc<Self>, playing: bool) {
        if self.st.lock().playing != playing {
            self.toggle();
        }
    }

    pub fn next(self: &Arc<Self>) {
        self.advance(false);
    }

    pub fn prev(self: &Arc<Self>) {
        let mut st = self.st.lock();
        let Some(i) = st.index else { return };
        if st.pos > 3.0 || i == 0 {
            drop(st);
            self.seek(0.0);
        } else {
            st.index = Some(i - 1);
            drop(st);
            self.load(false);
        }
    }

    pub fn seek(&self, s: f64) {
        let s = s.max(0.0);
        let token = {
            let mut st = self.st.lock();
            st.pos = s;
            st.pos_at = chrono::Utc::now().timestamp_millis();
            st.token
        };
        self.push_media_state();
        if self.spotify.load(Ordering::SeqCst) {
            tauri::async_runtime::spawn(async move { spotify::command(&format!("set player position to {s:.1}")).await });
            return;
        }
        // Downloaded files seek in place. Streams rebuild their decoder, which can block on the
        // network when seeking ahead of what's buffered, so prepare it here and swap it in.
        let Some(stream) = self.cur.lock().clone() else {
            let _ = self.audio.send(audio::Cmd::Seek(s));
            return;
        };
        let serial = self.seek_serial.fetch_add(1, Ordering::SeqCst) + 1;
        // Until the new source is in, the old one keeps reporting its position; hide that so
        // the UI (lyrics) doesn't snap back to the pre-seek line.
        self.seek_pending.store(serial, Ordering::SeqCst);
        let audio = self.audio.clone();
        let latest = self.seek_serial.clone();
        let pending = self.seek_pending.clone();
        tauri::async_runtime::spawn_blocking(move || {
            use rodio::Source;
            // On failure, stop holding position reports. On success the Pos handler releases
            // the hold once a report lands near the target (stale ones may still be queued).
            struct Fail(Arc<AtomicU64>, u64, bool);
            impl Drop for Fail {
                fn drop(&mut self) {
                    if !self.2 {
                        let _ = self.0.compare_exchange(self.1, 0, Ordering::SeqCst, Ordering::SeqCst);
                    }
                }
            }
            let mut guard = Fail(pending, serial, false);
            let Ok(mut src) = StreamSource::new(stream) else { return };
            if s > 0.0 && src.try_seek(std::time::Duration::from_secs_f64(s)).is_err() {
                return;
            }
            // A newer seek superseded this one.
            if latest.load(Ordering::SeqCst) == serial {
                guard.2 = audio.send(audio::Cmd::Replace { src: Box::new(src), token, at: s }).is_ok();
            }
        });
    }

    pub fn set_volume(&self, v: f32) {
        let v = v.clamp(0.0, 1.0);
        self.st.lock().volume = v;
        let _ = self.audio.send(audio::Cmd::Volume(v));
        if self.spotify.load(Ordering::SeqCst) {
            let pct = (v * 100.0).round() as u8;
            tauri::async_runtime::spawn(async move { spotify::command(&format!("set sound volume to {pct}")).await });
        }
    }

    pub fn jump(self: &Arc<Self>, i: usize) {
        {
            let mut st = self.st.lock();
            if i >= st.queue.len() {
                return;
            }
            st.index = Some(i);
        }
        self.load(false);
    }

    pub fn remove(self: &Arc<Self>, i: usize) {
        let mut st = self.st.lock();
        if i >= st.queue.len() {
            return;
        }
        let cur = st.index;
        st.queue.remove(i);
        if i < st.base {
            st.base -= 1;
        }
        match cur {
            Some(c) if i < c => st.index = Some(c - 1),
            Some(c) if i == c => {
                // Removing the last upcoming song (or the only one) stops instead of replaying played history.
                if c >= st.queue.len() {
                    st.index = st.queue.len().checked_sub(1);
                    st.playing = false;
                    st.pos = 0.0;
                    drop(st);
                    self.stop_stream();
                    if self.release_spotify() {
                        tauri::async_runtime::spawn(spotify::release());
                    }
                    let _ = self.audio.send(audio::Cmd::Stop);
                    self.emit();
                    return;
                }
                drop(st);
                self.load(false);
                return;
            }
            _ => {}
        }
        drop(st);
        self.emit();
    }

    pub fn move_item(&self, from: usize, to: usize) {
        let mut st = self.st.lock();
        let n = st.queue.len();
        if from >= n || to >= n || from == to {
            return;
        }
        let it = st.queue.remove(from);
        st.queue.insert(to, it);
        if let Some(c) = st.index {
            st.index = Some(if c == from {
                to
            } else if from < c && to >= c {
                c - 1
            } else if from > c && to <= c {
                c + 1
            } else {
                c
            });
        }
        drop(st);
        self.emit();
    }

    pub fn enqueue(self: &Arc<Self>, items: Vec<Item>, next: bool) {
        let items: Vec<Item> = items.into_iter().filter(|i| i.kind.playable()).collect();
        if items.is_empty() {
            return;
        }
        let start_now = {
            let mut st = self.st.lock();
            match st.index {
                None => {
                    st.queue = items;
                    st.index = Some(0);
                    st.base = 0;
                    true
                }
                Some(c) => {
                    let at = if next { c + 1 } else { st.queue.len() };
                    for (k, it) in items.into_iter().enumerate() {
                        st.queue.insert(at + k, it);
                    }
                    false
                }
            }
        };
        if start_now {
            self.load(false);
        } else {
            self.emit();
            self.prefetch_next();
        }
    }

    pub fn set_repeat(&self, r: Repeat) {
        self.st.lock().repeat = r;
        self.emit();
    }

    pub fn toggle_shuffle(self: &Arc<Self>) {
        let mut st = self.st.lock();
        let Some(c) = st.index else { return };
        if let Some(orig) = st.unshuffled.take() {
            let cur_id = st.queue[c].id.clone();
            st.index = orig.iter().position(|i| i.id == cur_id).or(Some(0));
            st.queue = orig;
        } else {
            // Only what's after the current song is shuffled; played items stay put.
            st.unshuffled = Some(st.queue.clone());
            let mut rest = st.queue.split_off(c + 1);
            for i in (1..rest.len()).rev() {
                let j = (rand_u64() % (i as u64 + 1)) as usize;
                rest.swap(i, j);
            }
            st.queue.extend(rest);
        }
        drop(st);
        self.emit();
        self.prefetch_next();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trim_preserves_queue_at_or_below_history_limit() {
        for index in [0, 49, 50] {
            let mut st = State {
                queue: (0..60).map(|n| Item { id: format!("v{n}"), ..Default::default() }).collect(),
                index: Some(index),
                base: 10,
                ..Default::default()
            };
            let before: Vec<_> = st.queue.iter().map(|it| it.id.clone()).collect();
            trim_played(&mut st);
            assert_eq!(st.queue.iter().map(|it| it.id.clone()).collect::<Vec<_>>(), before);
            assert_eq!(st.index, Some(index));
            assert_eq!(st.base, 10);
        }
    }

    #[test]
    fn trim_without_current_item_preserves_queue() {
        let mut st = State {
            queue: (0..120).map(|n| Item { id: format!("v{n}"), ..Default::default() }).collect(),
            base: 70,
            ..Default::default()
        };
        trim_played(&mut st);
        assert_eq!(st.queue.iter().map(|it| it.id.clone()).collect::<Vec<_>>(),
            (0..120).map(|n| format!("v{n}")).collect::<Vec<_>>());
        assert_eq!(st.index, None);
        assert_eq!(st.base, 70);
    }

    #[test]
    fn trim_caps_history_preserves_upcoming_items_and_is_idempotent() {
        let mut st = State {
            queue: (0..120).map(|n| Item { id: format!("v{n}"), ..Default::default() }).collect(),
            index: Some(100),
            base: 70,
            ..Default::default()
        };
        for _ in 0..2 {
            trim_played(&mut st);
            assert_eq!(st.index, Some(50));
            assert_eq!(st.base, 20);
            assert_eq!(st.queue.iter().map(|it| it.id.clone()).collect::<Vec<_>>(),
                (50..120).map(|n| format!("v{n}")).collect::<Vec<_>>());
        }
    }

    #[test]
    fn spotify_opens_ahead_only_near_the_end_of_a_song_before_a_spotify_one() {
        let item = |id: &str| Item { id: id.into(), ..Default::default() };
        let mut st = State { queue: vec![item("yt1"), item("spotify:track:a"), item("spotify:track:b")], index: Some(0), dur: 200.0, ..Default::default() };
        assert!(!spotify_up_next(&st, 100.0), "too early");
        assert!(spotify_up_next(&st, 175.0));
        st.dur = 0.0;
        assert!(spotify_up_next(&st, 1.0), "unknown length: open now");
        st.repeat = Repeat::One;
        assert!(!spotify_up_next(&st, 1.0), "repeat one replays this song");
        st.repeat = Repeat::Off;
        st.index = Some(1);
        assert!(!spotify_up_next(&st, 1.0), "already in Spotify");
        st.index = Some(2);
        assert!(!spotify_up_next(&st, 1.0), "nothing after");
    }

    #[test]
    fn trim_keeps_list_start() {
        let item = |n: usize| Item { id: format!("v{n}"), ..Default::default() };
        let mut st = State { queue: (0..120).map(item).collect(), index: Some(100), base: 70, ..Default::default() };
        trim_played(&mut st);
        assert_eq!(st.index, Some(MAX_PLAYED));
        assert_eq!(st.queue[st.index.unwrap()].id, "v100");
        assert_eq!(st.queue[st.base].id, "v70");
        let mut st = State { queue: (0..120).map(item).collect(), index: Some(100), base: 10, ..Default::default() };
        trim_played(&mut st);
        assert_eq!(st.base, 0, "list start trimmed away clamps to the front");
    }
}
