//! Resolves a videoId to googlevideo URLs for itag 140 (AAC/m4a). No audio touches disk.
//!
//! Every direct-URL InnerTube client now needs a GVS PO token for the full file; without one,
//! googlevideo serves only the first ~1 MiB of an ANDROID_VR URL and 403s past it. So we keep
//! two URLs for the same file:
//!  - head: InnerTube `player` as ANDROID_VR (~0.2s). Good for bytes [0, HEAD_LIMIT), ~65s of audio.
//!  - full: `yt-dlp -g` (TV client + deno for JS challenges, ~5s). Good for the whole file. When YouTube
//!    asks this connection to "confirm you're not a bot", yt-dlp runs with the signed-in session instead.

use crate::yt::Yt;
use anyhow::{anyhow, bail, Result};
use parking_lot::Mutex;
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use std::env::consts::EXE_SUFFIX as EXE;
use tokio::process::Command;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
/// googlevideo serves token-less ANDROID_VR URLs only below this offset.
pub const HEAD_LIMIT: u64 = 1 << 20;
/// Treat URLs as expired this long before their `expire=`.
const MARGIN_S: u64 = 10 * 60;

const VR_VER: &str = "1.65.10";
const VR_UA: &str = "com.google.android.apps.youtube.vr.oculus/1.65.10 (Linux; U; Android 12L; eureka-user Build/SQ3A.220605.009.A1) gzip";

#[derive(Clone, Debug)]
pub struct Src {
    pub url: String,
    pub clen: u64,
    /// Last-modified stamp of the file; two URLs are the same bytes only if clen and lmt match.
    pub lmt: String,
    /// Seconds, from the URL's `dur=` (0 if absent).
    pub dur: f64,
    expire: u64,
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn param<'a>(url: &'a str, key: &str) -> Option<&'a str> {
    url.split(['?', '&']).find_map(|p| p.strip_prefix(key)?.strip_prefix('='))
}

impl Src {
    pub fn from_url(url: String, clen: Option<u64>) -> Option<Self> {
        let clen = clen.or_else(|| param(&url, "clen")?.parse().ok())?;
        let expire = param(&url, "expire").and_then(|e| e.parse::<u64>().ok()).unwrap_or(now() + 3600);
        Some(Self {
            lmt: param(&url, "lmt").unwrap_or_default().to_string(),
            dur: param(&url, "dur").and_then(|d| d.parse().ok()).unwrap_or(0.0),
            expire: expire.saturating_sub(MARGIN_S),
            clen,
            url,
        })
    }

    pub fn fresh(&self) -> bool {
        now() < self.expire
    }

    pub fn same_file(&self, o: &Src) -> bool {
        self.clen == o.clen && self.lmt == o.lmt
    }
}

pub fn cmd(path: &PathBuf) -> Command {
    let mut c = Command::new(path);
    #[cfg(windows)]
    c.creation_flags(CREATE_NO_WINDOW);
    c.kill_on_drop(true);
    c
}

/// yt-dlp's last ERROR line, short enough for the UI.
pub fn ytdlp_err(stderr: &[u8]) -> String {
    let err = String::from_utf8_lossy(stderr);
    let line = err.lines().rev().find(|l| l.contains("ERROR")).unwrap_or(err.trim());
    line.trim_start_matches("ERROR: ").chars().take(200).collect()
}

pub struct Resolver {
    yt: Arc<Yt>,
    ytdlp: PathBuf,
    deno: PathBuf,
    heads: Mutex<HashMap<String, Src>>,
    fulls: Mutex<HashMap<String, Src>>,
    locks: Mutex<HashMap<String, Arc<tokio::sync::Mutex<()>>>>,
    /// yt-dlp + deno is heavy; never run more than two at once.
    full_sem: tokio::sync::Semaphore,
    /// Where yt-dlp's cookie file goes for the moment it runs signed in.
    data_dir: PathBuf,
    /// YouTube has asked signed-out yt-dlp to sign in: go straight to the session from now on.
    needs_session: AtomicBool,
}

/// A Cookie header as a Netscape cookies.txt, the format yt-dlp reads.
fn netscape(cookie: &str) -> String {
    let mut out = String::from("# Netscape HTTP Cookie File\n");
    for (k, v) in cookie.split(';').filter_map(|p| p.trim().split_once('=')) {
        out += &format!(".youtube.com\tTRUE\t/\tTRUE\t2147483647\t{k}\t{v}\n");
    }
    out
}

/// The signed-in session's cookies in a file only this user can read, deleted when dropped.
struct CookieFile(PathBuf);

