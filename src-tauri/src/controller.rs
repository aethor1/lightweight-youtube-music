//! Playback controller: queue, repeat/shuffle, autoplay radio, and glue between
//! the resolver, the audio thread, the UI and the OS media controls.

use crate::{audio, media, models::Item, resolver::Resolver, yt::Yt};
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::sync::{mpsc::Sender, Arc, OnceLock};
use tauri::{AppHandle, Emitter};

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
    token: u64,
    playing: bool,
    loading: bool,
    volume: f32,
    repeat: Repeat,
    error: Option<String>,
    pos: f64,
    dur: f64,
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
    resolver: Arc<Resolver>,
    audio: Sender<audio::Cmd>,
    st: Mutex<State>,
    pub media: OnceLock<Sender<media::Upd>>,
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
    pub fn new(app: AppHandle, yt: Arc<Yt>, resolver: Arc<Resolver>) -> Arc<Self> {
        let (etx, mut erx) = tokio::sync::mpsc::unbounded_channel();
        let audio = audio::spawn(etx);
        let ctl = Arc::new(Self {
            app,
            yt,
            resolver,
            audio,
            st: Mutex::new(State { volume: 0.8, ..Default::default() }),
            media: OnceLock::new(),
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
            let Some(item) = st.index.and_then(|i| st.queue.get(i).cloned()) else { return };
            st.token += 1;
            st.loading = true;
            st.error = None;
            st.playing = !paused;
            st.pos = 0.0;
            st.dur = item.duration.unwrap_or(0) as f64;
            (st.token, item)
        };
        let _ = self.audio.send(audio::Cmd::Stop);
        self.emit();
        self.push_media_meta();
        let me = self.clone();
        tauri::async_runtime::spawn(async move {
            let res = me.resolver.get(&item.id).await;
            let mut st = me.st.lock();
            if st.token != token {
                return;
            }
            match res {
                Ok(path) => {
                    let paused = !st.playing;
                    drop(st);
                    let _ = me.audio.send(audio::Cmd::Load { path, token, paused });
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

    fn prefetch_next(self: &Arc<Self>) {
        let next = {
            let st = self.st.lock();
            st.index.and_then(|i| st.queue.get(i + 1)).map(|i| i.id.clone())
        };
        if let Some(id) = next {
            let r = self.resolver.clone();
            tauri::async_runtime::spawn(async move {
                let _ = r.get(&id).await;
            });
        }
    }

    fn on_audio(self: &Arc<Self>, e: audio::Evt) {
        match e {
            audio::Evt::Pos { pos, dur, playing } => {
                let mut st = self.st.lock();
                if st.loading {
                    return;
                }
                st.pos = pos;
                if dur > 0.0 {
                    st.dur = dur;
                }
                let d = st.dur;
                drop(st);
                let _ = self.app.emit("pos", Pos { pos, dur: d, playing });
            }
            audio::Evt::Loaded { token, dur } => {
                {
                    let mut st = self.st.lock();
                    if st.token != token {
                        return;
                    }
                    st.loading = false;
                    if dur > 0.0 {
                        st.dur = dur;
                    }
                }
                self.emit();
                self.prefetch_next();
            }
            audio::Evt::Ended { token } => {
                if self.st.lock().token == token {
                    self.advance(true);
                }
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
            st.queue = items;
            st.unshuffled = None;
            st.index = Some(index);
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

    fn extend_with_radio(self: &Arc<Self>, seed: String, then_advance: bool) {
        let me = self.clone();
        tauri::async_runtime::spawn(async move {
            let Ok(radio) = me.yt.radio(&seed).await else {
                if then_advance {
                    me.stop_at_end();
                }
                return;
            };
            let added = {
                let mut st = me.st.lock();
                let before = st.queue.len();
                for it in radio {
                    if !st.queue.iter().any(|q| q.id == it.id) {
                        st.queue.push(it);
                    }
                }
                st.queue.len() > before
            };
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
            st.index = Some(0);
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
        // Finished playback (or failed): toggling restarts the current track.
        if !st.playing && !st.loading && (st.error.is_some() || (st.dur > 0.0 && st.pos <= 0.0)) {
            drop(st);
            self.load(false);
            return;
        }
        st.playing = !st.playing;
        let cmd = if st.playing { audio::Cmd::Play } else { audio::Cmd::Pause };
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
        self.st.lock().pos = s;
        let _ = self.audio.send(audio::Cmd::Seek(s));
        self.push_media_state();
    }

    pub fn set_volume(&self, v: f32) {
        let v = v.clamp(0.0, 1.0);
        self.st.lock().volume = v;
        let _ = self.audio.send(audio::Cmd::Volume(v));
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
        match cur {
            Some(c) if i < c => st.index = Some(c - 1),
            Some(c) if i == c => {
                if st.queue.is_empty() {
                    st.index = None;
                    drop(st);
                    let _ = self.audio.send(audio::Cmd::Stop);
                    self.emit();
                    return;
                }
                st.index = Some(c.min(st.queue.len() - 1));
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
            st.unshuffled = Some(st.queue.clone());
            let cur = st.queue.remove(c);
            let mut rest = std::mem::take(&mut st.queue);
            for i in (1..rest.len()).rev() {
                let j = (rand_u64() % (i as u64 + 1)) as usize;
                rest.swap(i, j);
            }
            rest.insert(0, cur);
            st.queue = rest;
            st.index = Some(0);
        }
        drop(st);
        self.emit();
        self.prefetch_next();
    }
}
