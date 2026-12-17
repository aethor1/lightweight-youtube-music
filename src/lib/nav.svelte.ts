import { api, type Item, type Page } from "./api";
import { player } from "./player.svelte";

export type Route =
  | { name: "home" }
  | { name: "discover" }
  | { name: "settings" }
  | { name: "search"; q?: string }
  | { name: "library"; tab?: string }
  | { name: "browse"; id: string; hint?: Item };

class Nav {
  stack = $state<Route[]>([{ name: "home" }]);
  idx = $state(0);
  route = $derived(this.stack[this.idx]);
  /** Bumps on every navigation; used as the {#key} for page transitions. */
  serial = $state(0);
  dir = $state<1 | -1>(1);

  go(r: Route) {
    const cur = this.route;
    if (JSON.stringify(cur) === JSON.stringify(r)) return;
    this.stack = [...this.stack.slice(0, this.idx + 1), r];
    this.idx = this.stack.length - 1;
    this.dir = 1;
    this.serial++;
  }
  /** Replace current route without adding history (search typing). */
  replace(r: Route) {
    this.stack[this.idx] = r;
  }
  back() {
    if (this.idx > 0) {
      this.idx--;
      this.dir = -1;
      this.serial++;
    }
  }
  forward() {
    if (this.idx < this.stack.length - 1) {
      this.idx++;
      this.dir = 1;
      this.serial++;
    }
  }
  get canBack() {
    return this.idx > 0;
  }
  get canForward() {
    return this.idx < this.stack.length - 1;
  }
}

export const nav = new Nav();

// Small page cache so back/forward is instant.
const pages = new Map<string, Page>();
export async function cachedBrowse(id: string, force = false): Promise<Page> {
  if (!force && pages.has(id)) return pages.get(id)!;
  const p = await api.browse(id);
  pages.set(id, p);
  return p;
}
/** After an edit: the next visit re-fetches this page. */
export function forgetBrowse(id: string) {
  pages.delete(id);
}
export function clearBrowseCache() {
  pages.clear();
}

/** All tracks of an album/playlist page (follows continuations). */
export async function loadTracks(it: { id: string }): Promise<Item[]> {
  const p = await cachedBrowse(it.id);
  const shelf = p.shelves.find((s) => s.layout === "list");
  if (!shelf) return [];
  let items = [...shelf.items];
  let tok = shelf.continuation;
  for (let n = 0; tok && n < 12; n++) {
    try {
      const m = await api.more(tok);
      const got = m.shelves.flatMap((s) => s.items);
      items = [...items, ...got];
      tok = got.length ? (m.shelves.find((s) => s.continuation)?.continuation ?? null) : null;
    } catch {
      break;
    }
  }
  return items.filter((x) => x.kind === "song" || x.kind === "video");
}

/** Default "click" behaviour for any item. */
export function open(it: Item, list?: Item[]) {
  if (it.kind === "song" || it.kind === "video") {
    if (list && list.length > 1) {
      const tracks = list.filter((x) => x.kind === "song" || x.kind === "video");
      api.play(tracks, Math.max(0, tracks.findIndex((x) => x.id === it.id)), false);
    } else api.play([it], 0, true);
    return;
  }
  nav.go({ name: "browse", id: it.id, hint: it });
}

/** Play button on a card: start playback without navigating. */
export async function playItem(it: Item, shuffle = false) {
  if (it.kind === "song" || it.kind === "video") return api.play([it], 0, true);
  if (it.playlistId) return api.playPlaylist(it.playlistId, shuffle);
  // Spotify imports have no YouTube Music playlist: load the page and play its tracks.
  if (it.kind === "playlist" && !it.id.startsWith("spotify:")) return api.playPlaylist(it.id, shuffle);
  // Albums/artists without a playlist id: load the page and play its tracks.
  const p = await cachedBrowse(it.id);
  const tracks = p.shelves.find((s) => s.layout === "list")?.items ?? [];
  if (tracks.length) {
    await api.play(tracks, 0, it.kind === "artist");
    if (shuffle) player.shuffle();
  }
}
