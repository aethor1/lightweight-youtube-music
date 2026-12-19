//! Minimal InnerTube (YouTube Music internal API) client.

use crate::{models::*, parse};
use anyhow::{anyhow, Context, Result};
use parking_lot::RwLock;
use serde_json::{json, Value};
use sha1::{Digest, Sha1};

const ORIGIN: &str = "https://music.youtube.com";
const UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36 Edg/131.0.0.0";

#[derive(Clone)]
struct Auth {
    cookie: String,
    sapisid: String,
}

pub struct Yt {
    http: reqwest::Client,
    auth: RwLock<Option<Auth>>,
    visitor: RwLock<Option<String>>,
}

pub fn sapisid_from(cookie: &str) -> Option<String> {
    let mut fallback = None;
    for part in cookie.split(';') {
        let (k, v) = part.trim().split_once('=')?;
        match k {
            "SAPISID" => return Some(v.to_string()),
            "__Secure-3PAPISID" => fallback = Some(v.to_string()),
            _ => {}
        }
    }
    fallback
}

pub fn browse_body(id: &str, params: Option<&str>) -> Value {
    let mut b = json!({ "browseId": id });
    if let Some(p) = params.filter(|p| !p.is_empty()) {
        b["params"] = json!(p);
    }
    b
}

impl Yt {
    pub fn new() -> Self {
        Self {
            http: reqwest::Client::builder().user_agent(UA).gzip(true).build().expect("http client"),
            auth: RwLock::new(None),
            visitor: RwLock::new(None),
        }
    }

    pub fn http(&self) -> &reqwest::Client {
        &self.http
    }

    /// Returns false if the cookie has no SAPISID (i.e. not logged in).
    pub fn set_cookie(&self, cookie: Option<String>) -> bool {
        let auth = cookie.and_then(|c| sapisid_from(&c).map(|s| Auth { cookie: c, sapisid: s }));
        *self.visitor.write() = None;
        let ok = auth.is_some();
        *self.auth.write() = auth;
        ok
    }

    pub fn logged_in(&self) -> bool {
        self.auth.read().is_some()
    }

    /// The signed-in session's cookies, as a Cookie header.
    pub fn cookie(&self) -> Option<String> {
        self.auth.read().as_ref().map(|a| a.cookie.clone())
    }

    pub fn context(&self) -> Value {
        let ver = format!("1.{}.01.00", chrono::Utc::now().format("%Y%m%d"));
        let mut c = json!({ "client": { "clientName": "WEB_REMIX", "clientVersion": ver, "hl": "en", "gl": "US" }, "user": {} });
        // Continuations (e.g. more home shelves) are tied to a visitor id.
        if let Some(v) = self.visitor.read().clone() {
            c["client"]["visitorData"] = json!(v);
        }
        c
    }

    pub async fn post(&self, endpoint: &str, mut body: Value, query: &str) -> Result<Value> {
        body["context"] = self.context();
        let url = format!("{ORIGIN}/youtubei/v1/{endpoint}?prettyPrint=false{query}");
        let mut req = self
            .http
            .post(url)
            .header("Origin", ORIGIN)
            .header("X-Origin", ORIGIN)
            .header("Referer", format!("{ORIGIN}/"))
            .json(&body);
        if let Some(a) = self.auth.read().clone() {
            let ts = chrono::Utc::now().timestamp();
            let hash = hex::encode(Sha1::digest(format!("{ts} {} {ORIGIN}", a.sapisid)));
            req = req
                .header("Cookie", a.cookie)
                .header("Authorization", format!("SAPISIDHASH {ts}_{hash}"))
                .header("X-Goog-AuthUser", "0");
        }
        let res = req.send().await.context("network error")?;
        let status = res.status();
        let v: Value = res.json().await.context("bad response")?;
        if !status.is_success() {
            let msg = v.pointer("/error/message").and_then(Value::as_str).unwrap_or("request failed");
            return Err(anyhow!("YouTube Music: {msg} ({status})"));
        }
        if self.visitor.read().is_none() {
            if let Some(vd) = v.pointer("/responseContext/visitorData").and_then(Value::as_str) {
                *self.visitor.write() = Some(vd.to_string());
            }
        }
        Ok(v)
    }

