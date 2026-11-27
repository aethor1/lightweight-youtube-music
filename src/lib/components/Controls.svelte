<script lang="ts">
  import { Repeat, Repeat1, Shuffle } from "@lucide/svelte";
  import { player } from "$lib/player.svelte";
  import { scale } from "svelte/transition";
  import Glyph from "./Glyph.svelte";

  let { big = false, compact = false }: { big?: boolean; compact?: boolean } = $props();
  const s = $derived(big ? 1.45 : 1);
</script>

<div class="controls" class:big class:compact style:--s={s}>
  {#if !compact}
    <button class="side press" class:on={player.snap.shuffle} onclick={() => player.shuffle()} title="Shuffle">
      <Shuffle size={big ? 20 : 16} strokeWidth={2.2} />
    </button>
  {/if}
  <button class="skip press" onclick={player.prev} title="Previous">
    <Glyph name="prev" size={big ? 30 : 20} />
  </button>
  <button class="main press" class:loading={player.snap.loading && player.documentVisible} onclick={() => player.toggle()} title="Play/Pause">
    {#if player.snap.loading}<span class="ring"></span>{/if}
    {#key player.snap.playing}
      <span class="icon" in:scale={{ start: 0.5, duration: 180 }}>
        <Glyph name={player.snap.playing ? "pause" : "play"} size={big ? 30 : compact ? 16 : 18} />
      </span>
    {/key}
  </button>
  <button class="skip press" onclick={player.next} title="Next">
    <Glyph name="next" size={big ? 30 : 20} />
  </button>
  {#if !compact}
    <button class="side press" class:on={player.snap.repeat !== "off"} onclick={() => player.cycleRepeat()} title="Repeat">
      {#if player.snap.repeat === "one"}
        <Repeat1 size={big ? 20 : 16} strokeWidth={2.2} />
      {:else}
        <Repeat size={big ? 20 : 16} strokeWidth={2.2} />
      {/if}
    </button>
  {/if}
</div>

<style>
  .controls {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: calc(14px * var(--s));
  }
  .compact {
    gap: 6px;
  }
  button {
    display: grid;
    place-items: center;
    color: var(--text);
  }
  button:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }
  .skip:active,
  .side:active {
    transform: scale(0.94);
  }
  .side {
    width: 32px;
    height: 32px;
    border-radius: 50%;
    color: var(--text-2);
    position: relative;
    transition: transform 200ms ease-out;
  }
  .side:hover {
    color: var(--text);
  }
  .side.on {
    color: var(--accent);
  }
  .side.on::after {
    content: "";
    position: absolute;
    bottom: 0;
    width: 4px;
    height: 4px;
    border-radius: 50%;
    background: var(--accent);
  }
  .skip {
    width: calc(36px * var(--s));
    height: calc(36px * var(--s));
    border-radius: 50%;
    opacity: 0.9;
  }
  .skip:hover {
    opacity: 1;
    background: var(--surface);
  }
  .main {
    position: relative;
    width: calc(40px * var(--s));
    height: calc(40px * var(--s));
    border-radius: 50%;
    background: var(--text);
    color: #0a0a0c;
    box-shadow: 0 4px 18px rgba(0, 0, 0, 0.35);
    transition: transform 200ms ease-out;
  }
  .big .main {
    width: 72px;
    height: 72px;
    background: transparent;
    color: var(--text);
    box-shadow: none;
  }
  .big .main:hover {
    background: rgba(255, 255, 255, 0.08);
  }
  .compact .main {
    width: 34px;
    height: 34px;
  }
  .main:hover {
    transform: scale(1.06);
  }
  .main:active {
    transform: scale(0.9);
    transition: transform 90ms ease-out;
  }
  .icon {
    display: grid;
    place-items: center;
    grid-area: 1 / 1;
  }
  .ring {
    position: absolute;
    inset: -4px;
    border-radius: 50%;
    border: 2px solid transparent;
    opacity: 0;
    transition: opacity 200ms ease-out;
  }
  .loading .ring {
    opacity: 1;
    border-top-color: var(--accent);
    border-right-color: color-mix(in srgb, var(--accent) 40%, transparent);
    animation: spin 0.9s linear infinite;
  }
  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
</style>
