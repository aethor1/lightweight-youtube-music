<script lang="ts">
  import { tick, untrack } from "svelte";
  import { api, type Item, type Lyrics } from "$lib/api";
  import { player } from "$lib/player.svelte";
  import { rise } from "$lib/spring";

  let { item }: { item: Item | null } = $props();

  let lyrics = $state<Lyrics | null>(null);
  let loading = $state(false);
  let failed = $state(false);

  // Depend on the track id only: snapshots replace `item` with a fresh object on
  // every play/pause/volume change, which must not reset the lyrics.
  const itemId = $derived(item?.id);
  $effect(() => {
    const id = itemId;
    lyrics = null;
    failed = false;
    if (!id) return;
    loading = true;
    const it = untrack(() => $state.snapshot(item) as Item);
    api
      .lyrics(it)
      .then((l) => {
        if (itemId === id) lyrics = l;
      })
      .catch(() => (failed = true))
      .finally(() => {
        if (itemId === id) loading = false;
      });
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
    const p = player.pos + LEAD;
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

  function targetFor(i: number) {
    const el = els[Math.max(0, i)];
    if (!el) return 0;
    return el.offsetTop + el.offsetHeight / 2 - vh * 0.36;
  }

  $effect(() => {
    // re-run on active / size / content change
    void active;
    void vh;
    void lines.length;
    tick().then(() => {
      if (following) scrollY = targetFor(active);
    });
  });

  function wheel(e: WheelEvent) {
    if (!lines.length) return;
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

  function lineStyle(i: number) {
    const d = i - active;
    const isActive = d === 0;
    // Staggered wave: lines below the active one trail behind, like Apple Music.
    const delay = following ? Math.min(Math.max(d + 1, 0) * 42, 460) : 0;
    const blur = following ? (isActive ? 0 : Math.min(Math.abs(d), 5) * 0.65) : 0;
    const dur = following ? "var(--spring-lyric-ms)" : "220ms";
    const ease = following ? "var(--spring-lyric)" : "cubic-bezier(.2,.8,.2,1)";
    return [
      `transform: translate3d(0, ${-y}px, 0) scale(${isActive ? 1 : 0.965})`,
      `filter: blur(${blur}px)`,
      `transition: transform ${dur} ${ease} ${delay}ms, filter .55s ease, opacity .5s ease, color .4s`,
    ].join(";");
  }

  function gapProgress(l: Line) {
    return Math.min(1, Math.max(0, (player.pos - l.t) / Math.max(0.1, l.end - l.t)));
  }
</script>

<div class="lyrics" bind:this={viewport} bind:clientHeight={vh} onwheel={wheel}>
  {#if loading}
    <div class="state" in:rise|global>
      <div class="shimmer"></div>
      <div class="shimmer w2"></div>
      <div class="shimmer w3"></div>
    </div>
  {:else if lines.length}
    <div class="lines" class:hovering={!following}>
      {#each lines as l, i (l.t + ":" + i)}
        {#if l.gap}
          <div class="line gap" class:on={i === active} bind:this={els[i]} style={lineStyle(i)}>
            {#if i === active}
              {@const p = gapProgress(l)}
              <div class="dots" style:--p={p}>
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
            style={lineStyle(i)}
            onclick={() => seekTo(l)}>{l.text}</button
          >
        {/if}
      {/each}
      <div class="credit" style="transform: translate3d(0, {-y}px, 0)">Lyrics from {lyrics?.source}</div>
    </div>
  {:else if lyrics?.plain}
    <div class="plain" in:rise|global>
      {#each lyrics.plain.split(/\n{2,}/) as para}
        <p>{para}</p>
      {/each}
      <div class="credit static">Lyrics from {lyrics.source} · not time-synced</div>
    </div>
  {:else if lyrics?.instrumental}
    <div class="state empty" in:rise|global>Instrumental</div>
  {:else if item}
    <div class="state empty" in:rise|global>{failed ? "Couldn't load lyrics" : "No lyrics for this song"}</div>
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
    transform-origin: left center;
    will-change: transform;
    text-wrap: balance;
    cursor: pointer;
  }
  .line:hover {
    background: rgba(255, 255, 255, 0.06);
    color: rgba(255, 255, 255, 0.55);
  }
  .line.past {
    color: rgba(255, 255, 255, 0.24);
  }
  .line.on {
    color: #fff;
    text-shadow: 0 0 28px rgba(255, 255, 255, 0.28);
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
    animation: breathe 2.4s ease-in-out infinite;
    transform-origin: left center;
  }
  .dots span {
    width: 12px;
    height: 12px;
    border-radius: 50%;
    background: #fff;
    transition: opacity 0.3s;
  }
  @keyframes breathe {
    0%,
    100% {
      transform: scale(0.88);
    }
    50% {
      transform: scale(1.08);
    }
  }
  .credit {
    padding: 28px 24px 50vh;
    font-size: 12px;
    color: var(--text-3);
    transition: transform var(--spring-lyric-ms) var(--spring-lyric);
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
    animation: sh 1.4s linear infinite;
  }
  .w2 {
    width: 54%;
  }
  .w3 {
    width: 64%;
  }
  @keyframes sh {
    to {
      background-position: -200% 0;
    }
  }
</style>
