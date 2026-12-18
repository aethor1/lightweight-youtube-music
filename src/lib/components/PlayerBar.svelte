<script lang="ts">
  import { Captions, Heart, ListMusic, MicVocal, PictureInPicture2 } from "@lucide/svelte";
  import { likes } from "$lib/likes.svelte";
  import { settings } from "$lib/settings.svelte";
  import { player } from "$lib/player.svelte";
  import { fly } from "svelte/transition";
  import { cubicOut } from "svelte/easing";
  import { ui, mac } from "$lib/ui.svelte";
  import { nav } from "$lib/nav.svelte";
  import Art from "./Art.svelte";
  import Artists from "./Artists.svelte";
  import Controls from "./Controls.svelte";
  import Scrubber from "./Scrubber.svelte";
  import Volume from "./Volume.svelte";

  let { onMini }: { onMini: () => void } = $props();
  const cur = $derived(player.current);
  $effect(() => {
    if (likes.can(cur)) likes.check(cur.id);
  });

  function songSlide(_node: Element, { incoming }: { incoming: boolean }) {
    const x = (incoming ? 1 : -1) * player.dir * 20;
    return { duration: settings.s.reduceMotion ? 0 : 200, easing: cubicOut,
      css: (t: number, u: number) => `opacity: ${t}; transform: translateX(${u * x}px)` };
  }

  const overlay = $derived(settings.s.lyricsOverlay);
  function flipOverlay() {
    settings.set("lyricsOverlay", !overlay).catch((e) => ui.notify(String(e)));
  }
  function overlayOptions(e: MouseEvent) {
    e.preventDefault();
    ui.nowPlaying = false;
    ui.jumpTo = "lyrics-overlay";
    nav.go({ name: "settings" });
  }

  function openNp(tab: "lyrics" | "queue" = "lyrics") {
    if (!cur) return;
    ui.npTab = tab;
    ui.nowPlaying = true;
  }
</script>

{#if cur}
<footer class="bar" transition:fly={{ y: 88, duration: settings.s.reduceMotion ? 0 : 180, easing: cubicOut }}>
  <div class="left">
    {#key cur.id}
      <div class="song" in:songSlide|global={{ incoming: true }} out:songSlide|global={{ incoming: false }}>
      <button class="art" class:hidden={ui.nowPlaying} onclick={() => openNp()} aria-label="Open now playing">
        <Art src={cur.thumb} size={160} radius={8} id="bar-art" />
        <span class="expand"></span>
      </button>
        <div class="meta">
          <button class="title ellipsis" onclick={() => openNp()}>{cur.title}</button>
          <div class="sub ellipsis"><Artists artists={cur.artists} fallback={cur.subtitle} /></div>
        </div>
      </div>
    {/key}
  </div>

  <div class="center">
    <Controls />
    <Scrubber />
  </div>

  <div class="right">
    {#if likes.can(cur)}
      {@const on = likes.of(cur) === "LIKE"}
      <button class="icon press" class:on onclick={() => likes.set(cur, on ? "INDIFFERENT" : "LIKE")} title={on ? "Remove from Liked music" : "Like"} aria-pressed={on}>
        <Heart size={18} fill={on ? "currentColor" : "none"} />
      </button>
    {/if}
    <button class="icon press" class:on={ui.nowPlaying && ui.npTab === "lyrics"} onclick={() => (ui.nowPlaying && ui.npTab === "lyrics" ? (ui.nowPlaying = false) : openNp("lyrics"))} title="Lyrics">
      <MicVocal size={18} />
    </button>
    {#if mac}
      <button class="icon press" class:on={overlay} onclick={flipOverlay} oncontextmenu={overlayOptions} title={`${overlay ? "Hide" : "Show"} lyrics over other apps (right-click to customize)`} aria-pressed={overlay}>
        <Captions size={18} />
      </button>
    {/if}
    <button class="icon press" class:on={ui.queue} onclick={() => (ui.queue = !ui.queue)} title="Queue">
      <ListMusic size={18} />
    </button>
    <Volume />
    <button class="icon press" onclick={onMini} title="Mini player">
      <PictureInPicture2 size={18} />
    </button>
  </div>
</footer>
{/if}

<style>
  .bar {
    position: absolute;
    left: 0;
    right: 0;
    bottom: 0;
    z-index: 60;
    height: 88px;
    display: grid;
    grid-template-columns: minmax(200px, 1fr) minmax(380px, 1.4fr) minmax(200px, 1fr);
    align-items: center;
    gap: 20px;
    padding: 0 20px;
    background: var(--bg-raised);
    border-top: 1px solid var(--line);
  }
  .left { display: grid; min-width: 0; }
  .song {
    grid-area: 1 / 1;
    display: flex;
    align-items: center;
    gap: 14px;
    min-width: 0;
  }
  .art {
    position: relative;
    width: 56px;
    flex-shrink: 0;
    border-radius: 8px;
    box-shadow: 0 4px 14px rgba(0, 0, 0, 0.4);
    transition: transform 180ms ease-out;
  }
  .art.hidden {
    opacity: 0;
  }
  .art:hover {
    transform: scale(1.06);
  }
  .meta {
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  .title {
    text-align: left;
    font-size: 14px;
    font-weight: 600;
  }
  .title:hover {
    text-decoration: underline;
    text-underline-offset: 2px;
  }
  .sub {
    font-size: 12.5px;
    color: var(--text-2);
    margin-top: 2px;
  }
  .center {
    display: flex;
    flex-direction: column;
    gap: 2px;
    align-items: center;
    max-width: 640px;
    width: 100%;
    justify-self: center;
  }
  .right {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 6px;
  }
  .icon {
    width: 34px;
    height: 34px;
    border-radius: 50%;
    display: grid;
    place-items: center;
    color: var(--text-2);
    transition: transform 180ms ease-out;
  }
  .icon:hover {
    color: var(--text);
    background: var(--surface);
  }
  .icon.on {
    color: var(--accent);
  }
  button:active {
    transform: scale(0.94);
  }
  button:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }
</style>
