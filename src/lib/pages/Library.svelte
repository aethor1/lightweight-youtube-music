<script lang="ts">
  import { untrack } from "svelte";
  import { LogIn } from "@lucide/svelte";
  import { api, type Page, type Shelf as S } from "$lib/api";
  import { downloads } from "$lib/downloads.svelte";
  import { cachedBrowse, nav } from "$lib/nav.svelte";
  import { ui } from "$lib/ui.svelte";
  import Shelf from "$lib/components/Shelf.svelte";
  import Skeleton from "./Skeleton.svelte";

  let { tab: initial = "playlists", onPasteCookie }: { tab?: string; onPasteCookie: () => void } = $props();

  const tabs = [
    { key: "playlists", label: "Playlists", id: "FEmusic_liked_playlists" },
    { key: "liked", label: "Liked songs", id: "VLLM" },
    { key: "songs", label: "Songs", id: "FEmusic_liked_videos" },
    { key: "albums", label: "Albums", id: "FEmusic_liked_albums" },
    { key: "artists", label: "Artists", id: "FEmusic_library_corpus_track_artists" },
    { key: "history", label: "History", id: "FEmusic_history" },
    { key: "downloads", label: "Downloads", id: "" },
  ];
  let tab = $state(untrack(() => initial));
  let page = $state<Page | null>(null);
  let err = $state("");
  // Bumped by Retry: re-picking the same tab doesn't change `tab`, so the effect wouldn't re-run.
  let reload = $state(0);
  const els: HTMLButtonElement[] = $state([]);
  const ti = $derived(Math.max(0, tabs.findIndex((t) => t.key === tab)));
  const bar = $derived(els[ti] ? { x: els[ti].offsetLeft, w: els[ti].offsetWidth } : { x: 0, w: 0 });

  $effect(() => {
    if (!ui.loggedIn) return;
    void reload;
    const t = tabs[ti];
    page = null;
    err = "";
    if (!t.id) return;
    cachedBrowse(t.id, true)
      .then((p) => tab === t.key && (page = p))
      .catch((e) => (err = String(e)));
  });

  const dlShelf = $derived<S>({ title: "", layout: "list", items: downloads.items, continuation: null });
  function playDownloads() {
    if (downloads.items.length) api.play(downloads.items, 0, false).catch((e) => ui.notify(String(e)));
  }

  function pick(k: string) {
    tab = k;
    nav.replace({ name: "library", tab: k });
  }
</script>

<div class="lib">
  <h1>Library</h1>
  {#if !ui.loggedIn}
    <div class="gate">
      <h2>Sign in to see your library</h2>
      <p>Your playlists, liked songs, albums and history from YouTube Music.</p>
      <button onclick={() => api.login().catch((e) => ui.notify(String(e)))}><LogIn size={16} /> Sign in with Google</button>
      <button class="alt" onclick={onPasteCookie}>Having trouble? Use a cookie instead</button>
    </div>
    {#if downloads.items.length}
      <div class="dl-out">{@render downloadsView()}</div>
    {/if}
  {:else}
    <div class="tabs">
      {#each tabs as t, i}
        <button bind:this={els[i]} class:on={t.key === tab} onclick={() => pick(t.key)}>{t.label}</button>
      {/each}
      <div class="bar" style:transform="translateX({bar.x}px)" style:width="{bar.w}px"></div>
    </div>
    {#if tab === "downloads"}
      {@render downloadsView()}
    {:else if err}
      <p class="err">{err}</p>
      <button class="retry" onclick={() => reload++}>Retry</button>
    {:else if !page}
      <Skeleton rows={1} />
    {:else}
      {#key tab}
        <div>
          {#each page.shelves as s, i (s.title + i)}
            <Shelf shelf={{ ...s, title: page.shelves.length > 1 ? s.title : "" }} wrap />
          {/each}
          {#if !page.shelves.length}<p class="err">Nothing here yet.</p>{/if}
        </div>
      {/key}
    {/if}
  {/if}
</div>

{#snippet downloadsView()}
  {#if !downloads.loaded}
    <Skeleton rows={1} />
  {:else if !downloads.items.length}
    <p class="err">Nothing downloaded yet. Right-click a song and choose Download to keep it offline.</p>
  {:else}
    <div class="dl-head">
      <h2>Downloads</h2>
      <button class="pill" onclick={playDownloads}>Play all</button>
    </div>
    <Shelf shelf={dlShelf} wrap />
  {/if}
{/snippet}

<style>
  h1 {
    margin: 0 0 24px;
    font-size: 36px;
    font-weight: 800;
    letter-spacing: -0.03em;
  }
  .tabs {
    position: relative;
    display: flex;
    gap: 4px;
    margin-bottom: 30px;
    border-bottom: 1px solid var(--line);
  }
  .tabs button {
    min-height: 40px;
    padding: 8px 14px 12px;
    font-size: 14px;
    font-weight: 600;
    color: var(--text-2);
    transition: color 0.15s ease-out;
  }
  .tabs button:active {
    color: var(--text-2);
  }
  .tabs button:hover,
  .tabs button.on {
    color: var(--text);
  }
  .bar {
    position: absolute;
    left: 0;
    bottom: -1px;
    height: 2px;
    border-radius: 2px;
    background: var(--accent);
    transition:
      transform 0.2s ease-out,
      width 0.2s ease-out;
  }
  .gate {
    max-width: 440px;
    padding: 34px;
    border-radius: 22px;
    background: var(--surface);
    border: 1px solid var(--line);
  }
  .gate h2 {
    margin: 0 0 8px;
    font-size: 22px;
  }
  .gate p {
    margin: 0 0 22px;
    color: var(--text-2);
    font-size: 14px;
    line-height: 1.5;
  }
  .gate button:first-of-type {
    display: flex;
    align-items: center;
    gap: 8px;
    height: 44px;
    padding: 0 22px;
    border-radius: 99px;
    background: var(--text);
    color: #0b0b0e;
    font-weight: 650;
  }
  .gate button:first-of-type:hover {
    filter: brightness(0.92);
  }
  .gate button:first-of-type:active {
    filter: brightness(0.82);
  }
  .alt {
    min-height: 36px;
    margin-top: 6px;
    font-size: 12.5px;
    color: var(--text-3);
  }
  .alt:hover {
    color: var(--text-2);
  }
  .err {
    color: var(--text-2);
  }
  .retry,
  .pill {
    height: 36px;
    padding: 0 16px;
    border-radius: 99px;
    border: 1px solid rgba(255, 255, 255, 0.12);
    font-size: 13px;
    font-weight: 600;
    transition: background 0.15s ease-out;
  }
  .retry:hover,
  .pill:hover {
    background: var(--surface-hover);
  }
  .retry:active,
  .pill:active {
    background: var(--surface-active);
  }
  .retry:focus-visible,
  .pill:focus-visible,
  .tabs button:focus-visible,
  .gate button:focus-visible,
  .alt:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }
  .dl-head {
    display: flex;
    align-items: center;
    gap: 12px;
    margin-bottom: 10px;
  }
  .dl-head h2 {
    margin: 0;
    font-size: 18px;
    font-weight: 650;
  }
  .dl-out {
    margin-top: 36px;
  }
</style>
