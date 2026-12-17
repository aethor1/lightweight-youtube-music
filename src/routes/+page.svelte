<script lang="ts">
  import { onMount } from "svelte";
  import { fly } from "svelte/transition";
  import { cubicOut } from "svelte/easing";
  import { listen } from "@tauri-apps/api/event";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { LogicalSize } from "@tauri-apps/api/dpi";
  import { api } from "$lib/api";
  import { nav } from "$lib/nav.svelte";
  import { player } from "$lib/player.svelte";
  import { installCssSprings } from "$lib/spring";
  import { ui, mac } from "$lib/ui.svelte";
  import { settings } from "$lib/settings.svelte";
  import Titlebar from "$lib/components/Titlebar.svelte";
  import SearchPopup from "$lib/components/SearchPopup.svelte";
  import PlayerBar from "$lib/components/PlayerBar.svelte";
  import NowPlaying from "$lib/components/NowPlaying.svelte";
  import QueueDrawer from "$lib/components/QueueDrawer.svelte";
  import ContextMenu from "$lib/components/ContextMenu.svelte";
  import Toast from "$lib/components/Toast.svelte";
  import MiniPlayer from "$lib/components/MiniPlayer.svelte";
  import CookieDialog from "$lib/components/CookieDialog.svelte";
  import Home from "$lib/pages/Home.svelte";
  import Search from "$lib/pages/Search.svelte";
  import Library from "$lib/pages/Library.svelte";
  import Browse from "$lib/pages/Browse.svelte";
  import Discover from "$lib/pages/Discover.svelte";
  import SettingsPage from "$lib/pages/Settings.svelte";

  let main = $state<HTMLElement>();
  let cookieOpen = $state(false);
  let ready = $state(false);
  const win = getCurrentWindow();
  let restore: { w: number; h: number } | null = null;

  async function refreshAccount() {
    try {
      ui.account = await api.account();
      ui.loggedIn = !!ui.account;
    } catch {
      ui.account = null;
    }
  }

  onMount(() => {
    installCssSprings();
    settings.load();
    ready = true;
    player.init();
    // A saved cookie may exist; account() returns null if not logged in.
    refreshAccount();
    const un = listen<boolean>("auth", (e) => {
      ui.loggedIn = e.payload;
      if (e.payload) refreshAccount();
      else ui.account = null;
    });
    return () => {
      un.then((f) => f());
    };
  });

  $effect(() => {
    document.documentElement.classList.toggle("reduce-motion", settings.s.reduceMotion);
  });

  $effect(() => {
    player.updatePalette();
  });

  // Surface playback errors.
  let lastErr: string | null = null;
  $effect(() => {
    const e = player.snap.error;
    if (e && e !== lastErr) ui.notify(e);
    lastErr = e;
  });

  // Reset scroll on navigation.
  $effect(() => {
    void nav.serial;
    main?.scrollTo({ top: 0 });
  });

  async function enterMini() {
    const size = await win.innerSize();
    const scale = await win.scaleFactor();
    restore = { w: size.width / scale, h: size.height / scale };
    ui.nowPlaying = false;
    ui.mini = true;
    await win.setMinSize(new LogicalSize(320, 110));
    await win.setSize(new LogicalSize(mac ? 466 : 400, 116)); // mac: +66px for the traffic-light gutter
    await win.setAlwaysOnTop(true);
    await win.setResizable(false);
  }
  async function exitMini() {
    ui.mini = false;
    await win.setAlwaysOnTop(false);
    await win.setResizable(true);
    await win.setMinSize(new LogicalSize(940, 620));
    await win.setSize(new LogicalSize(restore?.w ?? 1280, restore?.h ?? 820));
    await win.center();
  }

  function typing(e: KeyboardEvent) {
    const t = e.target as HTMLElement;
    return t.tagName === "INPUT" || t.tagName === "TEXTAREA" || t.isContentEditable;
  }
  function keys(e: KeyboardEvent) {
    if (ui.searchOpen || cookieOpen) return;
    const mod = e.ctrlKey || e.metaKey; // Cmd on macOS
    if (settings.s.inAppShortcuts && mod && e.key.toLowerCase() === "k") {
      e.preventDefault();
      ui.nowPlaying = false;
      ui.searchOpen = true;
      return;
    }
    if (typing(e)) return;
    if (e.key === "Escape") {
      // An open context menu / dialog handles its own Escape.
      if (ui.menu || ui.playlistDialog) return;
      if (ui.nowPlaying) ui.nowPlaying = false;
      else if (ui.queue) ui.queue = false;
      return;
    }
    if (!settings.s.inAppShortcuts) return;
    if (e.code === "Space") {
      e.preventDefault();
      player.toggle();
    } else if (e.key === "ArrowRight" && e.shiftKey) player.seek(player.pos + 10);
    else if (e.key === "ArrowLeft" && e.shiftKey) player.seek(player.pos - 10);
    else if (e.key === "ArrowRight" && mod) player.next();
    else if (e.key === "ArrowLeft" && mod) player.prev();
    else if (e.key === "l" && mod) {
      e.preventDefault();
      if (player.current) {
        ui.npTab = "lyrics";
        ui.nowPlaying = !ui.nowPlaying;
      }
    } else if (e.key === "f" && mod) {
      e.preventDefault();
      ui.nowPlaying = false;
      ui.searchOpen = true;
    } else if (e.key === "ArrowLeft" && e.altKey) nav.back();
    else if (e.key === "ArrowRight" && e.altKey) nav.forward();
  }
