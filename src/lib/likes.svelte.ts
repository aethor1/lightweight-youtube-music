import { SvelteMap } from "svelte/reactivity";
import { api, type Item } from "./api";
import { forgetBrowse } from "./nav.svelte";
import { ui } from "./ui.svelte";

/** YouTube Music likes known this session: read from YouTube Music, or changed here. */
class Likes {
  private known = new SvelteMap<string, boolean>();

  /** Spotify-only songs live outside YouTube Music, so they can't be liked there. */
  can(it: Item | null | undefined): it is Item {
    return !!it && ui.loggedIn && (it.kind === "song" || it.kind === "video") && !it.id.startsWith("spotify:");
  }

  of(it: Item) {
    return this.known.get(it.id) ?? it.liked ?? false;
  }

  /** The playing song: rows only say "liked" for sure, so ask YouTube Music once. */
  async check(id: string) {
    if (this.known.has(id)) return;
    try {
      this.known.set(id, await api.liked(id));
    } catch {
      /* unknown: shows as not liked */
    }
  }

  async toggle(it: Item) {
    const on = !this.of(it);
    this.known.set(it.id, on);
    try {
      await api.like(it.id, on);
      forgetBrowse("VLLM");
      // Unliking on the Liked music page takes the row away.
      if (!on && it.entry?.startsWith("LM|")) ui.removedEntry = it.entry;
      ui.notify(on ? "Added to Liked music" : "Removed from Liked music");
    } catch (e) {
      this.known.set(it.id, !on);
      ui.notify(String(e));
    }
  }
}

export const likes = new Likes();