    pub async fn search(&self, q: &str) -> Result<Page> {
        let v = self.post("search", json!({ "query": q }), "").await?;
        Ok(parse::page(&v))
    }

    /// Search filtered to songs (the "Songs" chip); its rows carry lengths, the unfiltered page's often don't.
    pub async fn search_songs(&self, q: &str) -> Result<Page> {
        let v = self.post("search", json!({ "query": q, "params": "EgWKAQIIAWoSEAUQCRADEAQQDhAQEAoQFRAR" }), "").await?;
        Ok(parse::page(&v))
    }

    /// `id` may be `"browseId|params"` (Kind::Category tiles).
    pub async fn browse(&self, id: &str) -> Result<Page> {
        let (id, params) = match id.split_once('|') {
            Some((i, p)) => (i, Some(p)),
            None => (id, None),
        };
        self.browse_with(id, params).await
    }

    pub async fn browse_with(&self, id: &str, params: Option<&str>) -> Result<Page> {
        let v = self.post("browse", browse_body(id, params), "").await?;
        Ok(parse::page(&v))
    }

    pub async fn more(&self, token: &str) -> Result<Page> {
        let v = if let Some(t) = token.strip_prefix("old:") {
            let t = urlencoding::encode(t);
            self.post("browse", json!({}), &format!("&ctoken={t}&continuation={t}&type=next")).await?
        } else {
            let t = token.strip_prefix("new:").unwrap_or(token);
            self.post("browse", json!({ "continuation": t }), "").await?
        };
        Ok(parse::page(&v))
    }

    async fn next_raw(&self, video_id: Option<&str>, playlist_id: Option<&str>) -> Result<Value> {
        let mut body = json!({ "isAudioOnly": true, "enablePersistentPlaylistPanel": true, "tunerSettingValue": "AUTOMIX_SETTING_NORMAL" });
        if let Some(v) = video_id {
            body["videoId"] = json!(v);
        }
        if let Some(p) = playlist_id {
            body["playlistId"] = json!(p);
        }
        self.post("next", body, "").await
    }

    /// Radio ("up next") queue seeded by a track. First item is the seed itself.
    pub async fn radio(&self, video_id: &str) -> Result<Vec<Item>> {
        let v = self.next_raw(Some(video_id), Some(&format!("RDAMVM{video_id}"))).await?;
        Ok(parse::queue(&v))
    }

    /// Full track list for an album/playlist, ready to play.
    pub async fn playlist_queue(&self, playlist_id: &str) -> Result<Vec<Item>> {
        let pid = playlist_id.strip_prefix("VL").unwrap_or(playlist_id);
        let v = self.next_raw(None, Some(pid)).await?;
        Ok(parse::queue(&v))
    }

    pub async fn static_lyrics(&self, video_id: &str) -> Result<Option<String>> {
        let v = self.next_raw(Some(video_id), None).await?;
        let Some(id) = parse::lyrics_browse_id(&v) else { return Ok(None) };
        let l = self.post("browse", json!({ "browseId": id }), "").await?;
        Ok(parse::static_lyrics(&l))
    }

    pub async fn account(&self) -> Result<Option<Account>> {
        if !self.logged_in() {
            return Ok(None);
        }
        let v = self.post("account/account_menu", json!({}), "").await?;
        Ok(parse::account(&v))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn browse_body_params() {
        assert_eq!(browse_body("FEmusic_home", None), json!({ "browseId": "FEmusic_home" }));
        assert_eq!(browse_body("X", Some("abc")), json!({ "browseId": "X", "params": "abc" }));
        assert_eq!(browse_body("X", Some("")), json!({ "browseId": "X" }));
    }
}
