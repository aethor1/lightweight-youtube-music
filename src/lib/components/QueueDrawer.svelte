<script lang="ts">
  import { X } from "@lucide/svelte";
  import { fade } from "svelte/transition";
  import { cubicOut } from "svelte/easing";
  import { settings } from "$lib/settings.svelte";
  import { ui } from "$lib/ui.svelte";
  import QueueList from "./QueueList.svelte";

  function slide(_n: Element) {
    return { duration: settings.s.reduceMotion ? 0 : 200, easing: cubicOut, css: (_t: number, u: number) => `transform: translateX(${u * 105}%)` };
  }
  function slideOut(_n: Element) {
    return { duration: settings.s.reduceMotion ? 0 : 200, easing: cubicOut, css: (t: number, u: number) => `transform: translateX(${u * 105}%); opacity: ${t}` };
  }
</script>

{#if ui.queue && !ui.nowPlaying}
  <button class="scrim" transition:fade={{ duration: settings.s.reduceMotion ? 0 : 180 }} onclick={() => (ui.queue = false)} aria-label="Close queue"></button>
  <aside class="drawer" in:slide out:slideOut>
    <header>
      <h3>Queue</h3>
      <button class="press" onclick={() => (ui.queue = false)} aria-label="Close"><X size={18} /></button>
    </header>
    <div class="scroll"><QueueList /></div>
  </aside>
{/if}

<style>
  .scrim {
    position: fixed;
    inset: 0 0 var(--playerbar) 0;
    z-index: 45;
    background: rgba(0, 0, 0, 0.25);
    cursor: default;
  }
  .drawer {
    position: fixed;
    top: calc(var(--titlebar) + 8px);
    right: 10px;
    bottom: calc(var(--playerbar) + 10px);
    width: 380px;
    z-index: 46;
    display: flex;
    flex-direction: column;
    border-radius: 20px;
    background: rgba(22, 22, 26, 0.97);
    border: 1px solid var(--line);
    box-shadow: 0 24px 60px rgba(0, 0, 0, 0.5);
  }
  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 16px 16px 0 20px;
  }
  h3 {
    margin: 0;
    font-size: 20px;
    font-weight: 750;
    letter-spacing: -0.02em;
  }
  header button {
    width: 32px;
    height: 32px;
    border-radius: 50%;
    display: grid;
    place-items: center;
  }
  header button:hover {
    background: var(--surface-hover);
  }
  header button:active {
    background: var(--surface-active);
  }
  header button:focus-visible {
    outline: 2px solid color-mix(in srgb, var(--accent) 70%, transparent);
  }
  .scroll {
    flex: 1;
    min-height: 0;
    padding: 0 8px;
  }
</style>
