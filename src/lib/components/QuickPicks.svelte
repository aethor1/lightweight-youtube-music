<script lang="ts">
  import { ChevronLeft, ChevronRight, RotateCw } from "@lucide/svelte";
  import { api, artistNames, type Item } from "$lib/api";
  import { open } from "$lib/nav.svelte";
  import { player } from "$lib/player.svelte";
  import { prewarm } from "$lib/prewarm";
  import { ui } from "$lib/ui.svelte";
  import Art from "./Art.svelte";
  import Eq from "./Eq.svelte";

  let { title = "Quick picks", items, onrefresh }: { title?: string; items: Item[]; onrefresh?: () => Promise<void> } = $props();
  let refreshing = $state(false);
  async function refresh() {
    if (!onrefresh || refreshing) return;
    refreshing = true;
    try {
      await onrefresh();
      page = 0;
    } finally {
      refreshing = false;
    }
  }

  const ROWS = 4;
  let w = $state(900);
  let page = $state(0);

  const tracks = $derived(items.filter((i) => i.kind === "song" || i.kind === "video"));
  // ~610px content width at the 940px window minimum must still give 3 columns.
  const cols = $derived(w >= 560 ? 3 : w >= 380 ? 2 : 1);
  const per = $derived(cols * ROWS);
  const pages = $derived(Math.max(1, Math.ceil(tracks.length / per)));
  const chunks = $derived(Array.from({ length: pages }, (_, p) => tracks.slice(p * per, (p + 1) * per)));

  $effect(() => {
    if (page > pages - 1) page = pages - 1;
  });

  function sub(it: Item) {
    const a = artistNames(it) || it.subtitle;
    return it.album?.name ? `${a} • ${it.album.name}` : a;
  }
  function menu(e: MouseEvent, item: Item) {
    e.preventDefault();
    ui.menu = { x: e.clientX, y: e.clientY, item };
  }
  function playAll() {
    if (tracks.length) api.play(tracks, 0, false).catch((e) => ui.notify(String(e)));
  }
</script>

{#if tracks.length}
  <section class="qp" bind:clientWidth={w}>
    <header>
      <h2>{title}</h2>
      <button class="pill" onclick={playAll}>Play all</button>
      <span class="grow"></span>
      <div class="arrows">
        {#if onrefresh}
          <button class:spin={refreshing} disabled={refreshing} onclick={refresh} aria-label="Refresh Quick picks"><RotateCw size={16} /></button>
        {/if}
        <button disabled={page === 0} onclick={() => page--} aria-label="Previous"><ChevronLeft size={18} /></button>
        <button disabled={page >= pages - 1} onclick={() => page++} aria-label="Next"><ChevronRight size={18} /></button>
      </div>
    </header>
    <div class="viewport">
      <div class="strip" style:transform="translateX(-{page * 100}%)">
        {#each chunks as chunk, p (p)}
          <div class="page" style:--cols={cols} aria-hidden={p !== page} inert={p !== page}>
            {#each chunk as it, j (it.id + ":" + j)}
              {@const cur = player.current?.id === it.id}
              <div
                class="row"
                class:current={cur}
                role="button"
                tabindex="0"
                use:prewarm={it}
                onclick={() => open(it, tracks)}
                onkeydown={(e) => e.key === "Enter" && open(it, tracks)}
                oncontextmenu={(e) => menu(e, it)}
              >
                <div class="art">
                  <Art src={it.thumb} size={96} radius={6} />
                  {#if cur && player.snap.playing}<span class="eq"><Eq /></span>{/if}
                </div>
                <div class="txt">
                  <div class="t ellipsis">{it.title}</div>
                  <div class="s ellipsis">{sub(it)}</div>
                </div>
              </div>
            {/each}
          </div>
        {/each}
      </div>
    </div>
  </section>
{/if}

<style>
  .qp {
    content-visibility: auto;
    contain-intrinsic-size: auto 286px;
    margin-bottom: 34px;
    min-width: 0;
  }
  header {
    display: flex;
    align-items: center;
    gap: 12px;
    margin-bottom: 10px;
  }
  h2 {
    margin: 0;
    font-size: 18px;
    font-weight: 650;
    letter-spacing: -0.015em;
  }
  .grow {
    flex: 1;
  }
  .pill {
    height: 36px;
    padding: 0 16px;
    border-radius: 99px;
    border: 1px solid rgba(255, 255, 255, 0.12);
    font-size: 13px;
    font-weight: 600;
  }
  .pill:hover {
    background: var(--surface-hover);
  }
  .pill:active {
    background: var(--surface-active);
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
  .arrows button:disabled {
    opacity: 0.3;
    pointer-events: none;
  }
  /* Only spins while a refresh is in flight. */
  .arrows button.spin {
    opacity: 1;
  }
  .arrows button.spin :global(svg) {
    animation: turn 0.8s linear infinite;
  }
  @keyframes turn {
    to {
      transform: rotate(360deg);
    }
  }
  .pill:focus-visible,
  .arrows button:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }
  .viewport {
    overflow: hidden;
    margin: 0 -6px;
    padding: 0 6px;
  }
  .strip {
    display: flex;
    transition: transform 200ms ease-out;
  }
  .page {
    content-visibility: auto;
    contain-intrinsic-size: auto 240px;
    flex: 0 0 100%;
    min-width: 0;
    display: grid;
    grid-template-columns: repeat(var(--cols), minmax(0, 1fr));
    grid-template-rows: repeat(4, 60px);
    grid-auto-flow: column;
    column-gap: 12px;
  }
  .row {
    display: flex;
    align-items: center;
    gap: 12px;
    min-width: 0;
    padding: 0 8px;
    border-radius: 10px;
    outline: none;
  }
  .row:hover {
    background: var(--surface-hover);
  }
  .row:active {
    background: var(--surface-active);
  }
  .row:focus-visible {
    box-shadow: inset 0 0 0 2px color-mix(in srgb, var(--accent) 60%, transparent);
  }
  .row.current {
    background: color-mix(in srgb, var(--accent) 12%, transparent);
  }
  .art {
    position: relative;
    width: 48px;
    flex-shrink: 0;
  }
  .eq {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
    border-radius: 6px;
    background: rgba(0, 0, 0, 0.55);
  }
  .txt {
    min-width: 0;
    flex: 1;
  }
  .t {
    font-size: 14px;
    font-weight: 560;
  }
  .current .t {
    color: var(--accent);
  }
  .s {
    margin-top: 2px;
    font-size: 12.5px;
    color: var(--text-2);
  }
</style>
