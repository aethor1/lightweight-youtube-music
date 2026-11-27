//! Gets a playable local file for a videoId using the bundled yt-dlp (+ deno for
//! YouTube's JS challenges). Files are cached so replays are instant.

use anyhow::{anyhow, Result};
use parking_lot::Mutex;
use std::{collections::HashMap, path::PathBuf, sync::Arc, time::Duration};
use tokio::process::Command;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const CACHE_LIMIT: u64 = 1_500 * 1024 * 1024;

pub struct Resolver {
    ytdlp: PathBuf,
    deno: PathBuf,
    cache: PathBuf,
    locks: Mutex<HashMap<String, Arc<tokio::sync::Mutex<()>>>>,
}

fn cmd(path: &PathBuf) -> Command {
    let mut c = Command::new(path);
    #[cfg(windows)]
    c.creation_flags(CREATE_NO_WINDOW);
    c.kill_on_drop(true);
    c
}

impl Resolver {
    pub fn new(bin_dir: PathBuf, data_dir: PathBuf, cache: PathBuf) -> Self {
        let _ = std::fs::create_dir_all(&cache);
        // yt-dlp needs to live somewhere writable so it can self-update.
        let bundled = bin_dir.join("yt-dlp.exe");
        let local_bin = data_dir.join("bin");
        let _ = std::fs::create_dir_all(&local_bin);
        let ytdlp = local_bin.join("yt-dlp.exe");
        if !ytdlp.exists() && bundled.exists() {
            let _ = std::fs::copy(&bundled, &ytdlp);
        }
        let ytdlp = if ytdlp.exists() { ytdlp } else { bundled };
        Self { ytdlp, deno: bin_dir.join("deno.exe"), cache, locks: Mutex::new(HashMap::new()) }
    }

    pub fn cached(&self, id: &str) -> Option<PathBuf> {
        let p = self.cache.join(format!("{id}.m4a"));
        p.exists().then_some(p)
    }

    pub async fn get(&self, id: &str) -> Result<PathBuf> {
        if let Some(p) = self.cached(id) {
            return Ok(p);
        }
        let lock = self.locks.lock().entry(id.to_string()).or_default().clone();
        let _g = lock.lock().await;
        if let Some(p) = self.cached(id) {
            return Ok(p);
        }
        let out = self.cache.join("%(id)s.%(ext)s");
        let mut c = cmd(&self.ytdlp);
        c.arg("--js-runtimes")
            .arg(format!("deno:{}", self.deno.display()))
            .args(["-f", "140/bestaudio[ext=m4a]", "--no-playlist", "--no-progress", "--quiet", "--no-warnings", "--no-mtime"])
            .args(["--print", "after_move:filepath", "-o"])
            .arg(&out)
            .arg(format!("https://music.youtube.com/watch?v={id}"));
        let res = tokio::time::timeout(Duration::from_secs(90), c.output())
            .await
            .map_err(|_| anyhow!("timed out fetching audio"))??;
        if !res.status.success() {
            let err = String::from_utf8_lossy(&res.stderr);
            let line = err.lines().rev().find(|l| l.contains("ERROR")).unwrap_or(err.trim());
            return Err(anyhow!("{}", line.trim_start_matches("ERROR: ").chars().take(200).collect::<String>()));
        }
        self.cached(id).ok_or_else(|| anyhow!("download finished but no audio file was produced"))
    }

    /// Background: keep yt-dlp current and the cache under its size limit.
    pub async fn maintain(&self) {
        let _ = cmd(&self.ytdlp).arg("-U").output().await;
        let Ok(rd) = std::fs::read_dir(&self.cache) else { return };
        let mut files: Vec<_> = rd
            .filter_map(|e| e.ok())
            .filter_map(|e| {
                let m = e.metadata().ok()?;
                Some((e.path(), m.len(), m.modified().ok()?))
            })
            .collect();
        let mut total: u64 = files.iter().map(|f| f.1).sum();
        files.sort_by_key(|f| f.2);
        for (p, len, _) in files {
            if total <= CACHE_LIMIT {
                break;
            }
            if std::fs::remove_file(&p).is_ok() {
                total -= len;
            }
        }
    }
}
