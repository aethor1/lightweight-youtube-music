<script lang="ts">
  import { ChevronLeft, ChevronRight, Minus, Square, X, Copy, Search } from "@lucide/svelte";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { onMount } from "svelte";
  import { nav } from "$lib/nav.svelte";
  import { ui } from "$lib/ui.svelte";
  import AccountMenu from "./AccountMenu.svelte";

  let { onPasteCookie }: { onPasteCookie: () => void } = $props();
  const tabs = [
    { name: "home", label: "Home" },
    { name: "discover", label: "Discover" },
    { name: "library", label: "Library" },
  ] as const;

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
  {#if !ui.nowPlaying}
    <div class="logo" data-tauri-drag-region>
      <svg viewBox="0 0 24 24" width="19" height="19" fill="currentColor" aria-hidden="true"><path d="M9 18.5a3 3 0 1 1-2-2.83V6.6c0-.7.48-1.3 1.16-1.46l9.5-2.2A1.5 1.5 0 0 1 19.5 4.4v10.1a3 3 0 1 1-2-2.83V7.9L9 9.86v8.64Z" /></svg>
    </div>
    <div class="navbtns" data-tauri-drag-region>
      <button class="icon" disabled={!nav.canBack} onclick={() => nav.back()} aria-label="Back"><ChevronLeft size={18} /></button>
      <button class="icon" disabled={!nav.canForward} onclick={() => nav.forward()} aria-label="Forward"><ChevronRight size={18} /></button>
    </div>
    <nav aria-label="Main navigation" data-tauri-drag-region>
      {#each tabs as tab}
        <button class="tab" class:on={nav.route.name === tab.name} aria-current={nav.route.name === tab.name ? "page" : undefined} onclick={() => nav.go({ name: tab.name })}>{tab.label}</button>
      {/each}
    </nav>
  {/if}
  <div class="drag" data-tauri-drag-region></div>
  {#if !ui.nowPlaying}
    {#if nav.route.name !== "home"}
      <button class="icon" onclick={() => (ui.searchOpen = true)} aria-label="Search"><Search size={18} /></button>
    {/if}
    <AccountMenu {onPasteCookie} />
  {/if}
  <div class="win" data-tauri-drag-region>
    <button onclick={() => win.minimize()} aria-label="Minimize"><Minus size={16} /></button>
    <button onclick={() => win.toggleMaximize()} aria-label={maximized ? "Restore window" : "Maximize"}>
      {#if maximized}<Copy size={13} />{:else}<Square size={13} />{/if}
    </button>
    <button class="close" onclick={() => win.hide()} aria-label="Close to tray"><X size={17} /></button>
  </div>
</div>

<style>
  .titlebar {
    position: fixed;
    top: 0;
    left: 0;
    right: 0;
    height: var(--titlebar);
    z-index: 70;
    display: flex;
    align-items: center;
    gap: 12px;
    padding-left: 18px;
    background: var(--bg);
  }
  .logo {
    width: 26px;
    height: 26px;
    border-radius: 7px;
    display: grid;
    place-items: center;
    background: linear-gradient(135deg, #ff6b7d, #e23b52);
    color: #fff;
  }
  .logo svg {
    pointer-events: none;
  }
  .titlebar.np {
    background: transparent;
    pointer-events: none;
  }
  .titlebar.np .win {
    pointer-events: auto;
  }
  .drag {
    flex: 1;
    align-self: stretch;
  }
  .navbtns, nav {
    display: flex;
    align-items: center;
    gap: 4px;
  }
  .icon {
    width: 30px;
    height: 30px;
    border-radius: 50%;
    display: grid;
    place-items: center;
    color: var(--text-2);
  }
  .tab {
    position: relative;
    height: 40px;
    padding: 0 12px;
    border-radius: 8px;
    font-size: 13px;
    font-weight: 600;
    color: var(--text-2);
  }
  .tab.on {
    color: var(--text);
  }
  .tab.on::after {
    content: "";
    position: absolute;
    bottom: 2px;
    left: calc(50% - 7px);
    width: 14px;
    height: 2px;
    border-radius: 2px;
    background: var(--accent);
  }
  button {
    transition: transform 150ms ease-out;
  }
  button:hover {
    color: var(--text);
    background: var(--surface-hover);
  }
  button:active {
    transform: scale(0.94);
    background: var(--surface-active);
  }
  button:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: -2px;
  }
  button:disabled {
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
