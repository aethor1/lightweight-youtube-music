//! Read-only "now playing + lyrics" endpoint for local widgets (dockbar):
//! `GET http://127.0.0.1:47831/now`. Bound to loopback only.

use crate::AppState;
use serde_json::json;
use std::{
    io::{Read, Write},
    net::TcpListener,
    time::Duration,
};
use tauri::{AppHandle, Manager};

pub const PORT: u16 = 47831;

pub fn spawn(app: AppHandle) {
    let Ok(listener) = TcpListener::bind(("127.0.0.1", PORT)) else { return };
    std::thread::Builder::new()
        .name("now-endpoint".into())
        .spawn(move || {
            for conn in listener.incoming().flatten() {
                let _ = conn.set_read_timeout(Some(Duration::from_millis(500)));
                let mut conn = conn;
                let mut req = [0u8; 1024];
                let n = conn.read(&mut req).unwrap_or(0);
                let line = String::from_utf8_lossy(&req[..n]);
                let (status, body) = if line.starts_with("GET /now ") { ("200 OK", body(&app)) } else { ("404 Not Found", "{}".into()) };
                let _ = write!(
                    conn,
                    "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
            }
        })
        .ok();
}

fn body(app: &AppHandle) -> String {
    let st = app.state::<AppState>();
    let Some((it, pos, dur, playing, at)) = st.ctl.now() else { return "null".into() };
    let lyrics = st.lyrics.lock().get(&it.id).cloned();
    if lyrics.is_none() {
        // Not fetched yet (e.g. lyrics view never opened): fetch in the background; the caller polls.
        let app = app.clone();
        let item = it.clone();
        tauri::async_runtime::spawn(async move {
            let st = app.state::<AppState>();
            if st.lyrics.lock().contains_key(&item.id) {
                return;
            }
            let l = crate::lyrics::fetch(&st.yt, &item).await;
            st.lyrics.lock().insert(item.id.clone(), l);
        });
    }
    json!({
        "id": it.id,
        "title": it.title,
        "artists": it.artists.iter().map(|a| a.name.as_str()).collect::<Vec<_>>().join(", "),
        "dur": dur,
        "pos": pos,
        "playing": playing,
        "at": at,
        "lyrics": lyrics,
    })
    .to_string()
}
