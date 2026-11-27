//! Audio output thread. Owns the device + rodio player; talks via channels.

use rodio::{DeviceSinkBuilder, Source};
use std::{
    fs::File,
    path::PathBuf,
    sync::mpsc::{self, RecvTimeoutError, Sender},
    time::Duration,
};
use tokio::sync::mpsc::UnboundedSender;

pub enum Cmd {
    Load { path: PathBuf, token: u64, paused: bool },
    Play,
    Pause,
    Seek(f64),
    Volume(f32),
    Stop,
}

pub enum Evt {
    Pos { pos: f64, dur: f64, playing: bool },
    Loaded { token: u64, dur: f64 },
    Ended { token: u64 },
    Failed { token: u64, msg: String },
}

pub fn spawn(evt: UnboundedSender<Evt>) -> Sender<Cmd> {
    let (tx, rx) = mpsc::channel::<Cmd>();
    std::thread::Builder::new()
        .name("audio".into())
        .spawn(move || {
            let mut device = match DeviceSinkBuilder::open_default_sink() {
                Ok(d) => d,
                Err(e) => {
                    let _ = evt.send(Evt::Failed { token: 0, msg: format!("no audio device: {e}") });
                    return;
                }
            };
            device.log_on_drop(false);
            let player = rodio::Player::connect_new(device.mixer());
            let mut token = 0u64;
            let mut loaded = false;
            let mut dur = 0.0f64;
            loop {
                match rx.recv_timeout(Duration::from_millis(200)) {
                    Ok(Cmd::Load { path, token: g, paused }) => {
                        player.clear();
                        loaded = false;
                        token = g;
                        let src = File::open(&path).map_err(|e| e.to_string()).and_then(|f| rodio::Decoder::try_from(f).map_err(|e| e.to_string()));
                        match src {
                            Ok(src) => {
                                dur = src.total_duration().map(|d| d.as_secs_f64()).unwrap_or(0.0);
                                player.append(src);
                                if paused {
                                    player.pause()
                                } else {
                                    player.play()
                                }
                                loaded = true;
                                let _ = evt.send(Evt::Loaded { token, dur });
                            }
                            Err(msg) => {
                                // A corrupt cache file would fail forever; drop it.
                                let _ = std::fs::remove_file(&path);
                                let _ = evt.send(Evt::Failed { token, msg });
                            }
                        }
                    }
                    Ok(Cmd::Play) => player.play(),
                    Ok(Cmd::Pause) => player.pause(),
                    Ok(Cmd::Seek(s)) => {
                        let _ = player.try_seek(Duration::from_secs_f64(s.max(0.0)));
                    }
                    Ok(Cmd::Volume(v)) => player.set_volume(v * v), // perceptual curve
                    Ok(Cmd::Stop) => {
                        player.clear();
                        loaded = false;
                    }
                    Err(RecvTimeoutError::Timeout) => {}
                    Err(RecvTimeoutError::Disconnected) => break,
                }
                if loaded {
                    if player.empty() {
                        loaded = false;
                        let _ = evt.send(Evt::Ended { token });
                    } else {
                        let _ = evt.send(Evt::Pos { pos: player.get_pos().as_secs_f64(), dur, playing: !player.is_paused() });
                    }
                }
            }
        })
        .expect("audio thread");
    tx
}
