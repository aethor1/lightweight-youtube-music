<script lang="ts">
  import { Search, X } from "@lucide/svelte";
  import { api, type Page } from "$lib/api";
  import { nav } from "$lib/nav.svelte";
  import { rise } from "$lib/spring";
  import Shelf from "$lib/components/Shelf.svelte";
  import Skeleton from "./Skeleton.svelte";

  let { q: initial = "" }: { q?: string } = $props();
  let q = $state(initial);
  let page = $state<Page | null>(null);
  let loading = $state(false);
  let err = $state("");
  let input = $state<HTMLInputElement>();
  let serial = 0;
  let timer: ReturnType<typeof setTimeout> | undefined;

  async function run(text: string) {
    const s = ++serial;
    if (!text.trim()) {
      page = null;
      loading = false;
      return;
    }
    loading = true;
    err = "";
    try {
      const p = await api.search(text.trim());
      if (s === serial) page = p;
    } catch (e) {
      if (s === serial) err = String(e);
    } finally {
      if (s === serial) loading = false;
    }
  }

  function onInput() {
    clearTimeout(timer);
    timer = setTimeout(() => {
      nav.replace({ name: "search", q });
      run(q);
    }, 320);
  }

  $effect(() => {
    input?.focus();
    if (initial) run(initial);
  });

  const top = $derived(page?.shelves.find((s) => s.layout === "top"));
  const songs = $derived(page?.shelves.find((s) => s.title === "Songs"));
  const rest = $derived(page?.shelves.filter((s) => s !== top && s !== songs) ?? []);
</script>

<div class="search">
  <div class="field" in:rise|global={{ y: 14 }}>
    <Search size={20} />
    <input
      bind:this={input}
      bind:value={q}
      oninput={onInput}
      onkeydown={(e) => e.key === "Enter" && (clearTimeout(timer), run(q))}
      placeholder="Songs, albums, artists, playlists"
      spellcheck="false"
    />
    {#if loading}<span class="spin"></span>{/if}
    {#if q}
      <button class="clear press" onclick={() => ((q = ""), (page = null), input?.focus())} aria-label="Clear"><X size={16} /></button>
    {/if}
  </div>

  {#if err}
    <p class="msg">{err}</p>
  {:else if loading && !page}
    <Skeleton />
  {:else if page}
    {#key page}
      <div class:dim={loading}>
        {#if top || songs}
          <div class="lead">
            {#if top}<Shelf shelf={top} />{/if}
            {#if songs && !top}<Shelf shelf={songs} wrap />{/if}
          </div>
          {#if songs && top}<Shelf shelf={songs} delay={60} wrap />{/if}
        {/if}
        {#each rest as s, i (s.title)}
          <Shelf shelf={s} delay={100 + i * 50} />
        {/each}
        {#if !page.shelves.length}<p class="msg">No results for "{q}"</p>{/if}
      </div>
    {/key}
  {:else}
    <p class="msg hint" in:rise|global={{ delay: 80 }}>Search YouTube Music's whole catalog.</p>
  {/if}
</div>

<style>
  .field {
    display: flex;
    align-items: center;
    gap: 12px;
    max-width: 640px;
    height: 54px;
    padding: 0 18px;
    margin-bottom: 34px;
    border-radius: 16px;
    background: var(--surface);
    border: 1px solid var(--line);
    color: var(--text-2);
    transition:
      background 0.2s,
      border-color 0.2s,
      box-shadow 0.3s;
  }
  .field:focus-within {
    background: var(--surface-hover);
    border-color: color-mix(in srgb, var(--accent) 60%, transparent);
    box-shadow: 0 0 0 4px color-mix(in srgb, var(--accent) 14%, transparent);
    color: var(--text);
  }
  input {
    flex: 1;
    min-width: 0;
    background: none;
    border: 0;
    outline: none;
    font-size: 17px;
    font-weight: 500;
    color: var(--text);
    user-select: text;
  }
  input::placeholder {
    color: var(--text-3);
  }
  .clear {
    width: 26px;
    height: 26px;
    border-radius: 50%;
    display: grid;
    place-items: center;
    background: var(--surface-active);
  }
  .spin {
    width: 16px;
    height: 16px;
    border-radius: 50%;
    border: 2px solid rgba(255, 255, 255, 0.15);
    border-top-color: var(--accent);
    animation: s 0.8s linear infinite;
  }
  @keyframes s {
    to {
      transform: rotate(360deg);
    }
  }
  .dim {
    opacity: 0.55;
    transition: opacity 0.2s;
  }
  .msg {
    color: var(--text-2);
  }
  .hint {
    font-size: 15px;
    color: var(--text-3);
  }
</style>
