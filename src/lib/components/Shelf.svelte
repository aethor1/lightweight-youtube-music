<script lang="ts">
  import { ChevronLeft, ChevronRight } from "@lucide/svelte";
  import type { Shelf } from "$lib/api";
  import { open, playItem } from "$lib/nav.svelte";
  import { rise } from "$lib/spring";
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
    delay = 0,
  }: { shelf: Shelf; wrap?: boolean; numbered?: boolean; limit?: number; delay?: number } = $props();

  let scroller = $state<HTMLDivElement>();
  let atStart = $state(true);
  let atEnd = $state(false);
  const items = $derived(limit ? shelf.items.slice(0, limit) : shelf.items);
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

<section class="shelf" in:rise|global={{ delay, y: 18 }}>
  {#if shelf.title}
    <header>
      <h2>{shelf.title}</h2>
      {#if shelf.layout === "grid" && !wrap}
        <div class="arrows">
          <button class="press" disabled={atStart} onclick={() => page(-1)} aria-label="Scroll left"><ChevronLeft size={18} /></button>
          <button class="press" disabled={atEnd} onclick={() => page(1)} aria-label="Scroll right"><ChevronRight size={18} /></button>
        </div>
      {/if}
    </header>
  {/if}

  {#if shelf.layout === "top"}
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
        <div class="hero-art"><Art src={top.thumb} size={400} round={top.kind === "artist"} radius={14} /></div>
        <div class="hero-title">{top.title}</div>
        <div class="hero-sub">{top.subtitle}</div>
        <button class="hero-play press" onclick={(e) => (e.stopPropagation(), playItem(top))} aria-label="Play">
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
        <div class="cell" class:wide={it.kind === "video"} in:rise|global={{ delay: delay + Math.min(i, 8) * 35, y: 22, scale: 0.96 }}>
          <Card item={it} list={items} />
        </div>
      {/each}
    </div>
  {/if}
</section>

<style>
  .shelf {
    margin-bottom: 38px;
  }
  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-bottom: 14px;
  }
  h2 {
    margin: 0;
    font-size: 22px;
    font-weight: 750;
    letter-spacing: -0.02em;
  }
  .arrows {
    display: flex;
    gap: 6px;
  }
  .arrows button {
    width: 32px;
    height: 32px;
    border-radius: 50%;
    display: grid;
    place-items: center;
    background: var(--surface);
    transition:
      background 0.2s,
      opacity 0.2s,
      transform var(--spring-bouncy-ms) var(--spring-bouncy);
  }
  .arrows button:hover {
    background: var(--surface-active);
  }
  .arrows button:disabled {
    opacity: 0.3;
    pointer-events: none;
  }
  .grid {
    display: grid;
    grid-auto-flow: column;
    grid-auto-columns: 176px;
    gap: 22px;
    overflow-x: auto;
    overflow-y: hidden;
    padding: 12px 12px 16px;
    margin: -12px -12px 0;
    scroll-snap-type: x proximity;
    scrollbar-width: none;
  }
  .grid::-webkit-scrollbar {
    display: none;
  }
  .grid .cell {
    scroll-snap-align: start;
  }
  .grid .cell.wide {
    width: 290px;
  }
  .grid.wrap {
    grid-auto-flow: row;
    grid-template-columns: repeat(auto-fill, minmax(168px, 1fr));
    grid-auto-columns: unset;
    overflow: visible;
    row-gap: 28px;
  }
  .grid.wrap .cell.wide {
    width: auto;
  }
  .list.cols {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(340px, 1fr));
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
    border-radius: 20px;
    background: var(--surface);
    transition:
      background 0.25s,
      transform var(--spring-smooth-ms) var(--spring-smooth);
  }
  .hero:hover {
    background: var(--surface-hover);
  }
  .hero:active {
    transform: scale(0.98);
  }
  .hero-art {
    width: 112px;
    box-shadow: 0 10px 30px rgba(0, 0, 0, 0.4);
    border-radius: 14px;
  }
  .hero-title {
    margin-top: 18px;
    font-size: 28px;
    font-weight: 780;
    letter-spacing: -0.025em;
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
    box-shadow: 0 10px 24px rgba(0, 0, 0, 0.4);
    opacity: 0;
    transform: translateY(10px) scale(0.7);
    transition:
      opacity 0.2s,
      transform var(--spring-bouncy-ms) var(--spring-bouncy);
  }
  .hero:hover .hero-play {
    opacity: 1;
    transform: none;
  }
  @media (max-width: 1100px) {
    .top {
      grid-template-columns: 1fr;
    }
  }
</style>
