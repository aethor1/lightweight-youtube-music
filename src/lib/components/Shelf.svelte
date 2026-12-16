<script lang="ts">
  import { ChevronLeft, ChevronRight, Sparkles, TrendingUp, Palette, Podcast } from "@lucide/svelte";
  import type { Shelf } from "$lib/api";
  import { nav, open, playItem } from "$lib/nav.svelte";
  import { ui } from "$lib/ui.svelte";
  import Art from "./Art.svelte";
  import Card from "./Card.svelte";
  import TrackRow from "./TrackRow.svelte";
  import Glyph from "./Glyph.svelte";

  let {
    shelf,
    wrap = false,
    numbered = false,
    limit = 0,
  }: { shelf: Shelf; wrap?: boolean; numbered?: boolean; limit?: number } = $props();

  let scroller = $state<HTMLDivElement>();
  let atStart = $state(true);
  let atEnd = $state(false);
  const items = $derived(limit ? shelf.items.slice(0, limit) : shelf.items);
  const cats = $derived(shelf.items.length > 0 && shelf.items.every((i) => i.kind === "category"));
  const hex = (c: string) => (/^#[0-9a-f]{6}$/i.test(c) ? c : null);
  // Discover's top-level tiles get real icons; mood/genre tiles keep their colour stripe.
  const ICONS = { "new releases": Sparkles, charts: TrendingUp, "moods & genres": Palette, podcasts: Podcast } as const;
  const iconFor = (t: string) => ICONS[t.trim().toLowerCase() as keyof typeof ICONS];
  const tracks = $derived(shelf.items.filter((i) => i.kind === "song" || i.kind === "video"));

  function onScroll() {
    if (!scroller) return;
    atStart = scroller.scrollLeft < 8;
    atEnd = scroller.scrollLeft + scroller.clientWidth >= scroller.scrollWidth - 8;
  }
  function page(dir: number) {
    scroller?.scrollBy({ left: dir * scroller.clientWidth * 0.85, behavior: "smooth" });
  }
  $effect(() => {
    void items.length;
    queueMicrotask(onScroll);
  });
</script>

<section class="shelf" oncontentvisibilityautostatechange={(e) => { if (!e.skipped) onScroll(); }}>
  {#if shelf.title}
    <header>
      <h2>{shelf.title}</h2>
      {#if shelf.layout === "grid" && !wrap && !cats}
        <div class="arrows">
          <button disabled={atStart} onclick={() => page(-1)} aria-label="Scroll left"><ChevronLeft size={18} /></button>
          <button disabled={atEnd} onclick={() => page(1)} aria-label="Scroll right"><ChevronRight size={18} /></button>
        </div>
      {/if}
    </header>
  {/if}

  {#if cats}
    <div class="tiles">
      {#each items as it (it.id + it.title)}
        {@const c = hex(it.subtitle)}
        {@const Icon = iconFor(it.title)}
        <button class="tile" class:iconic={!!Icon} style:--stripe={c ?? "transparent"} onclick={() => nav.go({ name: "browse", id: it.id, hint: it })}>
          {#if Icon}<span class="ico"><Icon size={17} /></span>{:else}<span class="stripe"></span>{/if}
          <span class="ellipsis">{it.title}</span>
        </button>
      {/each}
    </div>
  {:else if shelf.layout === "top"}
    {@const top = shelf.items[0]}
    <div class="top">
      <div
        class="hero"
        role="button"
        tabindex="0"
        onclick={() => open(top)}
        onkeydown={(e) => e.key === "Enter" && open(top)}
        oncontextmenu={(e) => (e.preventDefault(), (ui.menu = { x: e.clientX, y: e.clientY, item: top }))}
      >
        <div class="hero-art"><Art src={top.thumb} size={224} round={top.kind === "artist"} radius={14} /></div>
        <div class="hero-title">{top.title}</div>
        <div class="hero-sub">{top.subtitle}</div>
        <button class="hero-play" onclick={(e) => (e.stopPropagation(), playItem(top))} aria-label="Play">
          <Glyph name="play" size={20} />
        </button>
      </div>
      <div class="top-list">
        {#each shelf.items.slice(1, 5) as it, i (it.id)}
          <TrackRow item={it} list={shelf.items.slice(1)} index={i} compact />
        {/each}
      </div>
    </div>
  {:else if shelf.layout === "list"}
    <div class="list" class:cols={!wrap && !numbered && items.length > 6}>
      {#each items as it, i (it.id + i)}
        <TrackRow item={it} list={tracks} index={i} {numbered} compact={!wrap && !numbered && items.length > 6} />
      {/each}
    </div>
  {:else}
    <div class="grid" class:wrap bind:this={scroller} onscroll={onScroll}>
      {#each items as it, i (it.id + i)}
        <div class="cell" class:wide={it.kind === "video"}>
          <Card item={it} list={items} />
        </div>
      {/each}
    </div>
  {/if}
</section>

<style>
  .shelf {
    content-visibility: auto;
    contain-intrinsic-size: auto 320px;
    margin-bottom: 34px;
  }
  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-bottom: 14px;
  }
  h2 {
    margin: 0;
    font-size: 18px;
    font-weight: 650;
    letter-spacing: -0.015em;
  }
  .arrows {
    display: flex;
    gap: 6px;
  }
  .arrows button {
    width: 36px;
    height: 36px;
    border-radius: 50%;
    display: grid;
    place-items: center;
    background: var(--surface);
    transition: opacity 150ms ease-out;
  }
  .arrows button:hover {
    background: var(--surface-active);
  }
  .arrows button:active {
    background: var(--surface-hover);
  }
  .arrows button:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }
  .arrows button:disabled {
    opacity: 0.3;
    pointer-events: none;
  }
  /* Flex, not fixed grid columns: wide (video) cards need their own width or they
     spill over the next card. */
  .grid {
    display: flex;
    gap: 22px;
    overflow-x: auto;
    overflow-y: hidden;
    padding: 12px 12px 16px;
    margin: -12px -12px 0;
    scroll-snap-type: x proximity;
    /* Snap to the padding edge, not the scrollport edge: WebKit re-snaps on layout and clipped the first card by 12px. */
    scroll-padding-inline: 12px;
    scrollbar-width: none;
  }
  .grid::-webkit-scrollbar {
    display: none;
  }
  .grid .cell {
    flex: 0 0 176px;
    min-width: 0;
    content-visibility: auto;
    contain-intrinsic-size: auto 230px;
    scroll-snap-align: start;
  }
  .grid .cell.wide {
    flex-basis: 290px;
  }
  .grid.wrap {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(168px, 1fr));
    overflow: visible;
    row-gap: 28px;
  }
  .grid.wrap .cell {
    flex: none;
  }
  .tiles {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(168px, 1fr));
    gap: 10px;
  }
  .tile {
    content-visibility: auto;
    contain-intrinsic-size: auto 48px;
    position: relative;
    display: flex;
    align-items: center;
    min-width: 0;
    height: 48px;
    padding: 0 14px 0 18px;
    border-radius: 10px;
    background: var(--surface);
    border: 1px solid var(--line);
    font-size: 14px;
    font-weight: 560;
    text-align: left;
    overflow: hidden;
  }
  .tile:hover {
    background: var(--surface-hover);
  }
  .tile:active {
    background: var(--surface-active);
  }
  .tile:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }
  .tile.iconic {
    gap: 12px;
    height: 56px;
    padding-left: 10px;
  }
  .ico {
    display: grid;
    place-items: center;
    flex: none;
    width: 34px;
    height: 34px;
    border-radius: 9px;
    background: color-mix(in srgb, var(--accent) 18%, transparent);
    color: var(--accent);
  }
  .stripe {
    position: absolute;
    left: 0;
    top: 0;
    bottom: 0;
    width: 4px;
    background: var(--stripe);
  }
  .list.cols {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(340px, 100%), 1fr));
    column-gap: 16px;
  }
  .top {
    display: grid;
    grid-template-columns: minmax(260px, 380px) 1fr;
    gap: 22px;
  }
  .hero {
    position: relative;
    padding: 22px;
    border-radius: 18px;
    background: var(--surface);
    outline: none;
  }
  .hero:hover {
    background: var(--surface-hover);
  }
  .hero:active {
    background: var(--surface-active);
  }
  .hero:focus-visible {
    box-shadow: 0 0 0 2px color-mix(in srgb, var(--accent) 70%, transparent);
  }
  .hero-art {
    width: 112px;
    border-radius: 14px;
  }
  .hero-title {
    margin-top: 18px;
    font-size: 24px;
    font-weight: 700;
    letter-spacing: -0.02em;
    line-height: 1.1;
  }
  .hero-sub {
    margin-top: 6px;
    font-size: 13.5px;
    color: var(--text-2);
  }
  .hero-play {
    position: absolute;
    right: 20px;
    bottom: 20px;
    width: 52px;
    height: 52px;
    border-radius: 50%;
    display: grid;
    place-items: center;
    background: var(--accent);
    color: #0b0b0e;
    opacity: 0;
    transform: translateY(6px);
    transition: opacity 150ms ease-out, transform 150ms ease-out;
  }
  .hero:hover .hero-play,
  .hero:focus-within .hero-play {
    opacity: 1;
    transform: none;
  }
  .hero-play:hover {
    filter: brightness(1.1);
  }
  .hero-play:active {
    transform: scale(0.94);
  }
  .hero-play:focus-visible {
    outline: 2px solid var(--text);
    outline-offset: 2px;
  }
  @media (max-width: 1100px) {
    .top {
      grid-template-columns: 1fr;
    }
  }
</style>
