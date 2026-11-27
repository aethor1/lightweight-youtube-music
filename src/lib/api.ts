import { invoke } from "@tauri-apps/api/core";

export type Kind = "song" | "video" | "album" | "playlist" | "artist" | "unknown";

export interface Link {
  name: string;
  id: string | null;
}

export interface Item {
  kind: Kind;
  id: string;
  title: string;
  subtitle: string;
  artists: Link[];
  album: Link | null;
  duration: number | null;
  thumb: string | null;
  playlistId: string | null;
}

export interface Shelf {
  title: string;
  layout: "list" | "grid" | "top";
  items: Item[];
  continuation: string | null;
}

export interface Header {
  title: string;
  subtitle: string;
  secondSubtitle: string;
  description: string;
  thumb: string | null;
  artists: Link[];
}

export interface Page {
  header: Header | null;
  shelves: Shelf[];
  continuation: string | null;
}

export type Repeat = "off" | "all" | "one";

export interface Snapshot {
  queue: Item[];
  index: number | null;
  playing: boolean;
  loading: boolean;
  volume: number;
  repeat: Repeat;
  shuffle: boolean;
  error: string | null;
  dur: number;
}

export interface LyricLine {
  t: number;
  text: string;
}

export interface Lyrics {
  synced: LyricLine[] | null;
  plain: string | null;
  instrumental: boolean;
  source: string;
}

export interface Account {
  name: string;
  handle: string;
  photo: string | null;
}

export const api = {
  home: () => invoke<Page>("home"),
  search: (q: string) => invoke<Page>("search", { q }),
  browse: (id: string) => invoke<Page>("browse", { id }),
  more: (token: string) => invoke<Page>("more", { token }),
  lyrics: (item: Item) => invoke<Lyrics>("get_lyrics", { item }),
  palette: (url: string) => invoke<[number, number, number][]>("get_palette", { url }),
  account: () => invoke<Account | null>("account"),
  login: () => invoke<void>("login"),
  logout: () => invoke<void>("logout"),
  setCookie: (cookie: string) => invoke<boolean>("set_cookie", { cookie }),

  state: () => invoke<Snapshot>("player_state"),
  play: (items: Item[], index: number, radio = false) => invoke<void>("play", { items, index, radio }),
  playPlaylist: (id: string, shuffle = false) => invoke<void>("play_playlist", { id, shuffle }),
  toggle: () => invoke<void>("toggle"),
  next: () => invoke<void>("next"),
  prev: () => invoke<void>("prev"),
  seek: (s: number) => invoke<void>("seek", { s }),
  volume: (v: number) => invoke<void>("volume", { v }),
  jump: (i: number) => invoke<void>("jump", { i }),
  remove: (i: number) => invoke<void>("remove", { i }),
  move: (from: number, to: number) => invoke<void>("move_item", { from, to }),
  enqueue: (items: Item[], next: boolean) => invoke<void>("enqueue", { items, next }),
  setRepeat: (r: Repeat) => invoke<void>("set_repeat", { r }),
  shuffle: () => invoke<void>("shuffle"),
};

/** Request a specific square size from googleusercontent thumbnails. */
export function img(url: string | null | undefined, size = 226): string {
  if (!url) return "";
  if (url.includes("googleusercontent.com") || url.includes("ggpht.com")) {
    const i = url.lastIndexOf("=w");
    const base = i > 0 ? url.slice(0, i) : url.split("=")[0];
    return `${base}=w${size}-h${size}-l90-rj`;
  }
  return url;
}

export function fmtTime(s: number | null | undefined): string {
  if (s == null || !isFinite(s) || s < 0) return "0:00";
  s = Math.floor(s);
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  const sec = String(s % 60).padStart(2, "0");
  return h ? `${h}:${String(m).padStart(2, "0")}:${sec}` : `${m}:${sec}`;
}

export function artistNames(it: { artists: Link[] }): string {
  return it.artists.map((a) => a.name).join(", ");
}
