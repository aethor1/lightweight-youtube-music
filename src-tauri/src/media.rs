//! OS media controls: Windows SMTC (media keys + the volume flyout card), macOS Now Playing.

use souvlaki::{MediaControlEvent, MediaControls, MediaMetadata, MediaPlayback, MediaPosition, PlatformConfig};
use std::{
    sync::mpsc::{self, Sender},
    time::Duration,
};

pub enum Upd {
    Meta { title: String, artist: String, album: String, cover: Option<String>, dur: f64 },
    Playback { playing: bool, pos: f64, stopped: bool },
}

pub enum Action {
    Play,
    Pause,
    Toggle,
    Next,
    Prev,
    Seek(f64),
}

pub fn spawn(hwnd: Option<usize>, on_action: impl Fn(Action) + Send + 'static) -> Option<Sender<Upd>> {
    let (tx, rx) = mpsc::channel::<Upd>();
    let (ready_tx, ready_rx) = mpsc::channel::<bool>();
    std::thread::Builder::new()
        .name("smtc".into())
        .spawn(move || {
            let cfg = PlatformConfig { display_name: "Music", dbus_name: "music_desktop", hwnd: hwnd.map(|h| h as *mut std::ffi::c_void) };
            let mut controls = match MediaControls::new(cfg) {
                Ok(c) => c,
                Err(_) => {
                    let _ = ready_tx.send(false);
                    return;
                }
            };
            let attached = controls
                .attach(move |e| match e {
                    MediaControlEvent::Play => on_action(Action::Play),
                    MediaControlEvent::Pause => on_action(Action::Pause),
                    MediaControlEvent::Toggle => on_action(Action::Toggle),
                    MediaControlEvent::Next => on_action(Action::Next),
                    MediaControlEvent::Previous => on_action(Action::Prev),
                    MediaControlEvent::SetPosition(MediaPosition(d)) => on_action(Action::Seek(d.as_secs_f64())),
                    _ => {}
                })
                .is_ok();
            let _ = ready_tx.send(attached);
            while let Ok(u) = rx.recv() {
                match u {
                    Upd::Meta { title, artist, album, cover, dur } => {
                        let _ = controls.set_metadata(MediaMetadata {
                            title: Some(&title),
                            artist: Some(&artist),
                            album: Some(&album),
                            cover_url: cover.as_deref(),
                            duration: (dur > 0.0).then(|| Duration::from_secs_f64(dur)),
                        });
                    }
                    Upd::Playback { playing, pos, stopped } => {
                        let progress = Some(MediaPosition(Duration::from_secs_f64(pos.max(0.0))));
                        let _ = controls.set_playback(if stopped {
                            MediaPlayback::Stopped
                        } else if playing {
                            MediaPlayback::Playing { progress }
                        } else {
                            MediaPlayback::Paused { progress }
                        });
                    }
                }
            }
        })
        .ok()?;
    ready_rx.recv_timeout(Duration::from_secs(5)).ok().filter(|ok| *ok).map(|_| tx)
}
