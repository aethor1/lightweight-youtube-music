<script lang="ts">
  import { ChevronLeft, ChevronRight, Minus, Square, X, Copy } from "@lucide/svelte";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { onMount } from "svelte";
  import { nav } from "$lib/nav.svelte";
  import { ui } from "$lib/ui.svelte";

  const win = getCurrentWindow();
  let maximized = $state(false);
  onMount(() => {
    win.isMaximized().then((m) => (maximized = m));
    const un = win.onResized(async () => (maximized = await win.isMaximized()));
    return () => {
      un.then((f) => f());
    };
  });
</script>

<div class="titlebar" class:np={ui.nowPlaying} data-tauri-drag-region>
  <div class="navbtns" class:gone={ui.nowPlaying}>
    <button class="press" disabled={!nav.canBack} onclick={() => nav.back()} aria-label="Back"><ChevronLeft size={18} /></button>
    <button class="press" disabled={!nav.canForward} onclick={() => nav.forward()} aria-label="Forward"><ChevronRight size={18} /></button>
  </div>
  <div class="win">
    <button onclick={() => win.minimize()} aria-label="Minimize"><Minus size={16} /></button>
    <button onclick={() => win.toggleMaximize()} aria-label="Maximize">
      {#if maximized}<Copy size={13} />{:else}<Square size={13} />{/if}
    </button>
    <button class="close" onclick={() => win.hide()} aria-label="Close to tray"><X size={17} /></button>
  </div>
</div>

<style>
  .titlebar {
    position: fixed;
    top: 0;
    left: var(--sidebar);
    right: 0;
    height: var(--titlebar);
    z-index: 70;
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding-left: 18px;
  }
  .navbtns {
    display: flex;
    gap: 6px;
    margin-top: 4px;
  }
  .titlebar.np {
    pointer-events: none;
  }
  .titlebar.np .win {
    pointer-events: auto;
  }
  .navbtns.gone {
    opacity: 0;
    pointer-events: none;
  }
  .navbtns {
    transition: opacity 0.2s;
  }
  .navbtns button {
    width: 30px;
    height: 30px;
    border-radius: 50%;
    display: grid;
    place-items: center;
    background: rgba(0, 0, 0, 0.3);
    backdrop-filter: blur(16px);
    transition:
      opacity 0.2s,
      background 0.2s,
      transform var(--spring-bouncy-ms) var(--spring-bouncy);
  }
  .navbtns button:hover {
    background: rgba(0, 0, 0, 0.5);
  }
  .navbtns button:disabled {
    opacity: 0.35;
    pointer-events: none;
  }
  .win {
    display: flex;
    height: 100%;
    align-self: flex-start;
  }
  .win button {
    width: 46px;
    height: 36px;
    display: grid;
    place-items: center;
    color: var(--text-2);
    transition:
      background 0.15s,
      color 0.15s;
  }
  .win button:hover {
    background: rgba(255, 255, 255, 0.08);
    color: var(--text);
  }
  .win .close:hover {
    background: #e81123;
    color: #fff;
  }
</style>