impl CookieFile {
    fn write(path: PathBuf, cookie: &str) -> Result<Self> {
        let mut o = std::fs::OpenOptions::new();
        o.write(true).create(true).truncate(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
        std::io::Write::write_all(&mut o.open(&path)?, netscape(cookie).as_bytes())?;
        Ok(Self(path))
    }
}

impl Drop for CookieFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

impl Resolver {
    pub fn new(yt: Arc<Yt>, bin_dir: PathBuf, data_dir: PathBuf) -> Self {
        // yt-dlp needs to live somewhere writable so it can self-update.
        let bundled = bin_dir.join(format!("yt-dlp{EXE}"));
        let local_bin = data_dir.join("bin");
        let _ = std::fs::create_dir_all(&local_bin);
        let ytdlp = local_bin.join(format!("yt-dlp{EXE}"));
        if !ytdlp.exists() && bundled.exists() {
            let _ = std::fs::copy(&bundled, &ytdlp);
        }
        let ytdlp = if ytdlp.exists() { ytdlp } else { bundled };
        Self {
            yt,
            ytdlp,
            deno: bin_dir.join(format!("deno{EXE}")),
            heads: Mutex::new(HashMap::new()),
            fulls: Mutex::new(HashMap::new()),
            locks: Mutex::new(HashMap::new()),
            full_sem: tokio::sync::Semaphore::new(2),
            data_dir,
            needs_session: AtomicBool::new(false),
        }
    }

    pub fn http(&self) -> &reqwest::Client {
        self.yt.http()
    }

    fn lock_for(&self, key: String) -> Arc<tokio::sync::Mutex<()>> {
        let mut m = self.locks.lock();
        if m.len() > 64 {
            m.retain(|_, l| Arc::strong_count(l) > 1);
        }
        m.entry(key).or_default().clone()
    }

    fn cached(map: &Mutex<HashMap<String, Src>>, id: &str) -> Option<Src> {
        map.lock().get(id).filter(|s| s.fresh()).cloned()
    }

    fn store(map: &Mutex<HashMap<String, Src>>, id: &str, s: &Src) {
        let mut m = map.lock();
        m.retain(|_, v| v.fresh());
        m.insert(id.to_string(), s.clone());
    }

    /// Fast URL valid for the first HEAD_LIMIT bytes (cached, deduped).
    pub async fn head(&self, id: &str) -> Result<Src> {
        if let Some(s) = Self::cached(&self.heads, id) {
            return Ok(s);
        }
        let l = self.lock_for(format!("h{id}"));
        let _g = l.lock().await;
        if let Some(s) = Self::cached(&self.heads, id) {
            return Ok(s);
        }
        let s = self.innertube(id).await?;
        Self::store(&self.heads, id, &s);
        Ok(s)
    }

    /// URL valid for the whole file (cached, deduped). Slow on a miss (~5s).
    pub async fn full(&self, id: &str) -> Result<Src> {
        if let Some(s) = Self::cached(&self.fulls, id) {
            return Ok(s);
        }
        let l = self.lock_for(format!("f{id}"));
        let _g = l.lock().await;
        if let Some(s) = Self::cached(&self.fulls, id) {
            return Ok(s);
        }
        let s = self.ytdlp_url(id).await?;
        Self::store(&self.fulls, id, &s);
        Ok(s)
    }

    async fn visitor(&self) -> Option<String> {
        let get = || self.yt.context()["client"]["visitorData"].as_str().map(str::to_string);
        if let Some(v) = get() {
            return Some(v);
        }
        let _ = self.yt.post("visitor_id", json!({}), "").await;
        get()
    }

    async fn innertube(&self, id: &str) -> Result<Src> {
        let vd = self.visitor().await.ok_or_else(|| anyhow!("no visitor id"))?;
        let body = json!({
            "context": { "client": {
                "clientName": "ANDROID_VR", "clientVersion": VR_VER, "deviceMake": "Oculus", "deviceModel": "Quest 3",
                "androidSdkVersion": 32, "userAgent": VR_UA, "osName": "Android", "osVersion": "12L",
                "hl": "en", "gl": "US", "visitorData": vd,
            }},
            "videoId": id, "contentCheckOk": true, "racyCheckOk": true,
        });
        let req = self
            .http()
            .post("https://www.youtube.com/youtubei/v1/player?prettyPrint=false")
            .header("User-Agent", VR_UA)
            .header("X-YouTube-Client-Name", "28")
            .header("X-YouTube-Client-Version", VR_VER)
            .header("X-Goog-Visitor-Id", &vd)
            .json(&body)
            .send();
        let v: Value = tokio::time::timeout(Duration::from_secs(10), req).await.map_err(|_| anyhow!("player timed out"))??.json().await?;
        let status = v.pointer("/playabilityStatus/status").and_then(Value::as_str).unwrap_or("");
        if status != "OK" {
            let reason = v.pointer("/playabilityStatus/reason").and_then(Value::as_str).unwrap_or(status);
            bail!("{reason}");
        }
        let f = v
            .pointer("/streamingData/adaptiveFormats")
            .and_then(Value::as_array)
            .and_then(|a| a.iter().find(|f| f["itag"] == 140 && f["url"].is_string()))
            .ok_or_else(|| anyhow!("no m4a stream"))?;
        let clen = f["contentLength"].as_str().and_then(|s| s.parse().ok());
        Src::from_url(f["url"].as_str().unwrap().to_string(), clen).ok_or_else(|| anyhow!("no content length"))
    }

