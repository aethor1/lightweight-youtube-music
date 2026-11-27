//! User-requested offline downloads: `<app_local_data_dir>/downloads/{id}.m4a` + downloads.json.

use crate::{
    models::{DownloadEvt, Item},
    resolver::Resolver,
};
use anyhow::{anyhow, Result};
use parking_lot::Mutex;
use std::{collections::HashSet, path::PathBuf, sync::Arc, time::Duration};
use tauri::{AppHandle, Emitter};

pub struct Downloads {
    app: AppHandle,
    res: Arc<Resolver>,
    dir: PathBuf,
    index: PathBuf,
    items: Mutex<Vec<Item>>,
    busy: Mutex<HashSet<String>>,
    sem: Arc<tokio::sync::Semaphore>,
}

fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

impl Downloads {
    pub fn new(app: AppHandle, res: Arc<Resolver>, data_dir: &PathBuf) -> Arc<Self> {
        let dir = data_dir.join("downloads");
        let index = data_dir.join("downloads.json");
        let items: Vec<Item> = std::fs::read_to_string(&index).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
        let items = items.into_iter().filter(|i| valid_id(&i.id) && dir.join(format!("{}.m4a", i.id)).exists()).collect();
        Arc::new(Self { app, res, dir, index, items: Mutex::new(items), busy: Mutex::new(HashSet::new()), sem: Arc::new(tokio::sync::Semaphore::new(2)) })
    }

    /// The local file for `id`, if it was downloaded.
    pub fn path(&self, id: &str) -> Option<PathBuf> {
        if !valid_id(id) || !self.items.lock().iter().any(|i| i.id == id) {
            return None;
        }
        let p = self.dir.join(format!("{id}.m4a"));
        p.exists().then_some(p)
    }

    pub fn list(&self) -> Vec<Item> {
        self.items.lock().clone()
    }

    fn emit(&self, id: &str, state: &str, error: Option<String>) {
        let _ = self.app.emit("download", DownloadEvt { id: id.to_string(), state: state.to_string(), error });
    }

    fn save(&self) {
        let s = serde_json::to_string(&*self.items.lock()).unwrap_or_else(|_| "[]".into());
        let _ = std::fs::write(&self.index, s);
    }

    pub fn start(self: &Arc<Self>, items: Vec<Item>) {
        for it in items.into_iter().filter(|i| i.kind.playable() && valid_id(&i.id)) {
            if self.path(&it.id).is_some() || !self.busy.lock().insert(it.id.clone()) {
                continue;
            }
            self.emit(&it.id, "queued", None);
            let me = self.clone();
            tauri::async_runtime::spawn(async move {
                let _p = me.sem.clone().acquire_owned().await;
                me.emit(&it.id, "downloading", None);
                match me.fetch(&it.id).await {
                    Ok(()) => {
                        {
                            let mut items = me.items.lock();
                            items.retain(|i| i.id != it.id);
                            items.push(it.clone());
                        }
                        me.save();
                        me.emit(&it.id, "done", None);
                    }
                    Err(e) => me.emit(&it.id, "failed", Some(e.to_string())),
                }
                me.busy.lock().remove(&it.id);
            });
        }
    }

    async fn fetch(&self, id: &str) -> Result<()> {
        std::fs::create_dir_all(&self.dir)?;
        let mut c = tokio::process::Command::new(&self.res.ytdlp);
        #[cfg(windows)]
        c.creation_flags(0x0800_0000);
        c.kill_on_drop(true)
            .arg("--js-runtimes")
            .arg(format!("deno:{}", self.res.deno.display()))
            .args(["-f", "140/bestaudio[ext=m4a]", "--no-playlist", "--no-progress", "--quiet", "--no-warnings", "--no-mtime", "-o"])
            .arg(self.dir.join("%(id)s.%(ext)s"))
            .arg(format!("https://music.youtube.com/watch?v={id}"));
        let res = tokio::time::timeout(Duration::from_secs(600), c.output()).await.map_err(|_| anyhow!("download timed out"))??;
        if !res.status.success() {
            let err = String::from_utf8_lossy(&res.stderr);
            let line = err.lines().rev().find(|l| l.contains("ERROR")).unwrap_or(err.trim());
            return Err(anyhow!("{}", line.trim_start_matches("ERROR: ").chars().take(200).collect::<String>()));
        }
        if !self.dir.join(format!("{id}.m4a")).exists() {
            return Err(anyhow!("download finished but no m4a was produced"));
        }
        Ok(())
    }

    pub fn remove(&self, id: &str) {
        if !valid_id(id) {
            return;
        }
        let _ = std::fs::remove_file(self.dir.join(format!("{id}.m4a")));
        self.items.lock().retain(|i| i.id != id);
        self.save();
        self.emit(id, "removed", None);
    }
}
