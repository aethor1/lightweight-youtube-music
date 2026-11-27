<script lang="ts">
  import { Disc3, ListPlus, LoaderCircle, MoreHorizontal, Trash2, User } from "@lucide/svelte";
  import { onDestroy, tick } from "svelte";
  import { flip } from "svelte/animate";
  import { settings } from "$lib/settings.svelte";
  import { fade } from "svelte/transition";
  import { api, artistNames, fmtTime, type Item } from "$lib/api";
  import { cachedBrowse, nav, open } from "$lib/nav.svelte";
  import { player } from "$lib/player.svelte";
  import { ui } from "$lib/ui.svelte";
  import Art from "./Art.svelte";
  import Eq from "./Eq.svelte";

  let { dark = false }: { dark?: boolean } = $props();

  const MAX_UPCOMING = 100;
  const MORE_EVERY_MS = 4000;
  const EARLIER_CAP = 50;

  interface Entry {
    it: Item;
    i: number;
    key: string;
  }

  const q = $derived(player.snap.queue);
  const idx = $derived(player.snap.index ?? -1);

  // Stable keys (id + occurrence) so advancing the queue doesn't remount every row.
  const entries = $derived.by<Entry[]>(() => {
    const seen = new Map<string, number>();
    return q.map((it, i) => {
      const n = seen.get(it.id) ?? 0;
      seen.set(it.id, n + 1);
      return { it, i, key: it.id + ":" + n };
    });
  });

  const upNext = $derived(entries.slice(idx + 1));

  let scrollHeight = $state(0);
  // Just enough bottom padding that "Now playing" can reach the top when Up next is short.
  let pad = $state(40);
  $effect(() => {
    void entries.length;
    void idx;
    void scrollHeight;
    tick().then(() => {
      if (!scroller || !nowEl) return;
      const top = nowEl.getBoundingClientRect().top - scroller.getBoundingClientRect().top + scroller.scrollTop;
      pad = Math.max(40, scroller.clientHeight - (scroller.scrollHeight - pad - top));
    });
  });
  let scroller = $state<HTMLDivElement>();
  let nowEl = $state<HTMLElement>();
  let ready = false;
  let alive = true;
  let settle: ReturnType<typeof setTimeout> | undefined;

  onDestroy(() => {
    alive = false;
    clearTimeout(settle);
  });

  $effect(() => {
    if (!player.documentVisible) {
      clearTimeout(settle);
      loadingMore = false;
    }
  });

  // ---- initial position: current song near the top, instantly ----
  $effect(() => {
    if (!player.documentVisible || !scroller || !nowEl || ready) return;
    let cancelled = false;
    tick().then(() => {
      if (cancelled || !scroller) return;
      scroller.scrollTo({ top: scroller.scrollTop + nowEl!.getBoundingClientRect().top - scroller.getBoundingClientRect().top - scroller.clientTop, behavior: "instant" });
      ready = true;
    });
    return () => { cancelled = true; };
  });

  // ---- b. load more at the bottom ----
  let loadingMore = $state(false);
  let lastMore = 0;
  async function loadMore() {
    const now = Date.now();
    if (!player.documentVisible || loadingMore || now - lastMore < MORE_EVERY_MS || upNext.length >= MAX_UPCOMING || !player.current) return;
    lastMore = now;
    loadingMore = true;
    try {
      await api.queueMore();
    } catch {
      /* radio may be unavailable; try again later */
    }
    if (!alive) return;
    // Keep the row visible briefly so a fast no-op doesn't flicker.
    if (player.documentVisible) settle = setTimeout(() => (loadingMore = false), 600);
    else loadingMore = false;
  }

  // ---- c. earlier (listening history), only when scrolled to the very top ----
  let earlier = $state<Item[]>([]);
  let earlierState = $state<"idle" | "loading" | "done">("idle");
  async function loadEarlier() {
    if (!player.documentVisible || earlierState !== "idle" || !ui.loggedIn || !scroller) return;
    earlierState = "loading";
    try {
      const page = await cachedBrowse("FEmusic_history");
      if (!alive || !player.documentVisible) {
        earlierState = "idle";
        return;
      }
      const seen = new Set<string>();
      const items = page.shelves
        .flatMap((s) => s.items)
        .filter((x) => (x.kind === "song" || x.kind === "video") && !seen.has(x.id) && seen.add(x.id))
        .slice(0, EARLIER_CAP);
      const before = scroller.scrollHeight;
      earlier = items;
      await tick();
      // Prepended content: keep what the user was looking at in place.
      if (scroller) scroller.scrollTop += scroller.scrollHeight - before;
    } catch {
      /* ignore; the section just stays empty */
    }
    earlierState = "done";
  }

  function check() {
    if (!scroller || !ready) return;
    if (scroller.scrollTop < 40) loadEarlier();
    if (scroller.scrollHeight - scroller.scrollTop - scroller.clientHeight < 240) loadMore();
  }
  function onwheel(e: WheelEvent) {
    // At an edge there is no scroll event, so look at the wheel itself.
    if (!scroller || !ready) return;
    if (e.deltaY < 0 && scroller.scrollTop <= 0) loadEarlier();
    if (e.deltaY > 0 && scroller.scrollHeight - scroller.scrollTop - scroller.clientHeight < 240) loadMore();
  }

  // ---- d. per-row options ----
  let menu = $state<{ x: number; y: number; it: Item; i: number | null } | null>(null);
  let menuEl = $state<HTMLDivElement>();
  let menuPos = $state({ x: 0, y: 0 });
  const artistId = $derived(menu?.it.artists.find((a) => a.id)?.id ?? null);
  const albumId = $derived(menu?.it.album?.id ?? null);

  function openMenu(e: MouseEvent, it: Item, i: number | null) {
    e.preventDefault();
    e.stopPropagation();
    const btn = (e.currentTarget as HTMLElement).tagName === "BUTTON" ? (e.currentTarget as HTMLElement).getBoundingClientRect() : null;
    menu = { x: btn ? btn.right : e.clientX, y: btn ? btn.bottom + 4 : e.clientY, it, i };
    menuPos = { x: menu.x, y: menu.y };
    tick().then(() => {
      if (!menuEl || !menu) return;
      const r = menuEl.getBoundingClientRect();
      menuPos = {
        x: Math.max(8, Math.min(btn ? menu.x - r.width : menu.x, innerWidth - r.width - 8)),
        y: Math.max(8, Math.min(menu.y, innerHeight - r.height - 8)),
      };
    });
  }
  function leave() {
    ui.nowPlaying = false;
    ui.queue = false;
  }
  function act(f: () => void) {
    f();
    menu = null;
  }

  // Keep fixed menus outside the sliding drawer.
  function portal(node: HTMLElement) {
    document.body.appendChild(node);
    return { destroy: () => node.remove() };
  }

  function rowKey(e: KeyboardEvent, f: () => void) {
    if (e.target === e.currentTarget && (e.key === "Enter" || e.key === " ")) {
      e.preventDefault();
      f();
    }
  }

  function savePlaylist() {
    // Current song onward; played history isn't part of "this queue".
    const from = q.slice(Math.max(0, player.snap.index ?? 0));
    if (from.length) ui.playlistDialog = { items: $state.snapshot(from) as Item[] };
  }

  let dragFrom = $state<number | null>(null);
  let dragOver = $state<number | null>(null);
