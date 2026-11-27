<script lang="ts">
  import { Compass, House, Library, LogIn, LogOut, Search, KeyRound, Settings } from "@lucide/svelte";
  import { api } from "$lib/api";
  import { nav } from "$lib/nav.svelte";
  import { ui } from "$lib/ui.svelte";
  import { pop, rise } from "$lib/spring";
  import Art from "./Art.svelte";

  let { onPasteCookie }: { onPasteCookie: () => void } = $props();

  const items = [
    { name: "home", label: "Home", icon: House },
    { name: "discover", label: "Discover", icon: Compass },
    { name: "search", label: "Search", icon: Search },
    { name: "library", label: "Library", icon: Library },
  ] as const;

  const activeIdx = $derived(Math.max(0, items.findIndex((i) => i.name === nav.route.name)));
  const onNav = $derived(items.some((i) => i.name === nav.route.name));
  let menuOpen = $state(false);
</script>

<aside class="sidebar">
  <div class="brand" data-tauri-drag-region>
    <div class="logo">
      <svg viewBox="0 0 24 24" width="18" height="18" fill="currentColor"><path d="M9 18.5a3 3 0 1 1-2-2.83V6.6c0-.7.48-1.3 1.16-1.46l9.5-2.2A1.5 1.5 0 0 1 19.5 4.4v10.1a3 3 0 1 1-2-2.83V7.9L9 9.86v8.64Z" /></svg>
    </div>
    <span>Music</span>
  </div>

  <nav>
    <div class="indicator" class:hidden={!onNav} style:transform="translateY({activeIdx * 44}px)"></div>
    {#each items as it}
      {@const Icon = it.icon}
      <button class="item" class:on={nav.route.name === it.name} onclick={() => nav.go({ name: it.name } as any)}>
        <Icon size={19} strokeWidth={nav.route.name === it.name ? 2.4 : 2} />
        <span>{it.label}</span>
      </button>
    {/each}
  </nav>

  <div class="spacer"></div>

  <button class="item set" class:on={nav.route.name === "settings"} onclick={() => nav.go({ name: "settings" })}>
    <Settings size={19} strokeWidth={nav.route.name === "settings" ? 2.4 : 2} />
    <span>Settings</span>
  </button>

  <div class="account">
    {#if ui.loggedIn}
      <button class="me" onclick={() => (menuOpen = !menuOpen)}>
        <div class="avatar"><Art src={ui.account?.photo} size={88} round /></div>
        <div class="who">
          <div class="name ellipsis">{ui.account?.name ?? "Signed in"}</div>
          <div class="handle ellipsis">{ui.account?.handle ?? ""}</div>
        </div>
      </button>
      {#if menuOpen}
        <div class="menu" in:pop={{ from: 0.9, preset: "snappy" }}>
          <button
            onclick={() => {
              menuOpen = false;
              api.logout();
            }}><LogOut size={15} /> Sign out</button
          >
        </div>
      {/if}
    {:else}
      <div in:rise|global>
        <button class="signin" onclick={() => api.login().catch((e) => ui.notify(String(e)))}>
          <LogIn size={16} /> Sign in
        </button>
        <button class="alt" onclick={onPasteCookie}><KeyRound size={13} /> Use cookie instead</button>
      </div>
    {/if}
  </div>
</aside>

<style>
  .sidebar {
    position: fixed;
    top: 0;
    left: 0;
    bottom: var(--playerbar);
    width: var(--sidebar);
    z-index: 40;
    display: flex;
    flex-direction: column;
    padding: 0 12px 16px;
    background: rgba(8, 8, 10, 0.6);
    border-right: 1px solid var(--line);
    backdrop-filter: blur(30px);
  }
  .brand {
    display: flex;
    align-items: center;
    gap: 10px;
    height: 64px;
    padding: 6px 10px 0;
    font-size: 19px;
    font-weight: 800;
    letter-spacing: -0.03em;
  }
  .brand * {
    pointer-events: none;
  }
  .logo {
    width: 30px;
    height: 30px;
    border-radius: 9px;
    display: grid;
    place-items: center;
    background: var(--accent);
    color: #0b0b0e;
  }
  nav {
    position: relative;
    margin-top: 8px;
  }
  .indicator {
    position: absolute;
    left: 0;
    right: 0;
    top: 0;
    height: 40px;
    border-radius: 10px;
    background: var(--surface-active);
    transition:
      transform 0.2s ease-out,
      opacity 0.15s ease-out;
  }
  .indicator.hidden {
    opacity: 0;
  }
  .item {
    position: relative;
    display: flex;
    align-items: center;
    gap: 14px;
    width: 100%;
    height: 40px;
    margin-bottom: 4px;
    padding: 0 12px;
    border-radius: 10px;
    font-size: 14.5px;
    font-weight: 560;
    color: var(--text-2);
    transition:
      color 0.15s ease-out,
      background 0.15s ease-out;
  }
  .item:hover {
    color: var(--text);
  }
  .item:active {
    background: var(--surface);
  }
  .item:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: -2px;
  }
  .item.on {
    color: var(--text);
  }
  .item.set {
    margin: 0 0 8px;
  }
  .item.set.on {
    background: var(--surface-active);
  }
  .spacer {
    flex: 1;
  }
  .account {
    position: relative;
  }
  .me {
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    padding: 8px;
    border-radius: 12px;
    text-align: left;
    transition: background 0.2s;
  }
  .me:hover {
    background: var(--surface);
  }
  .me:active {
    background: var(--surface-hover);
  }
  .me:focus-visible,
  .menu button:focus-visible,
  .signin:focus-visible,
  .alt:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }
  .avatar {
    width: 34px;
  }
  .who {
    min-width: 0;
  }
  .name {
    font-size: 13.5px;
    font-weight: 600;
  }
  .handle {
    font-size: 12px;
    color: var(--text-3);
  }
  .menu {
    position: absolute;
    bottom: 56px;
    left: 0;
    right: 0;
    padding: 6px;
    border-radius: 12px;
    background: rgba(28, 28, 33, 0.95);
    backdrop-filter: blur(20px);
    border: 1px solid var(--line);
    box-shadow: 0 16px 40px rgba(0, 0, 0, 0.5);
    transform-origin: bottom center;
  }
  .menu button {
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    padding: 9px 10px;
    border-radius: 8px;
    font-size: 13.5px;
  }
  .menu button:hover {
    background: var(--surface-hover);
  }
  .menu button:active {
    background: var(--surface-active);
  }
  .signin:hover {
    filter: brightness(0.92);
  }
  .signin:active {
    filter: brightness(0.82);
  }
  .signin {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    width: 100%;
    height: 40px;
    border-radius: 99px;
    background: var(--text);
    color: #0b0b0e;
    font-weight: 650;
    font-size: 14px;
  }
  .alt {
    min-height: 36px;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
    width: 100%;
    margin-top: 8px;
    font-size: 12px;
    color: var(--text-3);
  }
  .alt:hover {
    color: var(--text-2);
  }
</style>
