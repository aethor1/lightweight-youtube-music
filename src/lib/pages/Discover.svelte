<script lang="ts">
  import { api, type Page } from "$lib/api";
  import Shelf from "$lib/components/Shelf.svelte";
  import { settings } from "$lib/settings.svelte";
  import Home from "./Home.svelte";
  import Skeleton from "./Skeleton.svelte";

  let page = $state<Page | null>(null);
  let err = $state("");
  let serial = 0;

  async function load() {
    const s = ++serial;
    err = "";
    page = null;
    try {
      const p = await api.discover();
      if (s === serial) page = p;
    } catch (e) {
      if (s === serial) err = String(e);
    }
  }
  $effect(() => {
    load();
  });
</script>

<div class="discover">
  <h1>Discover</h1>
  {#if settings.s.minimalist}<Home part="recs" />{/if}
  {#if err}
    <div class="msg">
      <p>Couldn't load Discover.</p>
      <small>{err}</small>
      <button onclick={load}>Retry</button>
    </div>
  {:else if !page}
    <Skeleton rows={2} />
  {:else if !page.shelves.length}
    <p class="empty">Nothing to discover right now.</p>
  {:else}
    {#each page.shelves as s, i (s.title + i)}
      <Shelf shelf={s} />
    {/each}
  {/if}
</div>

<style>
  h1 {
    margin: 0 0 28px;
    font-size: 36px;
    font-weight: 800;
    letter-spacing: -0.03em;
  }
  .msg,
  .empty {
    color: var(--text-2);
  }
  .msg small {
    display: block;
    margin: 6px 0 16px;
    color: var(--text-3);
  }
  button {
    height: 36px;
    padding: 0 18px;
    border-radius: 99px;
    background: var(--text);
    color: #000;
    font-weight: 600;
  }
  button:hover {
    filter: brightness(0.9);
  }
  button:active {
    filter: brightness(0.8);
  }
  button:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }
</style>
