<script lang="ts">
  import { onMount } from "svelte";
  import { listen } from "@tauri-apps/api/event";
  import { api, type DownloadEvt, type Settings } from "$lib/api";
  import { settings } from "$lib/settings.svelte";
  import { ui, mac } from "$lib/ui.svelte";
  import { clearBrowseCache } from "$lib/nav.svelte";
  import { clearLyricsCache } from "$lib/components/Lyrics.svelte";
  import Art from "$lib/components/Art.svelte";

  let size = $state<number | null>(null);
  let confirmRemove = $state(false);
  let removing = $state(false);
  let clearing = $state(false);
  let saving = $state(false);

  onMount(() => {
    settings.load();
    refreshSize();
    const un = listen<DownloadEvt>("download", ({ payload }) => {
      if (payload.state === "done" || payload.state === "removed") refreshSize();
    });
    return () => { un.then((f) => f()); };
  });

  type Toggle = { key: keyof Settings; label: string; desc: string };
  const sections: { title: string; toggles: Toggle[] }[] = [
    // The Spotify reader ships in the macOS build only.
    ...(mac ? [{ title: "Library", toggles: [
      { key: "spotifyLibrary", label: "Use Spotify instead of YouTube Music", desc: "Library shows your Spotify playlists and liked songs. Songs still play from YouTube Music." } as Toggle,
    ] }] : []),
    { title: "Keyboard", toggles: [
      { key: "globalHotkeys", label: "System-wide hotkeys", desc: "Ctrl+Alt+Space and Ctrl+Alt+Left / Right work in the background." },
      { key: "inAppShortcuts", label: "Keyboard shortcuts in the app", desc: "Use Space, Ctrl+K, Ctrl+L and Shift+Left / Right while the app is focused." },
    ] },
    { title: "Startup & window", toggles: [
      { key: "launchAtStartup", label: "Launch at startup", desc: "Open Music in the tray when you sign in to your computer." },
      { key: "startMinimized", label: "Start minimized to tray", desc: "Keep the window hidden until you open it from the tray." },
      { key: "closeToTray", label: "Close button hides to tray", desc: "Keep Music running when you close the window. Turn off to quit instead." },
    ] },
    { title: "Playback", toggles: [
      { key: "autoplayRadio", label: "Autoplay similar songs when the queue ends", desc: "Keep listening with songs based on your queue." },
      { key: "prewarmNext", label: "Get the next song ready in advance", desc: "Prepare the next song and songs you hover over for faster playback." },
    ] },
    { title: "Look", toggles: [
      { key: "accentFromArt", label: "Accent follows album art", desc: "Use colors from the current album cover throughout the app." },
      { key: "reduceMotion", label: "Reduce motion", desc: "Minimize animations and transitions." },
      { key: "showGreeting", label: "Show greeting on Home", desc: "Show a greeting above your music on Home." },
      { key: "minimalist", label: "Minimalist", desc: "Home shows just your playlists. Recommendations move to Discover." },
    ] },
  ];
  const nowToggle: Toggle = {
    key: "nowEndpoint", label: "Share now playing with desktop widgets",
    desc: "Let the dockbar widget read playback and lyrics at http://127.0.0.1:47831/now.",
  };

  async function refreshSize() {
    try {
      size = await api.downloadsSize();
    } catch (e) {
      ui.notify(String(e));
    }
  }

  function formatSize(bytes: number | null) {
    if (bytes === null) return "Loading...";
    if (bytes < 1024) return `${bytes} B`;
    const units = ["KB", "MB", "GB", "TB"];
    let n = bytes / 1024;
    let i = 0;
    while (n >= 1024 && i < units.length - 1) { n /= 1024; i++; }
    return `${n.toFixed(1)} ${units[i]}`;
  }

  async function removeAll() {
    removing = true;
    try {
      await api.removeAllDownloads();
      confirmRemove = false;
      ui.notify("Downloads removed");
    } catch (e) {
      ui.notify(String(e));
    } finally {
      await refreshSize();
      removing = false;
    }
  }

  async function clearCache() {
    clearing = true;
    try {
      await api.clearCache();
      clearBrowseCache();
      clearLyricsCache();
      ui.notify("Cache cleared");
    } catch (e) {
      ui.notify(String(e));
    } finally {
      clearing = false;
    }
  }

  async function flip(k: keyof Settings) {
    saving = true;
    try {
      await settings.set(k, !settings.s[k]);
    } catch (e) {
      ui.notify(String(e));
      await settings.load();
    } finally {
      saving = false;
    }
  }
</script>

