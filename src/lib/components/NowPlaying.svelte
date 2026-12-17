<script lang="ts">
  import { ChevronDown, ListMusic, MicVocal } from "@lucide/svelte";
  import { settings } from "$lib/settings.svelte";
  import { fade } from "svelte/transition";
  import { cubicOut } from "svelte/easing";
  import { api, img } from "$lib/api";
  import { nav } from "$lib/nav.svelte";
  import { player } from "$lib/player.svelte";
  import { ui, mac } from "$lib/ui.svelte";
  import Artists from "./Artists.svelte";
  import Controls from "./Controls.svelte";
  import FluidBackground from "./FluidBackground.svelte";
  import Lyrics from "./Lyrics.svelte";
  import QueueList from "./QueueList.svelte";
  import Scrubber from "./Scrubber.svelte";
  import Volume from "./Volume.svelte";

  // Closed: once the fade is done, let the web view drop the art and images it decoded for it.
  let wasOpen = false;
  $effect(() => {
    const open = ui.nowPlaying;
    if (wasOpen && !open) setTimeout(() => api.trimMemory().catch(() => {}), 500);
    wasOpen = open;
  });

  // Short ease-out fade and nudge.
  function enter(_n: Element, { y = 10, delay = 0, duration = 200 }: { y?: number; delay?: number; duration?: number } = {}) {
    return { delay: settings.s.reduceMotion ? 0 : delay, duration: settings.s.reduceMotion ? 0 : duration, easing: cubicOut, css: (t: number, u: number) => `opacity: ${t}; transform: translateY(${u * y}px)` };
  }

  // Shared-element morph: the artwork flies between the player bar thumbnail
  // and its big position here (FLIP).
  function delta(node: HTMLElement) {
    const from = document.querySelectorAll("#bar-art").item(document.querySelectorAll("#bar-art").length - 1)?.getBoundingClientRect();
    const to = node.getBoundingClientRect();
    if (!from || !to.width) return null;
    return { dx: from.left - to.left, dy: from.top - to.top, s: from.width / to.width };
  }
  function artIn(node: HTMLElement) {
    const d = delta(node);
    if (!d || settings.s.reduceMotion) return { duration: 0 };
    return {
      duration: 300,
      easing: cubicOut,
      css: (_t: number, u: number) =>
        `transform-origin: 0 0; transform: translate(${d.dx * u}px, ${d.dy * u}px) scale(${1 - (1 - d.s) * u})`,
    };
  }
  function artOut(node: HTMLElement) {
    const d = delta(node);
    if (!d || settings.s.reduceMotion) return { duration: 0 };
    return {
      duration: 200,
      easing: cubicOut,
      css: (_t: number, u: number) =>
        `transform-origin: 0 0; transform: translate(${d.dx * u}px, ${d.dy * u}px) scale(${1 - (1 - d.s) * u})`,
    };
  }

  let artWidth = $state(0);
  const cur = $derived(player.current);
  const tab = $derived(ui.npTab);

  function goAlbum() {
    if (!cur?.album?.name) return;
    ui.nowPlaying = false;
    nav.go(cur.album.id ? { name: "browse", id: cur.album.id } : { name: "search", q: cur.album.name });
  }
</script>

