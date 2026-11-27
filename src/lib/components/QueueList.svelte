<script lang="ts">
  import { flip } from "svelte/animate";
  import { X } from "@lucide/svelte";
  import { api, artistNames, fmtTime } from "$lib/api";
  import { player } from "$lib/player.svelte";
  import { springEase, presets } from "$lib/spring";
  import Art from "./Art.svelte";
  import Eq from "./Eq.svelte";

  let { dark = false }: { dark?: boolean } = $props();

  const q = $derived(player.snap.queue);
  const idx = $derived(player.snap.index ?? -1);
  const upNext = $derived(q.map((it, i) => ({ it, i, key: it.id + ":" + i })).slice(idx + 1));
  const fl = springEase(presets.smooth);

  let dragFrom = $state<number | null>(null);
  let dragOver = $state<number | null>(null);
</script>

<div class="queue" class:dark>
  {#if player.current}
    <div class="label">Now playing</div>
    <div class="row now">
      <div class="th"><Art src={player.current.thumb} size={96} radius={6} /></div>
      <div class="m">
        <div class="t ellipsis">{player.current.title}</div>
        <div class="s ellipsis">{artistNames(player.current)}</div>
      </div>
      <Eq playing={player.snap.playing} />
    </div>
  {/if}
  <div class="label">Up next {#if player.snap.shuffle}<span class="pill">Shuffled</span>{/if}</div>
  {#if !upNext.length}
    <div class="empty">Nothing queued. Autoplay will pick similar songs.</div>
  {/if}
  <div class="list">
    {#each upNext as { it, i, key } (key)}
      <div
        class="row"
        class:over={dragOver === i}
        animate:flip={{ duration: fl.ms, easing: fl.ease }}
        draggable="true"
        role="listitem"
        ondragstart={() => (dragFrom = i)}
        ondragover={(e) => (e.preventDefault(), (dragOver = i))}
        ondragleave={() => dragOver === i && (dragOver = null)}
        ondrop={() => {
          if (dragFrom != null && dragFrom !== i) api.move(dragFrom, i);
          dragFrom = dragOver = null;
        }}
        ondragend={() => (dragFrom = dragOver = null)}
        ondblclick={() => api.jump(i)}
      >
        <div class="th"><Art src={it.thumb} size={96} radius={6} /></div>
        <div class="m">
          <div class="t ellipsis">{it.title}</div>
          <div class="s ellipsis">{artistNames(it) || it.subtitle}</div>
        </div>
        <span class="d">{fmtTime(it.duration)}</span>
        <button class="x" onclick={() => api.remove(i)} aria-label="Remove"><X size={15} /></button>
      </div>
    {/each}
  </div>
</div>

<style>
  .queue {
    padding: 4px 4px 40px;
  }
  .label {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 12px;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.08em;
    color: var(--text-3);
    margin: 18px 10px 8px;
  }
  .pill {
    padding: 2px 7px;
    border-radius: 99px;
    background: color-mix(in srgb, var(--accent) 25%, transparent);
    color: var(--accent);
    letter-spacing: 0.02em;
  }
  .row {
    display: grid;
    grid-template-columns: 42px 1fr auto auto;
    gap: 12px;
    align-items: center;
    padding: 7px 10px;
    border-radius: 10px;
    transition: background 0.15s;
  }
  .row:hover {
    background: var(--surface-hover);
  }
  .row.over {
    box-shadow: inset 0 2px 0 var(--accent);
  }
  .dark .row:hover {
    background: rgba(255, 255, 255, 0.1);
  }
  .now {
    grid-template-columns: 42px 1fr auto;
    background: rgba(255, 255, 255, 0.06);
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
    font-size: 12px;
    color: var(--text-3);
    font-variant-numeric: tabular-nums;
  }
  .x {
    width: 26px;
    height: 26px;
    border-radius: 50%;
    display: grid;
    place-items: center;
    color: var(--text-3);
    opacity: 0;
    transition: opacity 0.15s;
  }
  .row:hover .x {
    opacity: 1;
  }
  .x:hover {
    color: var(--text);
    background: var(--surface-active);
  }
  .empty {
    padding: 8px 10px;
    font-size: 13px;
    color: var(--text-3);
  }
</style>