    /// yt-dlp with deno wired up for YouTube's JS challenges.
    pub fn ytdlp_cmd(&self) -> Command {
        let mut c = cmd(&self.ytdlp);
        c.arg("--js-runtimes").arg(format!("deno:{}", self.deno.display()));
        c
    }

    async fn ytdlp_url(&self, id: &str) -> Result<Src> {
        let _p = self.full_sem.acquire().await?;
        let signed_in = || async {
            let cookie = self.yt.cookie().ok_or_else(|| anyhow!("YouTube wants you signed in to play this. Sign in from the account menu."))?;
            let file = CookieFile::write(self.data_dir.join(format!("yt-dlp-cookies-{id}.txt")), &cookie)?;
            self.ytdlp_g(id, Some(&file.0)).await
        };
        let url = if self.needs_session.load(Ordering::Relaxed) {
            signed_in().await?
        } else {
            match self.ytdlp_g(id, None).await {
                Err(e) if e.to_string().contains("not a bot") && self.yt.logged_in() => {
                    self.needs_session.store(true, Ordering::Relaxed);
                    signed_in().await?
                }
                r => r?,
            }
        };
        let clen = match param(&url, "clen").and_then(|c| c.parse().ok()) {
            Some(c) => c,
            None => self.probe_len(&url).await?,
        };
        Src::from_url(url, Some(clen)).ok_or_else(|| anyhow!("no content length"))
    }

    /// `yt-dlp -g` for the m4a stream, signed in with `cookies` if given.
    async fn ytdlp_g(&self, id: &str, cookies: Option<&Path>) -> Result<String> {
        let mut c = self.ytdlp_cmd();
        if let Some(f) = cookies {
            c.arg("--cookies").arg(f);
        }
        c.args(["-g", "-f", "140/bestaudio[ext=m4a]", "--no-playlist", "--no-warnings"])
            .arg(format!("https://music.youtube.com/watch?v={id}"));
        let res = tokio::time::timeout(Duration::from_secs(60), c.output()).await.map_err(|_| anyhow!("timed out resolving audio"))??;
        if !res.status.success() {
            bail!("{}", ytdlp_err(&res.stderr));
        }
        let out = String::from_utf8_lossy(&res.stdout);
        Ok(out.lines().find(|l| l.starts_with("http")).ok_or_else(|| anyhow!("no audio url"))?.trim().to_string())
    }

    /// Content length via a 1-byte range request (`Content-Range: bytes 0-0/N`).
    async fn probe_len(&self, url: &str) -> Result<u64> {
        let r = self.http().get(url).header("Range", "bytes=0-0").send().await?;
        r.headers()
            .get("content-range")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.rsplit('/').next()?.parse().ok())
            .ok_or_else(|| anyhow!("unknown content length"))
    }

    /// Background: keep yt-dlp current.
    pub async fn maintain(&self) {
        let _ = cmd(&self.ytdlp).arg("-U").output().await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cookie_header_as_cookies_txt() {
        let t = netscape("SAPISID=abc/def; PREF=f6=40000000&tz=Europe.London; bad");
        assert_eq!(t.lines().collect::<Vec<_>>(), [
            "# Netscape HTTP Cookie File",
            ".youtube.com\tTRUE\t/\tTRUE\t2147483647\tSAPISID\tabc/def",
            ".youtube.com\tTRUE\t/\tTRUE\t2147483647\tPREF\tf6=40000000&tz=Europe.London",
        ]);
    }

    #[test]
    fn parses_url_params() {
        let u = format!("https://x.googlevideo.com/videoplayback?expire={}&itag=140&clen=5983881&dur=369.626&lmt=179&c=X", now() + 3600);
        let s = Src::from_url(u, None).unwrap();
        assert_eq!(s.clen, 5983881);
        assert_eq!(s.lmt, "179");
        assert!((s.dur - 369.626).abs() < 1e-6);
        assert!(s.fresh());
        let old = Src::from_url(format!("https://x/v?expire={}&clen=1", now() + 60), None).unwrap();
        assert!(!old.fresh(), "inside the safety margin counts as expired");
        assert!(Src::from_url("https://x/v?expire=1".into(), None).is_none());
    }
}
