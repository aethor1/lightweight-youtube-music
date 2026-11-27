<script lang="ts">
  import type { Item } from "$lib/api";
  import { open, playItem } from "$lib/nav.svelte";
  import { player } from "$lib/player.svelte";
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
  onclick={() => open(item, list)}
  onkeydown={(e) => e.key === "Enter" && open(item, list)}
  oncontextmenu={(e) => {
    e.preventDefault();
    ui.menu = { x: e.clientX, y: e.clientY, item };
  }}
>
  <div class="artwrap" class:round>
    <Art src={item.thumb} size={wide ? 480 : 360} {round} {wide} radius={12} />
    <button class="play" class:show={busy || isCurrent} onclick={play} aria-label="Play">
      {#if busy}<span class="spin"></span>{:else}<Glyph name={isCurrent && player.snap.playing ? "pause" : "play"} size={18} />{/if}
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
    border-radius: 18px;
    transition:
      background 0.25s,
      transform var(--spring-smooth-ms) var(--spring-smooth);
    outline: none;
  }
  .card:hover,
  .card:focus-visible {
    background: var(--surface);
  }
  .card:active {
    transform: scale(0.97);
    transition: transform 120ms;
  }
  .artwrap {
    position: relative;
    border-radius: 12px;
    box-shadow: 0 8px 22px rgba(0, 0, 0, 0.28);
    transition:
      transform var(--spring-smooth-ms) var(--spring-smooth),
      box-shadow 0.35s;
  }
  .artwrap.round {
    border-radius: 50%;
  }
  .card:hover .artwrap {
    transform: translateY(-4px);
    box-shadow: 0 18px 40px rgba(0, 0, 0, 0.45);
  }
  .play {
    position: absolute;
    right: 10px;
    bottom: 10px;
    width: 44px;
    height: 44px;
    border-radius: 50%;
    display: grid;
    place-items: center;
    background: var(--accent);
    color: #0b0b0e;
    box-shadow: 0 8px 20px rgba(0, 0, 0, 0.4);
    opacity: 0;
    transform: translateY(10px) scale(0.6);
    transition:
      opacity 0.2s,
      transform var(--spring-bouncy-ms) var(--spring-bouncy);
  }
  .round .play {
    right: 6%;
    bottom: 6%;
  }
  .card:hover .play,
  .play.show {
    opacity: 1;
    transform: none;
  }
  .play:hover {
    transform: scale(1.1) !important;
  }
  .play:active {
    transform: scale(0.9) !important;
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
