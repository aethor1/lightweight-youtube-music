<script lang="ts">
  import { Maximize2 } from "@lucide/svelte";
  import { artistNames, img } from "$lib/api";
  import { player } from "$lib/player.svelte";
  import { mac } from "$lib/ui.svelte";
  import { fade, scale } from "svelte/transition";
  import Controls from "./Controls.svelte";
  import FluidBackground from "./FluidBackground.svelte";

  let { onExit }: { onExit: () => void } = $props();
  const cur = $derived(player.current);
  const frac = $derived(player.dur > 0 ? Math.min(1, player.pos / player.dur) : 0);
</script>

<div class="mini" class:mac data-tauri-drag-region>
  <FluidBackground art={cur?.thumb ?? ""} />
  <div class="art" data-tauri-drag-region>
    {#key cur?.thumb}
      {#if cur?.thumb}<img src={img(cur.thumb, 168)} alt="" loading="lazy" decoding="async" in:scale={{ start: 0.85, duration: 200 }} />{/if}
    {/key}
  </div>
  <div class="meta" data-tauri-drag-region>
    {#key cur?.id}
      <div in:fade={{ duration: 160 }}>
        <div class="t ellipsis">{cur?.title ?? "Nothing playing"}</div>
        <div class="s ellipsis">{cur ? artistNames(cur) : ""}</div>
      </div>
    {/key}
    <div class="ctl"><Controls compact /></div>
  </div>
  <button class="exit press" onclick={onExit} title="Back to full player"><Maximize2 size={14} /></button>
  <div class="prog"><div style:transform="scaleX({frac})"></div></div>
</div>

<style>
  .mini {
    position: fixed;
    inset: 0;
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 0 14px;
    overflow: hidden;
    background: #111;
  }
  /* Traffic lights sit in the top-left gutter. */
  .mini.mac {
    padding-left: 80px;
  }
  .art {
    position: relative;
    width: 84px;
    height: 84px;
    flex-shrink: 0;
    border-radius: 10px;
    overflow: hidden;
    box-shadow: 0 8px 24px rgba(0, 0, 0, 0.5);
  }
  .art img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .meta {
    position: relative;
    flex: 1;
    min-width: 0;
  }
  .t {
    font-size: 14px;
    font-weight: 650;
  }
  .s {
    font-size: 12px;
    color: var(--text-2);
    margin-top: 2px;
  }
  .ctl {
    margin-top: 6px;
    display: flex;
    justify-content: flex-start;
  }
  .exit {
    position: absolute;
    top: 8px;
    right: 8px;
    width: 26px;
    height: 26px;
    border-radius: 50%;
    display: grid;
    place-items: center;
    background: rgba(0, 0, 0, 0.3);
    color: var(--text-2);
  }
  .exit:hover {
    color: var(--text);
    background: rgba(0, 0, 0, 0.5);
  }
  .exit:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }
  .exit:active {
    transform: scale(0.94);
  }
  .prog {
    position: absolute;
    left: 0;
    right: 0;
    bottom: 0;
    height: 3px;
    background: rgba(255, 255, 255, 0.12);
  }
  .prog div {
    height: 100%;
    background: var(--accent);
    transform-origin: left;
  }
</style>
