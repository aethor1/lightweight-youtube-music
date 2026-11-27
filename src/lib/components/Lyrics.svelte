<script lang="ts" module>
  import type { Lyrics } from "$lib/api";
  // Per-song cache (module-level) so remounts / revisits never refetch or flash a loader.
  const cache = new Map<string, Lyrics>();
  export function clearLyricsCache() {
    cache.clear();
  }
</script>

<script lang="ts">
  import { tick, untrack } from "svelte";
  import { api, type Item } from "$lib/api";
  import { player } from "$lib/player.svelte";
  import { ui } from "$lib/ui.svelte";
  import { fade } from "svelte/transition";

  let { item, visible = true }: { item: Item | null; visible?: boolean } = $props();

  let lyrics = $state<Lyrics | null>(null);
  let loading = $state(false);
  let failed = $state(false);

  // Depend on the track id only: snapshots replace `item` with a fresh object on
  // every play/pause/volume change, which must not reset the lyrics.
  const itemId = $derived(item?.id);
  const engaged = $derived(visible && ui.nowPlaying && player.documentVisible);
  $effect(() => {
    if (!engaged) return;
    const id = itemId;
    placed = false;
    failed = false;
    const hit = id ? cache.get(id) : undefined;
    if (hit) {
      lyrics = hit;
      loading = false;
      return;
    }
    lyrics = null;
    if (!id) return;
    loading = true;
    const it = untrack(() => $state.snapshot(item) as Item);
    let cancelled = false;
    api
      .lyrics(it)
      .then((l) => {
        if (cache.size > 30) cache.delete(cache.keys().next().value!);
        cache.set(id, l);
        if (!cancelled && itemId === id) lyrics = l;
      })
      .catch(() => { if (!cancelled) failed = true; })
      .finally(() => {
        if (!cancelled && itemId === id) loading = false;
      });
    return () => { cancelled = true; };
  });

  interface Line {
    t: number;
    end: number;
    text: string;
    gap: boolean;
  }

  const lines = $derived.by<Line[]>(() => {
    const s = lyrics?.synced;
    if (!s?.length) return [];
    const out: Line[] = [];
    if (s[0].t > 4) out.push({ t: 0, end: s[0].t, text: "", gap: true });
    s.forEach((l, i) => {
      const end = s[i + 1]?.t ?? Math.max(l.t + 4, player.dur || 0);
      if (!l.text.trim()) {
        if (end - l.t > 3) out.push({ t: l.t, end, text: "", gap: true });
      } else out.push({ t: l.t, end, text: l.text, gap: false });
    });
    return out;
  });

  // Lyrics lead the audio slightly — it feels more "in time" to the eye.
  const LEAD = 0.2;
  const active = $derived.by(() => {
    if (!engaged) return -1;
    const p = player.lyricPos + LEAD;
    let a = -1;
    for (let i = 0; i < lines.length; i++) {
      if (lines[i].t <= p) a = i;
      else break;
    }
    return a;
  });

  let viewport = $state<HTMLDivElement>();
  let vh = $state(0);
  const els: HTMLElement[] = $state([]);
  let scrollY = $state(0);
  let following = $state(true);
  let manual = $state(0);
  let resume: ReturnType<typeof setTimeout> | undefined;
  // `instant` = no transition (first placement, becoming visible, new song).
  let instant = $state(true);
  let placed = false;

  $effect(() => {
    const smooth = engaged && lines.length > 0;
    untrack(() => player.setLyricsVisible(smooth));
    return () => player.setLyricsVisible(false);
  });

  $effect(() => {
    if (!engaged) {
      clearTimeout(resume);
      following = true;
    }
    return () => clearTimeout(resume);
  });

  function targetFor(i: number) {
    const el = els[Math.max(0, i)];
    if (!el) return 0;
    return el.offsetTop + el.offsetHeight / 2 - vh * 0.36;
  }

  $effect(() => {
    if (!engaged || !vh) {
      placed = false;
      return;
    }
    // re-run on active / size / content / visibility change
    void active;
    void vh;
    void lines.length;
    void lyrics;
    let cancelled = false;
    let frame = 0;
    tick().then(() => {
      if (cancelled || !following) return;
      if (!placed && lines.length) {
        placed = true;
        instant = true;
        scrollY = targetFor(active);
        frame = requestAnimationFrame(() => {
          frame = requestAnimationFrame(() => (instant = false));
        });
      } else scrollY = targetFor(active);
    });
    return () => {
      cancelled = true;
      cancelAnimationFrame(frame);
    };
  });

  function wheel(e: WheelEvent) {
    if (!engaged || !lines.length) return;
    e.preventDefault();
    if (following) manual = scrollY;
    following = false;
    const max = (els[els.length - 1]?.offsetTop ?? 0) - vh * 0.2;
    manual = Math.min(max, Math.max(-vh * 0.3, manual + e.deltaY));
    clearTimeout(resume);
    resume = setTimeout(() => {
      following = true;
      scrollY = targetFor(active);
    }, 2800);
  }

  function seekTo(l: Line) {
    player.seek(Math.max(0, l.t - 0.05));
    following = true;
    clearTimeout(resume);
  }

  const y = $derived(following ? scrollY : manual);

  // One transform for the whole block (lines + credit) so they can never drift apart.
  const blockStyle = $derived(
    `transform: translate3d(0, ${-y}px, 0); transition: ${
      instant || !engaged ? "none" : following ? "transform 200ms ease-out" : "transform 160ms ease-out"
    }`,
  );

  function gapProgress(l: Line) {
    return engaged ? Math.min(1, Math.max(0, (player.lyricPos - l.t) / Math.max(0.1, l.end - l.t))) : 0;
  }
