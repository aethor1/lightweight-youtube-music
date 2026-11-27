<script lang="ts" module>
  import type { Page } from "$lib/api";
  const TTL = 10 * 60_000;
  // Module-level so it survives navigating away and back; cleared when sign-in state changes.
  const cache = new Map<string, { at: number; page: Page }>();
  let cacheFor: boolean | null = null;
</script>

<script lang="ts">
  import { untrack } from "svelte";
  import { api, type Chip, type Shelf as S } from "$lib/api";
  import { ui } from "$lib/ui.svelte";
  import Chips from "$lib/components/Chips.svelte";
  import MyLibrary from "$lib/components/MyLibrary.svelte";
  import QuickPicks from "$lib/components/QuickPicks.svelte";
  import Shelf from "$lib/components/Shelf.svelte";
  import Skeleton from "./Skeleton.svelte";

  const MOODS = ["energize", "relax", "feel good", "commute", "focus", "romance", "sad"];

  let page = $state<Page | null>(null);
  let shelves = $state<S[]>([]);
  let chips = $state<Chip[]>([]);
  let active = $state<string | null>(null);
  let err = $state("");
  let swapping = $state(false);
  let more = $state<string | null>(null);
  let loadingMore = false;
  let sentinel = $state<HTMLDivElement>();
  let serial = 0;

  const hour = new Date().getHours();
  const greet = hour < 5 ? "Late night" : hour < 12 ? "Good morning" : hour < 18 ? "Good afternoon" : "Good evening";

  const moods = $derived(
    MOODS.map((m) => chips.find((c) => c.title.trim().toLowerCase() === m)).filter((c): c is Chip => !!c),
  );
  const qpShelf = $derived(shelves.find((s) => /^quick picks$/i.test(s.title.trim())) ?? shelves.find((s) => s.layout === "list"));
  const rest = $derived(shelves.filter((s) => s !== qpShelf));

  async function load(params: string | null = null) {
    const s = ++serial;
    err = "";
    const key = params ?? "";
    const hit = cache.get(key);
    try {
      let p: Page;
      if (hit && Date.now() - hit.at < TTL) p = hit.page;
      else {
        swapping = !!page;
        p = await api.home(params ?? undefined);
        cache.set(key, { at: Date.now(), page: p });
      }
      if (s !== serial) return;
      page = p;
      shelves = p.shelves;
      more = p.continuation;
      if (!params && p.chips.length) chips = p.chips;
      else if (!chips.length && p.chips.length) chips = p.chips;
    } catch (e) {
      if (s !== serial) return;
      if (params) {
        active = null;
        ui.notify("Couldn't load that mood");
      } else err = String(e);
    } finally {
      if (s === serial) swapping = false;
    }
  }

  function pick(c: Chip) {
    active = active === c.params ? null : c.params;
    load(active);
  }

  $effect(() => {
    const li = ui.loggedIn;
    if (cacheFor !== li) {
      cache.clear();
      cacheFor = li;
    }
    active = null;
    page = null;
    chips = [];
    untrack(() => load());
  });

  async function loadMore() {
    if (!more || loadingMore) return;
    loadingMore = true;
    const s = serial;
    try {
      const p = await api.more(more);
      if (s !== serial) return;
      shelves = [...shelves, ...p.shelves];
      more = p.continuation;
    } catch {
      more = null;
    } finally {
      loadingMore = false;
    }
  }

  $effect(() => {
    if (!sentinel) return;
    const io = new IntersectionObserver((e) => e[0].isIntersecting && loadMore(), { rootMargin: "600px" });
    io.observe(sentinel);
    return () => io.disconnect();
  });
</script>

<div class="home">
  <h1>{greet}{ui.account?.name ? `, ${ui.account.name.split(" ")[0]}` : ""}</h1>
  {#if err}
    <div class="err">
      <p>Couldn't reach YouTube Music.</p>
      <small>{err}</small>
      <button onclick={() => load(null)}>Retry</button>
    </div>
  {:else if !page}
    <Skeleton />
  {:else}
    {#if moods.length}
      <div class="chips"><Chips chips={moods} {active} onpick={pick} /></div>
    {/if}
    {#if ui.loggedIn}<MyLibrary />{/if}
    <div class="body" class:swapping>
      {#if qpShelf}<QuickPicks items={qpShelf.items} title={qpShelf.title || "Quick picks"} />{/if}
      {#each rest as s, i (s.title + i)}
        <Shelf shelf={s} />
      {/each}
      {#if !shelves.length}<p class="empty">Nothing here right now.</p>{/if}
      <div bind:this={sentinel} class="sentinel"></div>
    </div>
  {/if}
</div>

<style>
  h1 {
    margin: 0 0 22px;
    font-size: 36px;
    font-weight: 800;
    letter-spacing: -0.03em;
  }
  .chips {
    margin-bottom: 20px;
  }
  .body {
    transition: opacity 0.15s ease-out;
  }
  .body.swapping {
    opacity: 0.45;
    pointer-events: none;
  }
  .err {
    padding: 40px 0;
    color: var(--text-2);
  }
  .err small {
    display: block;
    margin: 6px 0 16px;
    color: var(--text-3);
  }
  .err button {
    height: 36px;
    padding: 0 18px;
    border-radius: 99px;
    background: var(--text);
    color: #000;
    font-weight: 600;
    transition: filter 0.15s ease-out;
  }
  .err button:hover {
    filter: brightness(0.9);
  }
  .err button:active {
    filter: brightness(0.8);
  }
  .err button:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }
  .empty {
    color: var(--text-2);
  }
  .sentinel {
    height: 1px;
  }
</style>