</script>

<svelte:window onkeydown={keys} onmouseup={(e) => (e.button === 3 ? nav.back() : e.button === 4 ? nav.forward() : null)} />
<svelte:document oncontextmenu={(e) => e.preventDefault()} />

{#if ui.mini}
  <MiniPlayer onExit={exitMini} />
{:else if ready}
  <div class="app" style:--playerbar={player.current ? "88px" : "0px"}>
    <div class="tint" style:opacity={player.current ? 1 : 0.6}></div>
    <Titlebar onPasteCookie={() => (cookieOpen = true)} />
    <main bind:this={main}>
      <div class="stack">
        {#key nav.serial}
          <div class="page" in:fly={{ x: nav.dir * 24, duration: 180, easing: cubicOut }} out:fly={{ duration: 90, easing: cubicOut }}>
            {#if nav.route.name === "home"}
              <Home />
            {:else if nav.route.name === "discover"}
              <Discover />
            {:else if nav.route.name === "settings"}
              <SettingsPage />
            {:else if nav.route.name === "search"}
              <Search q={nav.route.q} />
            {:else if nav.route.name === "library"}
              <Library tab={nav.route.tab} onPasteCookie={() => (cookieOpen = true)} />
            {:else if nav.route.name === "browse"}
              {#key nav.route.id}
                <Browse id={nav.route.id} hint={nav.route.hint} />
              {/key}
            {/if}
          </div>
        {/key}
      </div>
    </main>
    <PlayerBar onMini={enterMini} />
    <QueueDrawer />
    <NowPlaying />
    <ContextMenu />
    <Toast />
    <CookieDialog bind:open={cookieOpen} />
    {#if ui.searchOpen}<SearchPopup bar={nav.route.name === "home"} />{/if}
  </div>
{/if}

<style>
  .app {
    --page-pad-top: 76px;
    --page-pad-x: 40px;
    position: fixed;
    inset: 0;
  }
  .tint {
    position: absolute;
    left: 0;
    right: 0;
    top: 0;
    height: 420px;
    pointer-events: none;
    background:
      radial-gradient(70% 100% at 20% 0%, color-mix(in srgb, var(--c1) 85%, transparent), transparent 70%),
      radial-gradient(60% 90% at 85% 0%, color-mix(in srgb, var(--c2) 70%, transparent), transparent 70%);
    opacity: 1;
    transition: opacity 180ms ease-out;
  }
  main {
    position: absolute;
    top: 0;
    left: 0;
    right: 0;
    bottom: var(--playerbar);
    overflow-y: auto;
    overflow-x: hidden;
    scrollbar-gutter: stable;
    -webkit-mask-image: linear-gradient(to bottom, transparent 0, #000 48px);
    mask-image: linear-gradient(to bottom, transparent 0, #000 48px);
  }
  .stack {
    display: grid;
    min-height: 100%;
  }
  .page {
    grid-area: 1 / 1;
    min-width: 0;
    padding: var(--page-pad-top) var(--page-pad-x) 48px;
  }
</style>
