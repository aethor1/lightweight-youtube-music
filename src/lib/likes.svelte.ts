import { SvelteMap } from "svelte/reactivity";
import { api, type Item, type Rating } from "./api";
import { forgetBrowse } from "./nav.svelte";
import { player } from "./player.svelte";
import { ui } from "./ui.svelte";

/** YouTube Music likes and dislikes known this session: read from YouTube Music, or changed here. */
class Likes {
  private known = new SvelteMap<string, Rating>();

  /** Spotify-only songs live outside YouTube Music, so they can't be rated there. */
  can(it: Item | null | undefined): it is Item {
    return !!it && ui.loggedIn && (it.kind === "song" || it.kind === "video") && !it.id.startsWith("spotify:");
  }

  of(it: Item): Rating {
    return this.known.get(it.id) ?? it.rating ?? "INDIFFERENT";
  }

  /** The playing song: rows only carry a rating when there is one, so ask YouTube Music once. */
  async check(id: string) {
    if (this.known.has(id)) return;
    try {
      this.known.set(id, await api.rating(id));
    } catch {
      /* unknown: shows as unrated */
    }
  }

  async set(it: Item, r: Rating) {
    const was = this.of(it);
    if (was === r) return;
    this.known.set(it.id, r);
    try {
      await api.rate(it.id, r);
      forgetBrowse("VLLM");
      // No longer liked on the Liked music page: the row goes.
      if (was === "LIKE" && it.entry?.startsWith("LM|")) ui.removedEntry = it.entry;
      // As in YouTube Music, disliking the playing song skips it.
      if (r === "DISLIKE" && player.current?.id === it.id) player.next();
      ui.notify(r === "LIKE" ? "Added to Liked music" : r === "DISLIKE" ? "Disliked" : was === "LIKE" ? "Removed from Liked music" : "Dislike removed");
    } catch (e) {
      this.known.set(it.id, was);
      ui.notify(String(e));
    }
  }
}

export const likes = new Likes();
