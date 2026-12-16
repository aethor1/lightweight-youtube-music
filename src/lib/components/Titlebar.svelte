<script lang="ts">
  import { ChevronLeft, ChevronRight, Minus, Square, X, Copy, Search, House, Compass, Library } from "@lucide/svelte";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { onMount } from "svelte";
  import { nav } from "$lib/nav.svelte";
  import { ui, mac } from "$lib/ui.svelte";
  import AccountMenu from "./AccountMenu.svelte";

  let { onPasteCookie }: { onPasteCookie: () => void } = $props();
  const tabs = [
    { name: "home", label: "Home", icon: House },
    { name: "discover", label: "Discover", icon: Compass },
    { name: "library", label: "Library", icon: Library },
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

<div class="titlebar" class:np={ui.nowPlaying} class:mac data-tauri-drag-region>
  {#if !ui.nowPlaying}
    <AccountMenu {onPasteCookie} />
    <div class="navbtns" data-tauri-drag-region>
      <button class="icon" disabled={!nav.canBack} onclick={() => nav.back()} aria-label="Back"><ChevronLeft size={18} /></button>
      <button class="icon" disabled={!nav.canForward} onclick={() => nav.forward()} aria-label="Forward"><ChevronRight size={18} /></button>
    </div>
    <nav aria-label="Main navigation" data-tauri-drag-region>
      {#each tabs as tab}
        <button class="tab" class:on={nav.route.name === tab.name} aria-current={nav.route.name === tab.name ? "page" : undefined} onclick={() => nav.go({ name: tab.name })}
          ><tab.icon size={16} strokeWidth={nav.route.name === tab.name ? 2.3 : 2} />{tab.label}</button
        >
      {/each}
    </nav>
  {/if}
  <div class="drag" data-tauri-drag-region></div>
  {#if !ui.nowPlaying}
    <!-- On Home the search bar slides out of this icon (SearchPopup "bar" mode), so it hides meanwhile. -->
    <button class="icon" class:gone={ui.searchOpen && nav.route.name === "home"} onclick={() => (ui.searchOpen = true)} aria-label="Search"
      ><Search size={18} /></button
    >
  {/if}
  {#if !mac}
    <div class="win" data-tauri-drag-region>
      <button onclick={() => win.minimize()} aria-label="Minimize"><Minus size={16} /></button>
      <button onclick={() => win.toggleMaximize()} aria-label={maximized ? "Restore window" : "Maximize"}>
        {#if maximized}<Copy size={13} />{:else}<Square size={13} />{/if}
      </button>
      <button class="close" onclick={() => win.close()} aria-label="Close"><X size={17} /></button>
    </div>
  {/if}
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
    padding-left: 14px;
    background: var(--bg);
  }
  /* Room for the native traffic lights (trafficLightPosition in tauri.macos.conf.json). */
  .titlebar.mac {
    padding: 0 14px 0 86px;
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
  .icon.gone {
    visibility: hidden;
  }
  .tab {
    position: relative;
    display: flex;
    align-items: center;
    gap: 7px;
    height: 34px;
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
    bottom: -4px;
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
    align-self: stretch;
  }
  /* Full titlebar height so every control shares one centre line. */
  .win button {
    width: 46px;
    height: 100%;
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
