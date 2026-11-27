import { listen } from "@tauri-apps/api/event";
import { SvelteMap } from "svelte/reactivity";
import { api, type DownloadEvt, type Item } from "./api";
import { loadTracks } from "./nav.svelte";
import { ui } from "./ui.svelte";

class Downloads {
  items = $state<Item[]>([]);
  /** Live per-id state from "download" events. */
  st = new SvelteMap<string, DownloadEvt["state"]>();
  loaded = $state(false);
  private ids = $derived(new Set(this.items.map((i) => i.id)));

  has(id: string) {
    return this.ids.has(id);
  }
  /** queued / downloading */
  busy(id: string) {
    const s = this.st.get(id);
    return s === "queued" || s === "downloading";
  }

  async refresh() {
    try {
      this.items = await api.downloads();
    } catch {
      /* backend not ready */
    } finally {
      this.loaded = true;
    }
  }

  init() {
    this.refresh();
    listen<DownloadEvt>("download", (e) => {
      const { id, state, error } = e.payload;
      this.st.set(id, state);
      if (state === "failed") ui.notify(`Download failed${error ? `: ${error}` : ""}`);
      if (state === "done" || state === "removed") this.refresh();
      if (state === "removed") this.st.delete(id);
    }).catch(() => {});
  }

  async add(items: Item[]) {
    const tracks = items.filter((i) => (i.kind === "song" || i.kind === "video") && !this.has(i.id));
    if (!tracks.length) return;
    for (const t of tracks) this.st.set(t.id, "queued");
    try {
      await api.download(tracks);
    } catch (e) {
      for (const t of tracks) this.st.delete(t.id);
      throw e;
    }
  }

  /** Every track of an album/playlist. */
  async addAll(it: { id: string }) {
    const items = await loadTracks(it);
    if (!items.length) return ui.notify("No songs to download");
    await this.add(items);
    ui.notify(`Downloading ${items.length} songs`);
  }

  async remove(id: string) {
    await api.removeDownload(id);
    this.items = this.items.filter((i) => i.id !== id);
    this.st.delete(id);
  }
}

export const downloads = new Downloads();
try {
  downloads.init();
} catch {
  /* not in tauri */
}