{#snippet toggleRow(t: Toggle)}
  <div class="row">
    <div class="txt">
      <div class="label" id="lbl-{t.key}">{t.label}</div>
      <div class="desc" id="desc-{t.key}">{t.desc}</div>
    </div>
    <button class="switch" role="switch" aria-checked={settings.s[t.key]} aria-labelledby="lbl-{t.key}" aria-describedby="desc-{t.key}" disabled={saving} onclick={() => flip(t.key)}>
      <span class="knob"></span>
    </button>
  </div>
{/snippet}

<div class="settings">
  <h1>Settings</h1>

  {#each sections as section (section.title)}
    <section>
      <h2>{section.title}</h2>
      <div class="card">
        {#each section.toggles as t (t.key)}
          {@render toggleRow(t)}
        {/each}
      </div>
    </section>
  {/each}

  <section>
    <h2>Data & widgets</h2>
    <div class="card">
      <div class="row">
        <div class="txt">
          <div class="label">Downloads: {formatSize(size)}</div>
          <div class="desc">Remove songs saved for offline listening.</div>
        </div>
        {#if confirmRemove}
          <div class="confirm" role="group" aria-label="Remove all downloads?">
            <span>Remove all?</span>
            <button class="btn" disabled={removing} onclick={removeAll}>Yes</button>
            <button class="btn" disabled={removing} onclick={() => (confirmRemove = false)}>Cancel</button>
          </div>
        {:else}
          <button class="btn" onclick={() => (confirmRemove = true)}>Remove all downloads</button>
        {/if}
      </div>
      {@render toggleRow(nowToggle)}
      <div class="row">
        <div class="txt">
          <div class="label">Clear cache</div>
          <div class="desc">Clear saved browse pages and lyrics.</div>
        </div>
        <button class="btn" disabled={clearing} onclick={clearCache}>Clear cache</button>
      </div>
    </div>
  </section>

  <section>
    <h2>Account</h2>
    <div class="card">
      <div class="row">
        {#if ui.loggedIn}
          <div class="who">
            <div class="avatar"><Art src={ui.account?.photo} size={88} round /></div>
            <div class="txt">
              <div class="label ellipsis">{ui.account?.name ?? "Signed in"}</div>
              {#if ui.account?.handle}<div class="desc ellipsis">{ui.account.handle}</div>{/if}
            </div>
          </div>
          <button class="btn" onclick={() => api.logout().catch((e) => ui.notify(String(e)))}>Sign out</button>
        {:else}
          <div class="txt">
            <div class="label">Not signed in</div>
            <div class="desc">Sign in to see your library and make playlists.</div>
          </div>
          <button class="btn" onclick={() => api.login().catch((e) => ui.notify(String(e)))}>Sign in</button>
        {/if}
      </div>
    </div>
  </section>
</div>

<style>
  .settings {
    max-width: 640px;
  }
  h1 {
    margin: 0 0 28px;
    font-size: 36px;
    font-weight: 800;
    letter-spacing: -0.03em;
  }
  h2 {
    margin: 0 0 10px;
    font-size: 14px;
    font-weight: 600;
    color: var(--text-2);
  }
  section {
    margin-bottom: 30px;
  }
  .card {
    border-radius: 14px;
    background: var(--surface);
    border: 1px solid var(--line);
  }
  .row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 20px;
    padding: 14px 18px;
    min-height: 64px;
  }
  .row + .row {
    border-top: 1px solid var(--line);
  }
  .txt {
    min-width: 0;
  }
  .confirm {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-shrink: 0;
    font-size: 13px;
  }
  button:disabled {
    opacity: 0.5;
    cursor: default;
  }
  .who {
    display: flex;
    align-items: center;
    gap: 12px;
    min-width: 0;
  }
  .avatar {
    width: 38px;
    flex-shrink: 0;
  }
  .label {
    font-size: 14.5px;
    font-weight: 560;
  }
  .desc {
    margin-top: 2px;
    font-size: 13px;
    line-height: 1.4;
    color: var(--text-2);
  }
  .switch {
    position: relative;
    flex-shrink: 0;
    width: 44px;
    height: 26px;
    border-radius: 99px;
    background: rgba(255, 255, 255, 0.16);
    transition: background 0.15s ease-out;
  }
  .switch:hover {
    background: rgba(255, 255, 255, 0.22);
  }
  .switch:active .knob {
    width: 24px;
  }
  .switch[aria-checked="true"] {
    background: var(--accent);
  }
  .switch[aria-checked="true"]:hover {
    filter: brightness(1.08);
  }
  .switch:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 3px;
  }
  .knob {
    position: absolute;
    top: 3px;
    left: 3px;
    width: 20px;
    height: 20px;
    border-radius: 99px;
    background: #fff;
    transition:
      transform 0.15s ease-out,
      width 0.1s ease-out;
  }
  .switch[aria-checked="true"] .knob {
    transform: translateX(18px);
  }
  .switch[aria-checked="true"]:active .knob {
    transform: translateX(16px);
  }
  .btn {
    flex-shrink: 0;
    height: 36px;
    padding: 0 18px;
    border-radius: 99px;
    border: 1px solid rgba(255, 255, 255, 0.14);
    font-size: 13.5px;
    font-weight: 600;
    transition: background 0.15s ease-out;
  }
  .btn:hover {
    background: var(--surface-hover);
  }
  .btn:active {
    background: var(--surface-active);
  }
  .btn:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }
</style>
