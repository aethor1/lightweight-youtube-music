<script lang="ts">
  import { onMount } from "svelte";
  import { listen } from "@tauri-apps/api/event";
  import { api, type DownloadEvt, type Settings, type Vibe } from "$lib/api";
  import { player } from "$lib/player.svelte";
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

  let fonts = $state<string[]>([]);
  // While dragging the size slider; saved on release.
  let sizeDraft = $state<number | null>(null);

  onMount(() => {
    settings.load();
    refreshSize();
    api.lyricFonts().then((f) => (fonts = f)).catch(() => {});
    const un = listen<DownloadEvt>("download", ({ payload }) => {
      if (payload.state === "done" || payload.state === "removed") refreshSize();
    });
    return () => { un.then((f) => f()); };
  });

  type BoolKey = { [K in keyof Settings]: Settings[K] extends boolean ? K : never }[keyof Settings];
  type Toggle = { key: BoolKey; label: string; desc: string };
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

  const overlayToggle: Toggle = {
    key: "lyricsOverlay", label: "Show lyrics over other apps",
    desc: `The song's current line, lit word by word as it's sung, over every app${mac ? ", full-screen ones too" : ""}. Needs synced lyrics.`,
  };
  const matchToggle: Toggle = {
    key: "lyricsMatchSong", label: "Match the song",
    desc: "Color follows the album art. Font, style and effect follow the lyrics' mood. Your picks below are used when the mood isn't clear.",
  };
  let vibe = $state<Vibe | null>(null);
  $effect(() => {
    const id = player.current?.id;
    vibe = null;
    if (!id || !settings.s.lyricsMatchSong) return;
    let live = true;
    api.songVibe().then((v) => live && (vibe = v)).catch(() => {});
    return () => { live = false; };
  });
  const look = $derived({
    font: vibe?.font ?? settings.s.lyricsFont,
    color: vibe?.color ?? settings.s.lyricsColor,
    style: vibe?.style ?? settings.s.lyricsStyle,
    effect: vibe?.effect ?? settings.s.lyricsEffect,
  });
  type Choice = { id: string; label: string; key: "lyricsStyle" | "lyricsEffect" | "lyricsPosition"; options: [string, string][] };
  const choices: Choice[] = [
    { id: "ly-style", label: "Style", key: "lyricsStyle", options: [["regular", "Regular"], ["bold", "Bold"], ["italic", "Italic"], ["bold-italic", "Bold italic"]] },
    { id: "ly-effect", label: "Effect", key: "lyricsEffect", options: [["glow", "Glow"], ["shadow", "Shadow"], ["outline", "Outline"], ["box", "Dark box"], ["none", "None"]] },
    { id: "ly-place", label: "Position", key: "lyricsPosition", options: [["random", "Random, near the corners"], ["top-left", "Top left"], ["top-right", "Top right"], ["bottom-left", "Bottom left"], ["bottom-right", "Bottom right"], ["bottom", "Bottom center"]] },
  ];

  // Preview of the overlay: a sample line, its first words lit, replayed when a setting changes.
  const SAMPLE = "Sometimes, you wait a little while".split(" ");
  const LIT = 4;
  const fam = (f: string) => (f ? `"${f}", system-ui` : "system-ui");
  /** The glow effect's sung colour: the chosen one, mostly white. */
  function tint(hex: string) {
    if (!/^#[0-9a-f]{6}$/i.test(hex)) return "#fff";
    const n = parseInt(hex.slice(1), 16);
    const m = (c: number) => Math.round(c + (255 - c) * 0.85);
    return `rgb(${m(n >> 16)}, ${m((n >> 8) & 255)}, ${m(n & 255)})`;
  }
  const previewKey = $derived(
    [look.font, look.color, look.style, look.effect, settings.s.lyricsPosition].join("|"),
  );

  let fontsOpen = $state(false);
  function pickFont(f: string) {
    fontsOpen = false;
    choose("lyricsFont", f);
  }
  /** Centres the chosen font in the list as it opens (the list only, not the page). */
  function reveal(node: HTMLElement, chosen: boolean) {
    const list = node.parentElement;
    if (chosen && list) list.scrollTop = node.offsetTop - (list.clientHeight - node.offsetHeight) / 2;
  }

  // Right-clicking the overlay button lands here: scroll to its section once the page has settled.
  $effect(() => {
    const id = ui.jumpTo;
    if (!id) return;
    const t = setTimeout(() => {
      document.getElementById(id)?.scrollIntoView({ behavior: settings.s.reduceMotion ? "auto" : "smooth", block: "start" });
      ui.jumpTo = null;
    }, 150);
    return () => clearTimeout(t);
  });

  async function choose<K extends keyof Settings>(k: K, v: Settings[K]) {
    try {
      await settings.set(k, v);
    } catch (e) {
      ui.notify(String(e));
      await settings.load();
    }
  }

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

  async function flip(k: BoolKey) {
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

<svelte:window
  onclick={(e) => fontsOpen && !(e.target as Element).closest(".fontpick") && (fontsOpen = false)}
  onkeydown={(e) => fontsOpen && e.key === "Escape" && (fontsOpen = false)} />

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

  <section id="lyrics-overlay">
    <h2>Lyrics overlay</h2>
    <div class="card">
      {@render toggleRow(overlayToggle)}
      {@render toggleRow(matchToggle)}
      <div class="preview" aria-hidden="true">
        {#key previewKey}
          <p class="line fx-{look.effect}" class:still={settings.s.reduceMotion}
            style:--ink={look.color} style:--tint={tint(look.color)}
            style:--size="{sizeDraft ?? settings.s.lyricsSize}px" style:--tilt={settings.s.lyricsPosition === "random" ? "-3deg" : "0deg"}
            style:font-family={fam(look.font)}
            style:font-weight={look.style.includes("bold") ? 700 : 400}
            style:font-style={look.style.includes("italic") ? "italic" : "normal"}>
            {#each SAMPLE as w, i (i)}<span class="w" class:lit={i < LIT} style:--d="{0.6 + i * 0.35}s">{w}</span>{" "}{/each}
          </p>
        {/key}
      </div>
      <div class="row">
        <label class="label" for="ly-size">Size</label>
        <div class="ctl">
          <input id="ly-size" type="range" min="16" max="96" step="2" value={settings.s.lyricsSize}
            oninput={(e) => (sizeDraft = +e.currentTarget.value)}
            onchange={(e) => { sizeDraft = null; choose("lyricsSize", +e.currentTarget.value); }} />
          <span class="val">{sizeDraft ?? settings.s.lyricsSize} pt</span>
        </div>
      </div>
      <div class="row">
        <span class="label" id="lbl-font">Font</span>
        <div class="fontpick">
          <button class="fontbtn" aria-haspopup="listbox" aria-expanded={fontsOpen} aria-labelledby="lbl-font"
            style:font-family={fam(settings.s.lyricsFont)} onclick={() => (fontsOpen = !fontsOpen)}>{settings.s.lyricsFont || "System"}</button>
          {#if fontsOpen}
            <div class="fontlist" role="listbox" aria-labelledby="lbl-font">
              {#each ["", ...fonts] as f (f)}
                <button role="option" aria-selected={f === settings.s.lyricsFont} title={f || "System"} style:font-family={fam(f)}
                  use:reveal={f === settings.s.lyricsFont} onclick={() => pickFont(f)}>{f || "System"}</button>
              {/each}
            </div>
          {/if}
        </div>
      </div>
      <div class="row">
        <label class="label" for="ly-color">Color</label>
        <input id="ly-color" type="color" value={settings.s.lyricsColor} onchange={(e) => choose("lyricsColor", e.currentTarget.value)} />
      </div>
      {#each choices as c (c.id)}
        <div class="row">
          <label class="label" for={c.id}>{c.label}</label>
          <select id={c.id} value={settings.s[c.key]} onchange={(e) => choose(c.key, e.currentTarget.value)}>
            {#each c.options as [v, l] (v)}<option value={v}>{l}</option>{/each}
          </select>
        </div>
      {/each}
    </div>
  </section>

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
  .ctl {
    display: flex;
    align-items: center;
    gap: 12px;
  }
  .ctl input {
    width: 180px;
    accent-color: var(--accent);
  }
  .val {
    min-width: 44px;
    font-size: 13px;
    color: var(--text-2);
    text-align: right;
  }
  .preview {
    display: flex;
    align-items: center;
    justify-content: center;
    min-height: 150px;
    margin: 0 18px 14px;
    padding: 28px 20px;
    border-radius: 10px;
    background: radial-gradient(ellipse at 50% 20%, #2c3340, #12151a);
    overflow: hidden;
  }
  .line {
    --o: calc(var(--size) * 0.06);
    margin: 0;
    max-width: 100%;
    text-align: center;
    font-size: var(--size);
    line-height: 1.25;
    color: var(--ink);
    transform: rotate(var(--tilt));
    animation: rise 0.6s ease-out backwards;
  }
  .w.lit {
    animation: light-dim 0.3s ease-out backwards;
    animation-delay: var(--d);
  }
  .line:not(.fx-glow) .w:not(.lit) {
    opacity: 0.45;
  }
  .fx-glow {
    text-shadow: 0 0 1px var(--ink), 0 0 2px var(--ink), 0 0 calc(var(--size) * 0.25) var(--ink);
  }
  .fx-glow .w.lit {
    color: var(--tint);
    animation-name: light-glow;
  }
  .fx-shadow {
    text-shadow: calc(var(--size) / 14) calc(var(--size) / 14) 0 rgba(0, 0, 0, 0.85);
  }
  .fx-outline {
    text-shadow:
      var(--o) 0 0 #000, calc(-1 * var(--o)) 0 0 #000, 0 var(--o) 0 #000, 0 calc(-1 * var(--o)) 0 #000,
      var(--o) var(--o) 0 #000, calc(-1 * var(--o)) var(--o) 0 #000, var(--o) calc(-1 * var(--o)) 0 #000, calc(-1 * var(--o)) calc(-1 * var(--o)) 0 #000;
  }
  .fx-box {
    padding: 0.2em 0.45em;
    background: rgba(0, 0, 0, 0.55);
  }
  .still,
  .still .w {
    animation: none;
  }
  @keyframes rise {
    from {
      opacity: 0;
      transform: translateY(calc(var(--size) * 0.5)) rotate(var(--tilt));
    }
  }
  @keyframes light-glow {
    from {
      color: var(--ink);
    }
  }
  @keyframes light-dim {
    from {
      opacity: 0.45;
    }
  }
  .fontpick {
    position: relative;
  }
  .fontbtn {
    max-width: 240px;
    height: 36px;
    padding: 0 12px;
    border-radius: 8px;
    border: 1px solid var(--line);
    background: var(--surface-hover);
    font-size: 17px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .fontlist {
    position: absolute;
    top: calc(100% + 6px);
    right: 0;
    z-index: 20;
    width: 300px;
    max-height: 340px;
    overflow-y: auto;
    padding: 6px;
    border: 1px solid var(--line);
    border-radius: 12px;
    background: var(--bg-raised);
    box-shadow: 0 12px 32px #0006;
  }
  .fontlist button {
    display: block;
    width: 100%;
    padding: 7px 10px;
    border-radius: 7px;
    text-align: left;
    font-size: 18px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .fontlist button:hover {
    background: var(--surface-hover);
  }
  .fontlist button[aria-selected="true"] {
    color: var(--accent);
  }
  select {
    max-width: 240px;
    height: 34px;
    padding: 0 10px;
    border-radius: 8px;
    border: 1px solid var(--line);
    background: var(--surface-hover);
    color: inherit;
    font: inherit;
    font-size: 13.5px;
  }
  input[type="color"] {
    width: 44px;
    height: 30px;
    padding: 0;
    border: none;
    background: none;
    cursor: pointer;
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
