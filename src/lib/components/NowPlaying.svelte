<script lang="ts">
  import { ChevronDown, ListMusic, MicVocal } from "@lucide/svelte";
  import { fade } from "svelte/transition";
  import { cubicInOut } from "svelte/easing";
  import { img } from "$lib/api";
  import { nav } from "$lib/nav.svelte";
  import { player } from "$lib/player.svelte";
  import { presets, rise, springEase } from "$lib/spring";
  import { ui } from "$lib/ui.svelte";
  import Artists from "./Artists.svelte";
  import Controls from "./Controls.svelte";
  import FluidBackground from "./FluidBackground.svelte";
  import Lyrics from "./Lyrics.svelte";
  import QueueList from "./QueueList.svelte";
  import Scrubber from "./Scrubber.svelte";
  import Volume from "./Volume.svelte";

  // Shared-element morph: the artwork flies between the player bar thumbnail
  // and its big position here (FLIP), on a spring going in.
  function delta(node: HTMLElement) {
    const from = document.getElementById("bar-art")?.getBoundingClientRect();
    const to = node.getBoundingClientRect();
    if (!from || !to.width) return null;
    return { dx: from.left - to.left, dy: from.top - to.top, s: from.width / to.width };
  }
  function artIn(node: HTMLElement) {
    const d = delta(node);
    if (!d) return { duration: 0 };
    const { ms, ease } = springEase(presets.smooth);
    return {
      duration: ms,
      easing: ease,
      css: (_t: number, u: number) =>
        `transform-origin: 0 0; transform: translate(${d.dx * u}px, ${d.dy * u}px) scale(${1 - (1 - d.s) * u}); border-radius: ${14 + u * 20}px`,
    };
  }
  function artOut(node: HTMLElement) {
    const d = delta(node);
    if (!d) return { duration: 0 };
    return {
      duration: 380,
      easing: cubicInOut,
      css: (_t: number, u: number) =>
        `transform-origin: 0 0; transform: translate(${d.dx * u}px, ${d.dy * u}px) scale(${1 - (1 - d.s) * u})`,
    };
  }

  const cur = $derived(player.current);
  const tab = $derived(ui.npTab);

  function goAlbum() {
    if (cur?.album?.id) {
      ui.nowPlaying = false;
      nav.go({ name: "browse", id: cur.album.id });
    }
  }
</script>

{#if ui.nowPlaying}
  <div class="np" in:fade={{ duration: 260 }} out:fade={{ duration: 300, delay: 80 }}>
    <FluidBackground art={img(cur?.thumb, 240)} />

    <div class="top" data-tauri-drag-region>
      <button class="close press" onclick={() => (ui.nowPlaying = false)} aria-label="Close" in:rise|global={{ y: -10, delay: 120 }}>
        <ChevronDown size={22} />
      </button>
      <div class="tabs" in:rise|global={{ y: -10, delay: 160 }}>
        <div class="pill" style:transform="translateX({tab === 'lyrics' ? 0 : 100}%)"></div>
        <button class:on={tab === "lyrics"} onclick={() => (ui.npTab = "lyrics")}><MicVocal size={15} /> Lyrics</button>
        <button class:on={tab === "queue"} onclick={() => (ui.npTab = "queue")}><ListMusic size={15} /> Up next</button>
      </div>
    </div>

    <div class="body">
      <div class="left">
        <div class="art-slot">
          <div class="art-fly" in:artIn out:artOut>
            {#key cur?.thumb}
              <img
                class="art"
                class:paused={!player.snap.playing}
                src={img(cur?.thumb, 900)}
                alt=""
                in:fade={{ duration: 500 }}
              />
            {/key}
          </div>
        </div>
        <div class="meta" in:rise|global={{ delay: 140 }}>
          {#key cur?.id}
            <div class="title" in:rise|global={{ y: 8, preset: "snappy" }}>{cur?.title ?? "Not playing"}</div>
          {/key}
          <div class="sub">
            {#if cur}<Artists artists={cur.artists} fallback={cur.subtitle} />{/if}
            {#if cur?.album}
              <span class="dot">·</span>
              <button class="link" onclick={goAlbum}>{cur.album.name}</button>
            {/if}
          </div>
        </div>
        <div class="scrub" in:rise|global={{ delay: 180 }}><Scrubber big /></div>
        <div in:rise|global={{ delay: 220 }}><Controls big /></div>
        <div class="vol" in:rise|global={{ delay: 260 }}><Volume width={150} /></div>
      </div>

      <div class="right" in:rise|global={{ delay: 200, y: 24, blur: 8 }}>
        {#if tab === "lyrics"}
          <Lyrics item={cur} />
        {:else}
          <div class="qscroll"><QueueList dark /></div>
        {/if}
      </div>
    </div>
  </div>
{/if}

<style>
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
  .close {
    width: 38px;
    height: 38px;
    border-radius: 50%;
    display: grid;
    place-items: center;
    background: rgba(255, 255, 255, 0.1);
    backdrop-filter: blur(20px);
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
    backdrop-filter: blur(20px);
  }
  .tabs .pill {
    position: absolute;
    top: 4px;
    bottom: 4px;
    left: 4px;
    width: calc(50% - 4px);
    border-radius: 99px;
    background: rgba(255, 255, 255, 0.16);
    transition: transform var(--spring-snappy-ms) var(--spring-snappy);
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
    transition: color 0.2s;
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
    grid-template-columns: minmax(320px, 0.9fr) 1.1fr;
    gap: 5vw;
    padding: 2vh 6vw 4vh;
  }
  .left {
    display: flex;
    flex-direction: column;
    justify-content: center;
    min-width: 0;
    max-width: 460px;
    justify-self: end;
    width: 100%;
  }
  .art-slot {
    width: 100%;
    max-width: min(46vh, 460px);
    aspect-ratio: 1;
    margin: 0 auto 4vh 0;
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
    transition: transform var(--spring-bouncy-ms) var(--spring-bouncy);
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
    position: relative;
  }
  .qscroll {
    height: 100%;
    overflow-y: auto;
    padding-right: 8px;
    mask-image: linear-gradient(to bottom, transparent 0, #000 4%, #000 90%, transparent);
  }
  @media (max-width: 1000px) {
    .body {
      grid-template-columns: 1fr 1fr;
      gap: 3vw;
      padding: 2vh 3vw 3vh;
    }
  }
</style>
