<script lang="ts">
  import { onMount, onDestroy, untrack } from "svelte";
  import { Search, X } from "@lucide/svelte";
  import { api, type Page, type Kind } from "$lib/api";
  import { nav } from "$lib/nav.svelte";
  import { ui } from "$lib/ui.svelte";
  import Shelf from "$lib/components/Shelf.svelte";
  import Card from "$lib/components/Card.svelte";
  import TrackRow from "$lib/components/TrackRow.svelte";

  let { q: initial = "" }: { q?: string } = $props();
  let q = $state(untrack(() => initial));
  let page = $state<Page | null>(null);
  let loading = $state(false);
  let err = $state("");
  let input: HTMLInputElement;
  let serial = 0;
  let timer: ReturnType<typeof setTimeout> | undefined;
  const filters = [
    { label: "All", kind: null },
    { label: "Songs", kind: "song" },
    { label: "Albums", kind: "album" },
    { label: "Artists", kind: "artist" },
    { label: "Playlists", kind: "playlist" },
    { label: "Videos", kind: "video" },
  ] as const;
  let filter = $state<Kind | null>(null);

  async function run(text: string) {
    const s = ++serial;
    err = "";
    ui.searchQ = text;
    if (!text.trim()) {
      page = null;
      loading = false;
      return;
    }
    loading = true;
    try {
      const p = await api.search(text.trim());
      if (s === serial) page = p;
    } catch (e) {
      if (s === serial) err = String(e);
    } finally {
      if (s === serial) loading = false;
    }
  }

  function submit() {
    clearTimeout(timer);
    nav.replace({ name: "search", q });
    void run(q);
  }

  function onInput() {
    serial++;
    err = "";
    ui.searchQ = q;
    loading = !!q.trim();
    if (!q.trim()) page = null;
    clearTimeout(timer);
    timer = setTimeout(submit, 200);
  }

  onMount(() => {
    input.focus();
    void run(q);
  });
  onDestroy(() => { clearTimeout(timer); serial++; });

  const top = $derived(page?.shelves.find((s) => s.layout === "top")?.items[0]);
  const songs = $derived.by(() => {
    const seen = new Set<string>();
    return (page?.shelves.flatMap((s) => s.items) ?? []).filter((it) => {
      if (it.kind !== "song" || seen.has(it.id)) return false;
      seen.add(it.id);
      return true;
    });
  });
  const leadSongs = $derived(songs.slice(0, 5));
  const rest = $derived.by(() => {
    const seen = new Set<string>();
    const shelves = page?.shelves ?? [];
    const ordered = filter ? [...shelves.filter((s) => s.layout !== "top"), ...shelves.filter((s) => s.layout === "top")] : shelves;
    return ordered.map((shelf) => {
      const items = shelf.items.filter((it) => {
        if (filter ? it.kind !== filter : (it.kind === top?.kind && it.id === top.id) || (it.kind === "song" && leadSongs.some((song) => song.id === it.id))) return false;
        const key = it.kind + ":" + it.id;
        if (seen.has(key)) return false;
        seen.add(key);
        return true;
      });
      const tracks = items.every((it) => it.kind === "song" || it.kind === "video");
      return { ...shelf, items, layout: tracks ? "list" as const : "grid" as const };
    }).filter((shelf) => shelf.items.length);
  });
</script>

