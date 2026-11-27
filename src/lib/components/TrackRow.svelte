<script lang="ts">
  import { fmtTime, type Item } from "$lib/api";
  import { nav, open } from "$lib/nav.svelte";
  import { player } from "$lib/player.svelte";
  import { ui } from "$lib/ui.svelte";
  import Art from "./Art.svelte";
  import Artists from "./Artists.svelte";
  import Eq from "./Eq.svelte";
  import Glyph from "./Glyph.svelte";

  let {
    item,
    list,
    index = 0,
    numbered = false,
    showAlbum = true,
    compact = false,
  }: { item: Item; list: Item[]; index?: number; numbered?: boolean; showAlbum?: boolean; compact?: boolean } = $props();

  const isCurrent = $derived(player.current?.id === item.id);

  function menu(e: MouseEvent) {
    e.preventDefault();
    ui.menu = { x: e.clientX, y: e.clientY, item };
  }
  function play(e: MouseEvent) {
    e.stopPropagation();
    if (isCurrent) player.toggle();
    else open(item, list);
  }
</script>

<div
  class="row"
  class:current={isCurrent}
  class:compact
  role="button"
  tabindex="0"
  ondblclick={() => open(item, list)}
  oncontextmenu={menu}
  onkeydown={(e) => e.key === "Enter" && open(item, list)}
>
  <div class="lead">
    {#if numbered}
      <span class="num">{index + 1}</span>
    {:else}
      <div class="thumb"><Art src={item.thumb} size={96} radius={6} /></div>
    {/if}
    <button class="playbtn" onclick={play} aria-label="Play">
      {#if isCurrent && player.snap.playing}
        <span class="eqwrap"><Eq /></span>
        <span class="pause"><Glyph name="pause" size={14} /></span>
      {:else}
        <Glyph name="play" size={14} />
      {/if}
    </button>
  </div>
  <div class="main">
    <div class="title ellipsis">{item.title}</div>
    <div class="sub ellipsis">
      {#if item.kind === "video"}<span class="badge">Video</span>{/if}
      <Artists artists={item.artists} fallback={item.subtitle} />
    </div>
  </div>
  {#if showAlbum && !compact}
    <div class="album ellipsis">
      {#if item.album?.id}
        <button class="link" onclick={(e) => (e.stopPropagation(), nav.go({ name: "browse", id: item.album!.id! }))}>{item.album.name}</button>
      {:else if item.album}{item.album.name}{/if}
    </div>
  {/if}
  <div class="dur">{item.duration ? fmtTime(item.duration) : ""}</div>
</div>

<style>
  .row {
    display: grid;
    grid-template-columns: 44px minmax(0, 1.4fr) minmax(0, 1fr) 54px;
    align-items: center;
    gap: 14px;
    height: 58px;
    padding: 0 12px 0 8px;
    border-radius: 10px;
    transition: background 0.18s;
    outline: none;
  }
  .compact {
    grid-template-columns: 44px minmax(0, 1fr) 46px;
  }
  .row:hover,
  .row:focus-visible {
    background: var(--surface-hover);
  }
  .row.current {
    background: color-mix(in srgb, var(--accent) 12%, transparent);
  }
  .lead {
    position: relative;
    width: 44px;
    height: 44px;
    display: grid;
    place-items: center;
  }
  .thumb {
    width: 44px;
  }
  .num {
    color: var(--text-3);
    font-variant-numeric: tabular-nums;
    font-size: 14px;
  }
  .playbtn {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
    border-radius: 6px;
    background: rgba(0, 0, 0, 0.45);
    opacity: 0;
    transition: opacity 0.15s;
  }
  .current .playbtn {
    opacity: 1;
    background: rgba(0, 0, 0, 0.55);
  }
  .row:hover .playbtn {
    opacity: 1;
  }
  .eqwrap,
  .pause {
    grid-area: 1/1;
  }
  .pause {
    display: none;
  }
  .row:hover .eqwrap {
    display: none;
  }
  .row:hover .pause {
    display: block;
  }
  .main {
    min-width: 0;
  }
  .title {
    font-size: 14.5px;
    font-weight: 560;
  }
  .current .title {
    color: var(--accent);
  }
  .sub,
  .album {
    font-size: 13px;
    color: var(--text-2);
    margin-top: 2px;
  }
  .badge {
    font-size: 10px;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    padding: 1px 5px;
    margin-right: 6px;
    border-radius: 4px;
    background: var(--surface-active);
    color: var(--text-2);
  }
  .album button {
    color: inherit;
  }
  .dur {
    text-align: right;
    font-size: 13px;
    color: var(--text-3);
    font-variant-numeric: tabular-nums;
  }
</style>