</script>

<svelte:window
  onkeydowncapture={(e) => {
    // Close only the row menu; don't let Escape also close the drawer / Now Playing.
    if (e.key === "Escape" && menu) {
      e.stopPropagation();
      menu = null;
    }
  }}
/>

{#snippet qrow(en: Entry, dim: boolean)}
  <div
    class="row"
    class:dim
    class:over={dragOver === en.i}
    draggable="true"
    role="button"
    tabindex="0"
    ondragstart={() => (dragFrom = en.i)}
    ondragover={(e) => (e.preventDefault(), (dragOver = en.i))}
    ondragleave={() => dragOver === en.i && (dragOver = null)}
    ondrop={() => {
      if (dragFrom != null && dragFrom !== en.i) api.move(dragFrom, en.i);
      dragFrom = dragOver = null;
    }}
    ondragend={() => (dragFrom = dragOver = null)}
    onclick={() => api.jump(en.i)}
    onkeydown={(e) => rowKey(e, () => api.jump(en.i))}
    oncontextmenu={(e) => openMenu(e, en.it, en.i)}
  >
    <div class="th"><Art src={en.it.thumb} size={84} radius={6} /></div>
    <div class="m">
      <div class="t ellipsis">{en.it.title}</div>
      <div class="s ellipsis">{artistNames(en.it) || en.it.subtitle}</div>
    </div>
    <span class="d">{en.it.duration ? fmtTime(en.it.duration) : ""}</span>
    <button class="x" onclick={(e) => openMenu(e, en.it, en.i)} aria-label="Options"><MoreHorizontal size={16} /></button>
  </div>
{/snippet}

<div class="queue" class:dark class:inactive={!player.documentVisible} bind:this={scroller} bind:clientHeight={scrollHeight} style:padding-bottom="{pad}px" onscroll={check} {onwheel}>
  {#if earlier.length}
    <div class="label">Earlier</div>
    {#each earlier as it, n (it.id + n)}
      <div
        class="row dim"
        role="button"
        tabindex="0"
        onclick={() => open(it, earlier)}
        onkeydown={(e) => rowKey(e, () => open(it, earlier))}
        oncontextmenu={(e) => openMenu(e, it, null)}
      >
        <div class="th"><Art src={it.thumb} size={84} radius={6} /></div>
        <div class="m">
          <div class="t ellipsis">{it.title}</div>
          <div class="s ellipsis">{artistNames(it) || it.subtitle}</div>
        </div>
        <span class="d">{it.duration ? fmtTime(it.duration) : ""}</span>
        <button class="x" onclick={(e) => openMenu(e, it, null)} aria-label="Options"><MoreHorizontal size={16} /></button>
      </div>
    {/each}
  {:else if earlierState === "loading"}
    <div class="more"><LoaderCircle size={14} class="spin" /> Loading history</div>
  {/if}

  {#each entries as en (en.key)}
    <div animate:flip={{ duration: settings.s.reduceMotion ? 0 : 200 }}>
      {#if en.i === 0 && idx > 0}<div class="label">Played</div>{/if}
      {#if en.i === idx}
        <div class="label first" bind:this={nowEl}>Now playing</div>
      {/if}
      <div class="row-slot">
        {#if en.i === idx}
          <div class="row now" transition:fade={{ duration: settings.s.reduceMotion ? 0 : 200 }}>
            <div class="th"><Art src={en.it.thumb} size={84} radius={6} /></div>
            <div class="m">
              <div class="t ellipsis">{en.it.title}</div>
              <div class="s ellipsis">{artistNames(en.it)}</div>
            </div>
            <Eq playing={player.snap.playing} />
          </div>
        {:else}
          {@render qrow(en, en.i < idx)}
        {/if}
      </div>
      {#if en.i === idx}
        <div class="label">
          <span>Up next</span>
          {#if player.snap.shuffle}<span class="pill">Shuffled</span>{/if}
          <button class="save" onclick={savePlaylist} disabled={!q.length}><ListPlus size={14} /> Save as playlist</button>
        </div>
      {/if}
    </div>
  {/each}
  {#if !upNext.length}<div class="empty">Nothing queued. Autoplay will pick similar songs.</div>{/if}
  {#if loadingMore}
    <div class="more" transition:fade={{ duration: 120 }}><LoaderCircle size={14} class="spin" /> Loading more</div>
  {/if}
</div>

{#if menu}
  <div use:portal>
    <button class="catch" onclick={() => (menu = null)} oncontextmenu={(e) => (e.preventDefault(), (menu = null))} aria-label="Close menu"></button>
    <div class="menu" bind:this={menuEl} style:left="{menuPos.x}px" style:top="{menuPos.y}px" transition:fade={{ duration: 100 }}>
      {#if artistId}
        <button onclick={() => act(() => (leave(), nav.go({ name: "browse", id: artistId })))}><User size={15} /> Go to artist</button>
      {/if}
      {#if albumId}
        <button onclick={() => act(() => (leave(), nav.go({ name: "browse", id: albumId })))}><Disc3 size={15} /> Go to album</button>
      {/if}
      <button onclick={() => act(() => (ui.playlistDialog = { items: [$state.snapshot(menu!.it) as Item] }))}><ListPlus size={15} /> Add to playlist…</button>
      {#if menu.i != null}
        <button onclick={() => act(() => api.remove(menu!.i!))}><Trash2 size={15} /> Remove from queue</button>
      {/if}
    </div>
  </div>
{/if}

<style>
  .queue {
    height: 100%;
    overflow-y: auto;
    overflow-anchor: none;
    padding: 4px 4px 40px;
    overscroll-behavior: contain;
  }
  .label {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 13px;
    font-weight: 650;
    color: var(--text-2);
    margin: 18px 10px 8px;
  }
  .label.first {
    margin-top: 10px;
  }
  .pill {
    padding: 2px 7px;
    border-radius: 99px;
    font-size: 12px;
    background: color-mix(in srgb, var(--accent) 25%, transparent);
    color: var(--accent);
  }
  .save {
    margin-left: auto;
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 5px 10px;
    border-radius: 99px;
    font-size: 12.5px;
    font-weight: 600;
    color: var(--text-2);
    border: 1px solid rgba(255, 255, 255, 0.1);
  }
  .save:hover:not(:disabled) {
    background: var(--surface-hover);
    color: var(--text);
  }
  .save:active:not(:disabled) {
    background: var(--surface-active);
  }
  .save:disabled {
    opacity: 0.4;
    cursor: default;
  }
  .row {
    content-visibility: auto;
    contain-intrinsic-size: auto 56px;
    display: grid;
    grid-template-columns: 42px minmax(0, 1fr) auto auto;
    gap: 12px;
    align-items: center;
    padding: 7px 10px;
    border-radius: 10px;
    cursor: pointer;
    transition: opacity 150ms ease-out;
  }
  .row.dim {
    opacity: 0.55;
  }
  .row:hover {
    background: var(--surface-hover);
  }
  .row.dim:hover,
  .row.dim:focus-visible {
    opacity: 0.9;
  }
  .row:active {
    background: var(--surface-active);
  }
  .row:focus-visible,
  button:focus-visible {
    outline: 2px solid color-mix(in srgb, var(--accent) 70%, transparent);
    outline-offset: -2px;
  }
  .row.over {
    box-shadow: inset 0 2px 0 var(--accent);
  }
  .dark .row:hover {
    background: rgba(255, 255, 255, 0.1);
  }
  .row-slot { display: grid; height: 56px; }
  .row-slot > .row { grid-area: 1 / 1; }
  .now {
    grid-template-columns: 42px minmax(0, 1fr) auto;
    background: rgba(255, 255, 255, 0.06);
    cursor: default;
  }
  .th {
    width: 42px;
  }
  .m {
    min-width: 0;
  }
  .t {
    font-size: 14px;
    font-weight: 560;
  }
  .s {
    font-size: 12.5px;
    color: var(--text-2);
    margin-top: 2px;
  }
  .d {
    min-width: 32px;
    text-align: right;
    font-size: 12px;
    color: var(--text-3);
    font-variant-numeric: tabular-nums;
  }
  .x {
    width: 28px;
    height: 28px;
    border-radius: 50%;
    display: grid;
    place-items: center;
    color: var(--text-3);
    opacity: 0;
    transition: opacity 150ms ease-out;
  }
  .row:hover .x,
  .row:focus-within .x,
  .x:focus-visible {
    opacity: 1;
  }
  .x:hover {
    color: var(--text);
    background: var(--surface-active);
  }
  .x:active {
    background: rgba(255, 255, 255, 0.18);
  }
  .empty {
    padding: 8px 10px;
    font-size: 13px;
    color: var(--text-3);
  }
  .more {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    padding: 14px 10px;
    font-size: 12.5px;
    color: var(--text-3);
  }
  .more :global(.spin) {
    animation: spin 0.9s linear infinite;
  }
  .inactive .more :global(.spin) {
    animation: none;
  }
  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
  .catch {
    position: fixed;
    inset: 0;
    z-index: 90;
    cursor: default;
  }
  .menu {
    position: fixed;
    z-index: 91;
    min-width: 200px;
    padding: 6px;
    border-radius: 14px;
    background: rgba(30, 30, 36, 0.98);
    border: 1px solid rgba(255, 255, 255, 0.08);
    box-shadow: 0 20px 50px rgba(0, 0, 0, 0.55);
  }
  .menu button {
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    padding: 8px 10px;
    border-radius: 8px;
    font-size: 13.5px;
    text-align: left;
  }
  .menu button:hover,
  .menu button:focus-visible {
    background: var(--surface-active);
    outline: none;
  }
  .menu button:active {
    background: var(--surface-hover);
  }
</style>
