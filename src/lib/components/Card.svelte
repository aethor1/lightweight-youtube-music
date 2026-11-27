<script lang="ts">
  import type { Item } from "$lib/api";
  import { open, playItem } from "$lib/nav.svelte";
  import { player } from "$lib/player.svelte";
  import { prewarm } from "$lib/prewarm";
  import { ui } from "$lib/ui.svelte";
  import Art from "./Art.svelte";
  import Glyph from "./Glyph.svelte";

  let { item, list = [] }: { item: Item; list?: Item[] } = $props();
  const round = $derived(item.kind === "artist");
  const wide = $derived(item.kind === "video");
  const isCurrent = $derived(player.current?.id === item.id);
  let busy = $state(false);

  async function play(e: MouseEvent) {
    e.stopPropagation();
    if (isCurrent) return player.toggle();
    busy = true;
    try {
      await playItem(item);
    } catch (err) {
      ui.notify(String(err));
    } finally {
      busy = false;
    }
  }
  const kindLabel: Record<string, string> = { album: "Album", playlist: "Playlist", artist: "Artist", song: "Song", video: "Video" };
</script>

<div
  class="card"
  class:wide
  role="button"
  tabindex="0"
  use:prewarm={item}
  onclick={() => open(item, list)}
  onkeydown={(e) => e.key === "Enter" && open(item, list)}
  oncontextmenu={(e) => {
    e.preventDefault();
    ui.menu = { x: e.clientX, y: e.clientY, item };
  }}
>
  <div class="artwrap" class:round>
    <Art src={item.thumb} size={wide ? 480 : 352} {round} {wide} radius={12} />
    <button class="play" class:show={busy || isCurrent} onclick={play} aria-label="Play">
      {#if busy}<span class="spin" class:inactive={!player.documentVisible}></span>{:else}<Glyph name={isCurrent && player.snap.playing ? "pause" : "play"} size={18} />{/if}
    </button>
  </div>
  <div class="meta">
    <div class="title ellipsis" class:center={round}>{item.title}</div>
    <div class="sub ellipsis" class:center={round}>
      {round ? kindLabel.artist : item.subtitle || kindLabel[item.kind]}
    </div>
  </div>
</div>

<style>
  .card {
    width: 100%;
    padding: 10px;
    margin: -10px;
    border-radius: 16px;

    outline: none;
  }
  .card:hover {
    background: var(--surface);
  }
  .card:focus-visible {
    background: var(--surface);
    box-shadow: 0 0 0 2px color-mix(in srgb, var(--accent) 70%, transparent);
  }
  .card:active {
    background: var(--surface-hover);
  }
  .artwrap {
    position: relative;
    border-radius: 12px;
  }
  .artwrap.round {
    border-radius: 50%;
  }
  .play {
    position: absolute;
    right: 8px;
    bottom: 8px;
    width: 40px;
    height: 40px;
    border-radius: 50%;
    display: grid;
    place-items: center;
    background: var(--accent);
    color: #0b0b0e;
    opacity: 0;
    transform: translateY(6px);
    transition: opacity 150ms ease-out, transform 150ms ease-out;
  }
  .round .play {
    right: 6%;
    bottom: 6%;
  }
  .card:hover .play,
  .card:focus-within .play,
  .play.show {
    opacity: 1;
    transform: none;
  }
  .play:hover {
    filter: brightness(1.1);
  }
  .play:active {
    transform: scale(0.94);
  }
  .play:focus-visible {
    outline: 2px solid var(--text);
    outline-offset: 2px;
  }
  .spin {
    width: 18px;
    height: 18px;
    border-radius: 50%;
    border: 2px solid rgba(0, 0, 0, 0.25);
    border-top-color: #0b0b0e;
    animation: s 0.8s linear infinite;
  }
  @keyframes s {
    to {
      transform: rotate(360deg);
    }
  }
  .spin.inactive {
    animation: none;
  }
  .meta {
    padding: 10px 2px 0;
  }
  .title {
    font-size: 14px;
    font-weight: 600;
  }
  .sub {
    font-size: 12.5px;
    color: var(--text-2);
    margin-top: 3px;
  }
  .center {
    text-align: center;
  }
</style>
