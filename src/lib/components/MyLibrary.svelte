<script lang="ts">
  import { Heart } from "@lucide/svelte";
  import type { Item } from "$lib/api";
  import { cachedBrowse, nav, playItem } from "$lib/nav.svelte";
  import { ui, mac } from "$lib/ui.svelte";
  import { settings } from "$lib/settings.svelte";
  import Art from "./Art.svelte";
  import Glyph from "./Glyph.svelte";

  const LIKED: Item = {
    kind: "playlist",
    id: "VLLM",
    title: "Liked music",
    subtitle: "",
    artists: [],
    album: null,
    duration: null,
    thumb: null,
    playlistId: null,
  };

  /** Every playlist (Minimalist Home), not just two rows. */
  let { all = false }: { all?: boolean } = $props();
  // Settings → Library: in Spotify mode these are your Spotify playlists.
  const spotify = $derived(mac && settings.s.spotifyLibrary);

  let items = $state<Item[] | null>(null);
  let err = $state(false);
  let w = $state(900);

  $effect(() => {
    void ui.loggedIn;
    void ui.libraryRev;
    items = null;
    err = false;
    if (spotify) {
      cachedBrowse("spotify:library")
        .then((p) => (items = p.shelves.flatMap((s) => s.items)))
        .catch(() => ((err = true), (items = [])));
      return;
    }
    cachedBrowse("FEmusic_liked_playlists")
      .then((p) => {
        const seen = new Set<string>();
        const all = p.shelves
          .flatMap((s) => s.items)
          .filter((i) => (i.kind === "playlist" || i.kind === "album") && !seen.has(i.id) && !!seen.add(i.id));
        // Match by id first: the title is localized on non-English accounts.
        const liked =
          all.find((i) => i.id === "VLLM" || i.playlistId === "LM") ?? all.find((i) => /^liked (music|songs)$/i.test(i.title.trim()));
        const rest = all.filter((i) => i !== liked && i.id !== "VLLM");
        items = [liked ?? LIKED, ...rest];
      })
      .catch(() => {
        err = true;
        items = [LIKED];
      });
  });

  const cols = $derived(Math.max(1, Math.floor((w + 10) / 210)));
  const cap = $derived(cols * 2);
  const more = $derived(!all && (items?.length ?? 0) > cap);
  const shown = $derived(all ? (items ?? []) : (items ?? []).slice(0, more ? cap - 1 : cap));

  function menu(e: MouseEvent, item: Item) {
    e.preventDefault();
    if (item === LIKED) return;
    ui.menu = { x: e.clientX, y: e.clientY, item };
  }
</script>

<section class="lib" bind:clientWidth={w} aria-label="Your library">
  <div class="grid">
    {#if !items}
      {#each Array(Math.min(cap, 6)) as _}<div class="sk"></div>{/each}
    {:else}
      {#each shown as it (it.id)}
        <div class="tile" role="button" tabindex="0" onclick={() => nav.go({ name: "browse", id: it.id, hint: it })} onkeydown={(e) => e.key === "Enter" && nav.go({ name: "browse", id: it.id, hint: it })} oncontextmenu={(e) => menu(e, it)}>
          <div class="art">
            {#if it === LIKED}
              <div class="heart"><Heart size={18} fill="currentColor" /></div>
            {:else}
              <Art src={it.thumb} size={84} radius={6} />
            {/if}
            <button class="play" aria-label="Play {it.title}" onclick={(e) => (e.stopPropagation(), playItem(it).catch((x) => ui.notify(String(x))))}>
              <Glyph name="play" size={14} />
            </button>
          </div>
          <span class="nm ellipsis">{it.title}</span>
        </div>
      {/each}
      {#if more}
        <button class="tile all" onclick={() => nav.go({ name: "library", tab: "playlists" })}>All playlists</button>
      {/if}
    {/if}
  </div>
  {#if err}<p class="note">{spotify ? "Sign in to Spotify in Library to see your Spotify playlists here." : "Couldn't load all your playlists."}</p>{/if}
</section>

<style>
  .lib {
    content-visibility: auto;
    contain-intrinsic-size: auto 112px;
    margin-bottom: 28px;
    min-width: 0;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(200px, 1fr));
    gap: 8px 10px;
  }
  .tile,
  .sk {
    display: flex;
    align-items: center;
    gap: 12px;
    min-width: 0;
    height: 52px;
    padding: 0 12px 0 4px;
    border-radius: 10px;
    background: var(--surface);
    border: 1px solid var(--line);
  }
  .tile {
    font-size: 13.5px;
    font-weight: 560;
    text-align: left;
    outline: none;
  }
  .tile:hover {
    background: var(--surface-hover);
  }
  .tile:active {
    background: var(--surface-active);
  }
  .tile:focus-visible {
    box-shadow: 0 0 0 2px color-mix(in srgb, var(--accent) 70%, transparent);
  }
  .tile.all {
    padding-left: 16px;
    color: var(--text-2);
  }
  .sk {
    opacity: 0.6;
  }
  .art {
    position: relative;
    width: 42px;
    height: 42px;
    flex-shrink: 0;
  }
  .heart {
    width: 100%;
    height: 100%;
    display: grid;
    place-items: center;
    border-radius: 6px;
    background: color-mix(in srgb, var(--accent) 22%, transparent);
    color: var(--accent);
  }
  .play {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
    border-radius: 6px;
    background: rgba(0, 0, 0, 0.55);
    opacity: 0;
    transition: opacity 150ms ease-out;
  }
  .tile:hover .play,
  .play:focus-visible {
    opacity: 1;
  }
  .play:focus-visible {
    outline: 2px solid var(--accent);
  }
  .play:active {
    background: rgba(0, 0, 0, 0.7);
  }
  .nm {
    min-width: 0;
  }
  .note {
    margin: 8px 0 0;
    font-size: 12.5px;
    color: var(--text-3);
  }
</style>