{#if ui.nowPlaying}
  <div class="np" class:reduced={settings.s.reduceMotion} in:fade={{ duration: settings.s.reduceMotion ? 0 : 280 }} out:fade={{ duration: settings.s.reduceMotion ? 0 : 200 }}>
    <FluidBackground art={cur?.thumb ?? ""} />

    <div class="top" class:mac data-tauri-drag-region>
      <button class="close press" onclick={() => (ui.nowPlaying = false)} aria-label="Close" in:enter|global={{ y: -8, delay: 20 }}>
        <ChevronDown size={22} />
      </button>
      <div class="tabs" in:enter|global={{ y: -8, delay: 40 }}>
        <div class="pill" style:transform="translateX({tab === 'lyrics' ? 0 : 100}%)"></div>
        <button class:on={tab === "lyrics"} onclick={() => (ui.npTab = "lyrics")}><MicVocal size={15} /> Lyrics</button>
        <button class:on={tab === "queue"} onclick={() => (ui.npTab = "queue")}><ListMusic size={15} /> Up next</button>
      </div>
    </div>

    <div class="body">
      <div class="left">
        <div class="art-slot" bind:clientWidth={artWidth}>
          <div class="art-fly" in:artIn out:artOut>
            {#key cur?.thumb}
                <img
                  class="art"
                  class:paused={!player.snap.playing}
                  src={img(cur?.thumb, Math.min(900, Math.ceil((artWidth || 460) * devicePixelRatio)))}
                  loading="eager"
                  decoding="async"
                  alt=""
                  in:fade={{ duration: settings.s.reduceMotion ? 0 : 200 }}
                />
            {/key}
          </div>
        </div>
        <div class="meta" in:enter|global={{ delay: 40 }}>
          {#key cur?.id}
            <div class="title" in:enter|global={{ y: 6, duration: 180 }}>{cur?.title ?? "Not playing"}</div>
          {/key}
          <div class="sub">
            {#if cur}<Artists artists={cur.artists} fallback={cur.subtitle} />{/if}
            {#if cur?.album?.name}
              <span class="dot">·</span>
              <button class="link" onclick={goAlbum}>{cur.album.name}</button>
            {/if}
          </div>
        </div>
        <div class="scrub" in:enter|global={{ delay: 50 }}><Scrubber big /></div>
        <div in:enter|global={{ delay: 60 }}><Controls big /></div>
        <div class="vol" in:enter|global={{ delay: 60 }}><Volume width={150} /></div>
      </div>

      <div class="right" in:enter|global={{ delay: 40, y: 16 }}>
        <!-- Kept mounted (just hidden) so switching back doesn't refetch or remount. -->
        <div class="pane" class:hide={tab !== "lyrics"}><Lyrics item={cur} visible={ui.nowPlaying && tab === "lyrics"} /></div>
        {#if tab !== "lyrics"}
          <div class="pane"><QueueList dark /></div>
        {/if}
      </div>
    </div>
  </div>
{/if}

<style>
  .np.reduced :global(*) {
    transition-duration: 0ms !important;
  }
  .np {
    position: fixed;
    inset: 0;
    z-index: 65;
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }
  .top {
    position: relative;
    z-index: 2;
    display: flex;
    align-items: center;
    justify-content: space-between;
    height: 64px;
    padding: 10px 150px 0 24px;
  }
  /* Traffic lights on the left instead of window buttons on the right. */
  .top.mac {
    padding: 10px 24px 0 86px;
  }
  .close {
    width: 38px;
    height: 38px;
    border-radius: 50%;
    display: grid;
    place-items: center;
    background: rgba(255, 255, 255, 0.1);
  }
  .close:hover {
    background: rgba(255, 255, 255, 0.18);
  }
  .tabs {
    position: relative;
    display: grid;
    grid-template-columns: 1fr 1fr;
    padding: 4px;
    border-radius: 99px;
    background: rgba(0, 0, 0, 0.22);
  }
  .tabs .pill {
    position: absolute;
    top: 4px;
    bottom: 4px;
    left: 4px;
    width: calc(50% - 4px);
    border-radius: 99px;
    background: rgba(255, 255, 255, 0.16);
    transition: transform 200ms ease-out;
  }
  .tabs button {
    position: relative;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 7px;
    padding: 7px 16px;
    font-size: 13px;
    font-weight: 600;
    color: var(--text-2);
  }
  .tabs button:hover {
    color: var(--text);
  }
  .tabs button:active {
    opacity: 0.8;
  }
  .tabs button:focus-visible,
  .close:focus-visible {
    outline: 2px solid color-mix(in srgb, var(--accent) 70%, transparent);
  }
  .close:active {
    background: rgba(255, 255, 255, 0.24);
  }
  .tabs button.on {
    color: var(--text);
  }
  .body {
    position: relative;
    z-index: 1;
    flex: 1;
    min-height: 0;
    display: grid;
    grid-template-columns: minmax(300px, 0.9fr) minmax(0, 1.1fr);
    gap: 5vw;
    padding: 2vh 6vw 4vh;
  }
  .left {
    display: flex;
    flex-direction: column;
    justify-content: center;
    min-width: 0;
    min-height: 0;
    max-width: 460px;
    justify-self: end;
    width: 100%;
  }
  .art-slot {
    /* Height follows the window so the controls below never get pushed into the column's edge. */
    width: min(100%, 460px, max(140px, calc(100vh - 400px)));
    aspect-ratio: 1;
    flex-shrink: 0;
    margin: 0 auto 3vh 0;
  }
  .art-fly {
    width: 100%;
    height: 100%;
    border-radius: 14px;
    overflow: hidden;
    display: grid;
    box-shadow: 0 30px 80px rgba(0, 0, 0, 0.5);
  }
  .art {
    grid-area: 1/1;
    width: 100%;
    height: 100%;
    object-fit: cover;
    transition: transform 200ms ease-out;
  }
  .art.paused {
    transform: scale(0.9);
  }
  .meta {
    margin-bottom: 18px;
  }
  .title {
    font-size: clamp(22px, 2.3vw, 30px);
    font-weight: 780;
    letter-spacing: -0.025em;
    line-height: 1.15;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
    overflow-wrap: anywhere;
  }
  .sub {
    margin-top: 6px;
    font-size: 16px;
    color: var(--text-2);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .sub .dot {
    margin: 0 6px;
  }
  .sub .link {
    font-size: inherit;
    color: inherit;
  }
  .scrub {
    margin-bottom: 14px;
  }
  .vol {
    display: flex;
    justify-content: center;
    margin-top: 18px;
  }
  .right {
    min-height: 0;
    min-width: 0;
    position: relative;
  }
  .pane {
    position: absolute;
    inset: 0;
    min-width: 0;
  }
  .pane.hide {
    display: none;
  }
  @media (max-width: 1000px) {
    .body {
      grid-template-columns: 1fr 1fr;
      gap: 3vw;
      padding: 2vh 3vw 3vh;
    }
  }
</style>
