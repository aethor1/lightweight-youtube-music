<script lang="ts">
  import { LogIn } from "@lucide/svelte";
  import { api, type Page } from "$lib/api";
  import { cachedBrowse, nav } from "$lib/nav.svelte";
  import { rise } from "$lib/spring";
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
  ];
  let tab = $state(initial);
  let page = $state<Page | null>(null);
  let err = $state("");
  const els: HTMLButtonElement[] = $state([]);
  const ti = $derived(Math.max(0, tabs.findIndex((t) => t.key === tab)));
  const bar = $derived(els[ti] ? { x: els[ti].offsetLeft, w: els[ti].offsetWidth } : { x: 0, w: 0 });

  $effect(() => {
    if (!ui.loggedIn) return;
    const t = tabs[ti];
    page = null;
    err = "";
    cachedBrowse(t.id, true)
      .then((p) => tab === t.key && (page = p))
      .catch((e) => (err = String(e)));
  });

  function pick(k: string) {
    tab = k;
    nav.replace({ name: "library", tab: k });
  }
</script>

<div class="lib">
  <h1 in:rise|global={{ y: 20, blur: 6 }}>Library</h1>
  {#if !ui.loggedIn}
    <div class="gate" in:rise|global={{ delay: 80 }}>
      <h2>Sign in to see your library</h2>
      <p>Your playlists, liked songs, albums and history from YouTube Music.</p>
      <button class="press" onclick={() => api.login().catch((e) => ui.notify(String(e)))}><LogIn size={16} /> Sign in with Google</button>
      <button class="alt" onclick={onPasteCookie}>Having trouble? Use a cookie instead</button>
    </div>
  {:else}
    <div class="tabs" in:rise|global={{ delay: 60 }}>
      {#each tabs as t, i}
        <button bind:this={els[i]} class:on={t.key === tab} onclick={() => pick(t.key)}>{t.label}</button>
      {/each}
      <div class="bar" style:transform="translateX({bar.x}px)" style:width="{bar.w}px"></div>
    </div>
    {#if err}
      <p class="err">{err}</p>
    {:else if !page}
      <Skeleton rows={1} />
    {:else}
      {#key tab}
        <div>
          {#each page.shelves as s, i (s.title + i)}
            <Shelf shelf={{ ...s, title: page.shelves.length > 1 ? s.title : "" }} wrap delay={i * 60} />
          {/each}
          {#if !page.shelves.length}<p class="err">Nothing here yet.</p>{/if}
        </div>
      {/key}
    {/if}
  {/if}
</div>

<style>
  h1 {
    margin: 0 0 24px;
    font-size: 40px;
    font-weight: 820;
    letter-spacing: -0.035em;
  }
  .tabs {
    position: relative;
    display: flex;
    gap: 4px;
    margin-bottom: 30px;
    border-bottom: 1px solid var(--line);
  }
  .tabs button {
    padding: 10px 14px 12px;
    font-size: 14px;
    font-weight: 600;
    color: var(--text-2);
    transition: color 0.2s;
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
      transform var(--spring-snappy-ms) var(--spring-snappy),
      width var(--spring-snappy-ms) var(--spring-snappy);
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
  .alt {
    margin-top: 14px;
    font-size: 12.5px;
    color: var(--text-3);
  }
  .alt:hover {
    color: var(--text-2);
  }
  .err {
    color: var(--text-2);
  }
</style>
