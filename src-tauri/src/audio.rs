//! Audio output thread. Owns the device + rodio player; talks via channels.
//! Sources arrive ready to play (decoders are built off this thread).

use rodio::{DeviceSinkBuilder, Source};
use std::{
    sync::mpsc::{self, RecvTimeoutError, Sender},
    time::Duration,
};
use tokio::sync::mpsc::UnboundedSender;

pub type Src = Box<dyn Source + Send>;

pub enum Cmd {
    Load { src: Src, token: u64, paused: bool },
    /// Swap in a source already seeked to `at` seconds (seek prepared off this thread).
    Replace { src: Src, token: u64, at: f64 },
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
            // rodio asks for a fixed ~50 ms buffer (2048 frames); macOS Bluetooth outputs (AirPods: 15..=960)
            // refuse it, so fall back to the device's own buffer size.
            let sink = DeviceSinkBuilder::open_default_sink().or_else(|e| {
                DeviceSinkBuilder::from_default_device()?.with_buffer_size(rodio::cpal::BufferSize::Default).open_stream().map_err(|_| e)
            });
            let mut device = match sink {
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
            // Replaced sources start their clock at 0; this adds back where they were seeked to.
            let mut offset = 0.0f64;
            loop {
                match rx.recv_timeout(Duration::from_millis(200)) {
                    Ok(Cmd::Replace { src, token: g, at }) => {
                        if g == token && loaded {
                            let paused = player.is_paused();
                            player.clear();
                            player.append(src);
                            if !paused {
                                player.play();
                            }
                            offset = at;
                        }
                    }
                    Ok(Cmd::Load { src, token: g, paused }) => {
                        player.clear();
                        offset = 0.0;
                        token = g;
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
                    Ok(Cmd::Play) => player.play(),
                    Ok(Cmd::Pause) => player.pause(),
                    Ok(Cmd::Seek(s)) => {
                        if player.try_seek(Duration::from_secs_f64(s.max(0.0))).is_ok() {
                            offset = 0.0;
                        }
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
                        let _ = evt.send(Evt::Pos { pos: offset + player.get_pos().as_secs_f64(), dur, playing: !player.is_paused() });
                    }
                }
            }
        })
        .expect("audio thread");
    tx
}
