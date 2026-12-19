import { invoke } from "@tauri-apps/api/core";

/** "category" = mood/genre tile; its id is `browseId` or `browseId|params`, open with browse. */
export type Kind = "song" | "video" | "album" | "playlist" | "artist" | "category" | "unknown";

export interface Chip {
  title: string;
  params: string;
}

export interface Settings {
  globalHotkeys: boolean;
  inAppShortcuts: boolean;
  launchAtStartup: boolean;
  startMinimized: boolean;
  closeToTray: boolean;
  autoplayRadio: boolean;
  prewarmNext: boolean;
  accentFromArt: boolean;
  reduceMotion: boolean;
  showGreeting: boolean;
  nowEndpoint: boolean;
  spotifyLibrary: boolean;
  minimalist: boolean;
  lyricsOverlay: boolean;
  lyricsMatchSong: boolean;
  lyricsSize: number;
  lyricsFont: string;
  lyricsColor: string;
  lyricsStyle: string;
  lyricsEffect: string;
  lyricsPosition: string;
}

export interface Vibe {
  mood: "hype" | "dark" | "love" | "sad" | "party" | "happy" | "chill" | null;
  color: string | null;
  font: string | null;
  style: string | null;
  effect: string | null;
}

export interface DownloadEvt {
  id: string;
  state: "queued" | "downloading" | "done" | "failed" | "removed";
  error: string | null;
}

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
  /** A row of a playlist: "playlistId|setVideoId", what removing that row needs. */
  entry?: string | null;
  /** "LIKE" or "DISLIKE" when YouTube Music says so; null when not known. */
  rating?: Rating | null;
}

export type Rating = "LIKE" | "DISLIKE" | "INDIFFERENT";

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
  chips: Chip[];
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
  home: (params?: string) => invoke<Page>("home", { params: params ?? null }),
  discover: () => invoke<Page>("discover"),
  radio: (id: string) => invoke<Item[]>("radio", { id }),
  myPlaylists: () => invoke<Item[]>("my_playlists"),
  rate: (id: string, rating: Rating) => invoke<void>("rate", { id, rating }),
  trimMemory: () => invoke<void>("trim_memory"),
  rating: (id: string) => invoke<Rating>("rating", { id }),
  renamePlaylist: (playlistId: string, name: string) => invoke<void>("rename_playlist", { playlistId, name }),
  deletePlaylist: (playlistId: string) => invoke<void>("delete_playlist", { playlistId }),
  removeFromPlaylist: (entry: string, videoId: string) => invoke<void>("remove_from_playlist", { entry, videoId }),
  createPlaylist: (title: string, videoIds: string[]) => invoke<string>("create_playlist", { title, videoIds }),
  addToPlaylist: (playlistId: string, videoIds: string[]) => invoke<void>("add_to_playlist", { playlistId, videoIds }),
  /** Resolve a song's stream ahead of time (hover). Fire-and-forget. */
  prewarm: (id: string) => invoke<void>("prewarm", { id }),
  /** Load more up-next (radio) when scrolling down the queue. */
  queueMore: () => invoke<void>("queue_more"),
  /** Save for offline; progress via the "download" event (DownloadEvt). */
  download: (items: Item[]) => invoke<void>("download", { items }),
  downloads: () => invoke<Item[]>("downloads"),
  removeDownload: (id: string) => invoke<void>("remove_download", { id }),
  downloadsSize: () => invoke<number>("downloads_size"),
  removeAllDownloads: () => invoke<void>("remove_all_downloads"),
  clearCache: () => invoke<void>("clear_cache"),
  getSettings: () => invoke<Settings>("get_settings"),
  setSettings: (s: Settings) => invoke<void>("set_settings", { s }),
  search: (q: string) => invoke<Page>("search", { q }),
  browse: (id: string) => invoke<Page>("browse", { id }),
  more: (token: string) => invoke<Page>("more", { token }),
  lyrics: (item: Item) => invoke<Lyrics>("get_lyrics", { item }),
  songVibe: () => invoke<Vibe | null>("song_vibe"),
  lyricFonts: () => invoke<string[]>("lyric_fonts"),
  palette: (url: string) => invoke<[number, number, number][]>("get_palette", { url }),
  account: () => invoke<Account | null>("account"),
  login: () => invoke<void>("login"),
  spotifyLogin: () => invoke<void>("spotify_login"),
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