</script>

<div class="lyrics" bind:this={viewport} bind:clientHeight={vh} onwheel={wheel}>
  {#if loading}
    <div class="state" in:fade={{ duration: 180 }}>
      <div class="shimmer"></div>
      <div class="shimmer w2"></div>
      <div class="shimmer w3"></div>
    </div>
  {:else if lines.length}
    <div class="lines" class:hovering={!following} style={blockStyle}>
      {#each lines as l, i (l.t + ":" + i)}
        {#if l.gap}
          <div class="line gap" class:on={i === active} bind:this={els[i]}>
            {#if i === active}
              {@const p = gapProgress(l)}
              <div class="dots">
                {#each [0, 1, 2] as k}
                  <span style:opacity={0.25 + 0.75 * Math.min(1, Math.max(0, p * 3 - k))}></span>
                {/each}
              </div>
            {/if}
          </div>
        {:else}
          <button
            class="line"
            class:on={i === active}
            class:past={i < active}
            bind:this={els[i]}
            onclick={() => seekTo(l)}>{l.text}</button
          >
        {/if}
      {/each}
      <div class="credit">Lyrics from {lyrics?.source}</div>
    </div>
  {:else if lyrics?.plain}
    <div class="plain" in:fade={{ duration: 180 }}>
      {#each lyrics.plain.split(/\n{2,}/) as para}
        <p>{para}</p>
      {/each}
      <div class="credit static">Lyrics from {lyrics.source} · not time-synced</div>
    </div>
  {:else if lyrics?.instrumental}
    <div class="state empty" in:fade={{ duration: 180 }}>Instrumental</div>
  {:else if item}
    <div class="state empty" in:fade={{ duration: 180 }}>{failed ? "Couldn't load lyrics" : "No lyrics for this song"}</div>
  {/if}
</div>

<style>
  .lyrics {
    position: relative;
    height: 100%;
    overflow: hidden;
    mask-image: linear-gradient(to bottom, transparent 0, #000 9%, #000 78%, transparent 100%);
  }
  .lines {
    padding: 0 8px;
  }
  .line {
    display: block;
    width: 100%;
    text-align: left;
    font-size: clamp(22px, 2.35vw, 36px);
    font-weight: 750;
    line-height: 1.2;
    letter-spacing: -0.022em;
    padding: 10px 16px;
    margin: 4px 0;
    border-radius: 14px;
    color: rgba(255, 255, 255, 0.3);
    text-wrap: balance;
    cursor: pointer;
  }
  .line:hover {
    background: rgba(255, 255, 255, 0.06);
    color: rgba(255, 255, 255, 0.55);
  }
  .line:focus-visible {
    outline: 2px solid color-mix(in srgb, var(--accent) 70%, transparent);
    outline-offset: -2px;
  }
  .line:active {
    background: rgba(255, 255, 255, 0.1);
  }
  .line.past {
    color: rgba(255, 255, 255, 0.24);
  }
  .line.on {
    color: #fff;
  }
  .hovering .line {
    color: rgba(255, 255, 255, 0.5);
  }
  .hovering .line.on {
    color: #fff;
  }
  .gap {
    height: 60px;
    cursor: default;
  }
  .gap:hover {
    background: none;
  }
  .dots {
    display: flex;
    gap: 10px;
    padding: 18px 16px;
  }
  .dots span {
    width: 12px;
    height: 12px;
    border-radius: 50%;
    background: #fff;
  }
  .credit {
    padding: 28px 24px 50vh;
    font-size: 12px;
    color: var(--text-3);
  }
  .credit.static {
    padding: 24px 0 30vh;
  }
  .plain {
    height: 100%;
    overflow-y: auto;
    padding: 10vh 24px 0;
    font-size: clamp(18px, 1.7vw, 24px);
    font-weight: 650;
    line-height: 1.55;
    color: rgba(255, 255, 255, 0.82);
    white-space: pre-line;
    user-select: text;
  }
  .plain p {
    margin: 0 0 1.2em;
  }
  .state {
    position: absolute;
    inset: 0;
    display: flex;
    flex-direction: column;
    gap: 18px;
    justify-content: center;
    padding: 0 24px;
  }
  .empty {
    align-items: center;
    font-size: 20px;
    font-weight: 650;
    color: var(--text-2);
  }
  .shimmer {
    height: 30px;
    width: 72%;
    border-radius: 10px;
    background: linear-gradient(90deg, rgba(255, 255, 255, 0.06), rgba(255, 255, 255, 0.16), rgba(255, 255, 255, 0.06));
    background-size: 200% 100%;
  }
  .w2 {
    width: 54%;
  }
  .w3 {
    width: 64%;
  }
</style>