<div class="search">
  <form class="field" onsubmit={(e) => { e.preventDefault(); submit(); }} role="search">
    <Search size={18} />
    <input bind:this={input} bind:value={q} oninput={onInput} aria-label="Search music" placeholder="Songs, albums, artists, playlists" spellcheck="false" />
    {#if loading}<span class="loading" role="status">Searching…</span>{/if}
    {#if q}
      <button class="clear" type="button" onclick={() => { q = ""; submit(); input.focus(); }} aria-label="Clear search"><X size={16} /></button>
    {/if}
  </form>
  <div class="filters" role="group" aria-label="Filter search results">
    {#each filters as chip}
      <button class:on={filter === chip.kind} aria-pressed={filter === chip.kind} onclick={() => (filter = chip.kind)}>{chip.label}</button>
    {/each}
  </div>

  {#if err}
    <p class="msg" role="alert">{err}</p>
  {:else if loading && !page}
    <p class="msg" role="status">Searching YouTube Music…</p>
  {:else if page}
    <div class="results" class:dim={loading} aria-busy={loading}>
      {#if !filter && (top || leadSongs.length)}
        <div class="lead" class:single={!top || !leadSongs.length}>
          {#if top}
            <section class="top-result" aria-label="Top result">
              <h2>Top result</h2>
              <div class="top-card"><Card item={top} /></div>
            </section>
          {/if}
          {#if leadSongs.length}
            <section class="songs" aria-label="Songs">
              <h2>Songs</h2>
              {#each leadSongs as item, i (item.id)}
                <TrackRow {item} list={songs} index={i} compact />
              {/each}
            </section>
          {/if}
        </div>
      {/if}
      {#each rest as shelf, i (shelf.title + i)}
        <Shelf {shelf} wrap />
      {/each}
      {#if !rest.length && (filter || (!top && !leadSongs.length))}
        <p class="msg">No {filter ? filters.find((chip) => chip.kind === filter)?.label.toLowerCase() : "results"} for "{q}".</p>
      {/if}
    </div>
  {:else}
    <p class="msg hint">Search YouTube Music's whole catalog.</p>
  {/if}
</div>

<style>
  .field { display: flex; align-items: center; gap: 10px; max-width: 640px; height: 44px; padding: 0 12px; border: 1px solid var(--line); border-radius: 10px; background: var(--surface); color: var(--text-2); }
  .field:hover { background: var(--surface-hover); }
  .field:focus-within { border-color: var(--accent); color: var(--text); }
  input { flex: 1; min-width: 0; height: 100%; background: none; border: 0; outline: none; font-size: 14px; font-weight: 500; color: var(--text); user-select: text; }
  input::placeholder { color: var(--text-3); }
  input:active { background: var(--surface); }
  input:focus-visible { outline: 1px solid var(--accent); outline-offset: -4px; border-radius: 6px; }
  .clear { width: 26px; height: 26px; flex-shrink: 0; border-radius: 50%; display: grid; place-items: center; }
  .filters { display: flex; flex-wrap: wrap; gap: 6px; margin: 12px 0 20px; }
  .filters button { height: 30px; padding: 0 13px; border: 1px solid var(--line); border-radius: 99px; background: var(--surface); color: var(--text-2); font-size: 12px; font-weight: 550; }
  .filters button.on { background: var(--text); color: var(--bg); }
  button { transition: transform 150ms ease-out; }
  button:hover { background: var(--surface-hover); }
  .filters button.on:hover { background: color-mix(in srgb, var(--text) 88%, var(--bg)); }
  button:active { transform: scale(0.96); background: var(--surface-active); }
  button:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }
  .lead { display: grid; grid-template-columns: minmax(240px, 0.85fr) minmax(0, 1.5fr); gap: 24px; margin-bottom: 22px; }
  .lead.single { grid-template-columns: minmax(0, 1fr); }
  .lead section { min-width: 0; }
  h2 { margin: 0 0 10px; font-size: 16px; font-weight: 650; letter-spacing: -0.015em; }
  .top-result { display: flex; flex-direction: column; }
  .top-card { flex: 1; min-width: 0; }
  .top-card :global(.card) { display: flex; align-items: center; gap: 16px; width: 100%; height: 100%; min-height: 160px; padding: 18px; margin: 0; background: var(--surface); border: 1px solid var(--line); border-radius: 12px; }
  .top-card :global(.card:hover) { background: var(--surface-hover); }
  .top-card :global(.card:active) { background: var(--surface-active); }
  .top-card :global(.artwrap) { width: 108px; flex-shrink: 0; }
  .top-card :global(.meta) { min-width: 0; padding: 0; }
  .top-card :global(.title) { font-size: 18px; font-weight: 700; }
  .top-card :global(.center) { text-align: left; }
  .search :global(.row) { height: 48px; gap: 10px; }
  .search :global(.row .lead), .search :global(.row .thumb) { width: 40px; height: 40px; }
  .search :global(.shelf) { margin-bottom: 22px; }
  .search :global(.shelf header) { margin-bottom: 10px; }
  .search :global(.shelf h2) { font-size: 16px; }
  .search :global(.grid.wrap) { grid-template-columns: repeat(auto-fill, minmax(132px, 1fr)); gap: 18px 16px; }
  .search :global(.card .meta) { padding-top: 7px; }
  .search .top-card :global(.meta) { padding-top: 0; }
  .search :global(.card .title) { font-size: 13px; }
  .search .top-card :global(.title) { font-size: 18px; }
  .search :global(.card .sub) { font-size: 12px; }
  .dim { opacity: 0.55; transition: opacity 180ms ease-out; }
  .msg, .loading { color: var(--text-2); font-size: 13px; }
  .loading { flex-shrink: 0; font-size: 11px; }
  .hint { color: var(--text-3); }
  @media (max-width: 1000px) {
    .lead { grid-template-columns: minmax(220px, 0.8fr) minmax(0, 1.2fr); gap: 18px; }
    .top-card :global(.card) { flex-direction: column; align-items: flex-start; justify-content: center; }
  }
</style>
