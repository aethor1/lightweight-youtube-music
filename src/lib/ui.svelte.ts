import type { Account, Item } from "./api";

export type Panel = "lyrics" | "queue";

class Ui {
  nowPlaying = $state(false);
  npTab = $state<Panel>("lyrics");
  queue = $state(false);
  mini = $state(false);
  account = $state<Account | null>(null);
  loggedIn = $state(false);
  toast = $state<{ id: number; text: string } | null>(null);
  menu = $state<{ x: number; y: number; item: Item } | null>(null);
  playlistDialog = $state<{ items: Item[] } | null>(null);
  /** Quick-search popup. `searchQ` seeds it (the Home search bar writes here). Enter → full search route. */
  searchOpen = $state(false);
  searchQ = $state("");
  /** Home's greeting has scrolled out of view: the titlebar search bar gets wider. */
  pastGreeting = $state(false);
  /** A playlist row just removed (its `entry`): the open page drops it. */
  removedEntry = $state<string | null>(null);
  /** Bumped after renaming or deleting a playlist: Library and Home re-read your playlists. */
  libraryRev = $state(0);
  /** A Settings section to scroll to once Settings shows (right-clicking the lyrics overlay button). */
  jumpTo = $state<string | null>(null);

  private tid = 0;
  notify(text: string) {
    const id = ++this.tid;
    this.toast = { id, text };
    setTimeout(() => {
      if (this.toast?.id === id) this.toast = null;
    }, 4200);
  }
}

export const ui = new Ui();
/** macOS: native traffic lights replace the custom window buttons; Cmd works wherever Ctrl does. */
export const mac = navigator.userAgent.includes("Mac");
