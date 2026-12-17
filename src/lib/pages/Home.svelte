<script lang="ts" module>
  import type { Page } from "$lib/api";
  const TTL = 10 * 60_000;
  // Module-level so it survives navigating away and back; cleared when sign-in state changes.
  const cache = new Map<string, { at: number; page: Page }>();
  let cacheFor: boolean | null = null;
</script>

<script lang="ts">
  import { untrack } from "svelte";
  import { api, type Chip, type Item, type Shelf as S } from "$lib/api";
  import { greeting, timeBucket } from "$lib/greeting";
  import { ui, mac } from "$lib/ui.svelte";
  import { player } from "$lib/player.svelte";
  import { settings } from "$lib/settings.svelte";
  import Chips from "$lib/components/Chips.svelte";
  import MyLibrary from "$lib/components/MyLibrary.svelte";
  import QuickPicks from "$lib/components/QuickPicks.svelte";
  import Shelf from "$lib/components/Shelf.svelte";
  import Skeleton from "./Skeleton.svelte";

  const MOODS = ["energize", "relax", "feel good", "commute", "focus", "romance", "sad"];

  /** "recs": just the recommendations (chips, Quick picks, shelves), shown on Discover in Minimalist mode. */
  let { part = "all" }: { part?: "all" | "recs" } = $props();
  const minimal = $derived(part === "all" && settings.s.minimalist);
  const library = $derived(part === "all" && (ui.loggedIn || (mac && settings.s.spotifyLibrary)));

  let page = $state<Page | null>(null);
  let shelves = $state<S[]>([]);
  let chips = $state<Chip[]>([]);
  let active = $state<string | null>(null);
  let err = $state("");
  let swapping = $state(false);
  let more = $state<string | null>(null);
  let loadingMore = false;
  let sentinel = $state<HTMLDivElement>();
  let serial = 0;

  const date = new Date();
  const colors = {
    "late-night": "#a5b4fc, #67e8f9",
    "early-morning": "#fed7aa, #fda4af",
    morning: "#fcd34d, #ff9b85",
    afternoon: "#ff9b85, #f9a8d4",
    evening: "#f0abfc, #c4b5fd",
    night: "#c4b5fd, #93c5fd",
  }[timeBucket(date)];
  const greet = $derived(greeting(ui.account?.name.trim().split(/\s+/)[0] || null, date));
  const full = $derived(greet.pre + greet.name + greet.post);
  // While something plays (and art colours are on), the gradient follows the song's accent.
  const fromMusic = $derived(!!player.current && settings.s.accentFromArt);

  // Typed out like someone's writing it. If the text changes mid-way (the account name
  // arrives late), keep the common prefix and carry on typing.
  let typed = $state(0);
  let done = $state(false);
  let shown = "";
  $effect(() => {
    const text = full;
    if (settings.s.reduceMotion) {
      typed = text.length;
      done = true;
      shown = text;
      return;
    }
    let keep = 0;
    while (keep < Math.min(shown.length, text.length) && shown[keep] === text[keep]) keep++;
    // Read `typed` untracked: each keystroke must not re-run this effect.
    const start = Math.min(untrack(() => typed), keep);
    typed = start;
    shown = text;
    done = false;
    let t = setTimeout(function step() {
      if (typed >= text.length) return void (done = true);
      typed++;
      t = setTimeout(step, 34 + Math.random() * 30);
    }, start ? 0 : 140);
    return () => clearTimeout(t);
  });
  const cut = (s: string, from: number) => s.slice(0, Math.max(0, typed - from));

  // The titlebar search bar widens once the greeting has scrolled away.
  let row = $state<HTMLElement>();
  $effect(() => {
    if (!row) return void (ui.pastGreeting = true);
    const io = new IntersectionObserver((e) => (ui.pastGreeting = !e[0].isIntersecting), { rootMargin: "-52px 0px 0px 0px" });
    io.observe(row);
    return () => {
      io.disconnect();
      ui.pastGreeting = false;
    };
  });

  const moods = $derived(
    MOODS.map((m) => chips.find((c) => c.title.trim().toLowerCase() === m)).filter((c): c is Chip => !!c),
  );
  const isQp = (s: S) => /^quick picks$/i.test(s.title.trim());
  const findQp = (list: S[]) => list.find(isQp) ?? list.find((s) => s.layout === "list");
  const qpShelf = $derived(findQp(shelves));

  // Refresh Quick picks: none of the 20 songs just shown may come back. YouTube often
  // returns mostly the same picks, so the gaps are filled from radio seeded by them.
  const TOP = 20;
  const isTrack = (i: Item) => i.kind === "song" || i.kind === "video";
  async function refreshPicks() {
    const old = qpShelf;
    if (!old) return;
    const shown = old.items.filter(isTrack).slice(0, TOP);
    const seen = new Set(shown.map((i) => i.id));
    const picks: Item[] = [];
    const add = (list: Item[]) => {
      for (const it of list) {
        if (picks.length >= TOP) return;
        if (isTrack(it) && !seen.has(it.id)) {
          seen.add(it.id);
          picks.push(it);
        }
      }
    };
    try {
      const p = await api.home(active ?? undefined);
      const fresh = findQp(p.shelves)?.items ?? [];
      add(fresh);
      for (const seed of [...fresh, ...shown].filter(isTrack).slice(0, 4)) {
        if (picks.length >= TOP) break;
        add(await api.radio(seed.id));
      }
    } catch (e) {
      ui.notify("Couldn't refresh Quick picks");
      return;
    }
    if (!picks.length || qpShelf !== old) return;
    const next = { ...old, items: picks };
    shelves = shelves.map((s) => (s === old ? next : s));
    const hit = cache.get(active ?? "");
    if (hit) hit.page = { ...hit.page, shelves: hit.page.shelves.map((s) => (s.title === old.title && s.layout === old.layout ? next : s)) };
  }
  const rest = $derived(shelves.filter((s) => s !== qpShelf));

  async function load(params: string | null = null) {
    const s = ++serial;
    err = "";
    const key = params ?? "";
    const hit = cache.get(key);
    try {
      let p: Page;
      if (hit && Date.now() - hit.at < TTL) p = hit.page;
      else {
        swapping = !!page;
        p = await api.home(params ?? undefined);
        cache.set(key, { at: Date.now(), page: p });
      }
      if (s !== serial) return;
      page = p;
      shelves = p.shelves;
      more = p.continuation;
      if (p.chips.length && (!params || !chips.length)) chips = p.chips;
    } catch (e) {
      if (s !== serial) return;
      if (params) {
        active = null;
        ui.notify("Couldn't load that mood");
      } else err = String(e);
    } finally {
      if (s === serial) swapping = false;
    }
  }

  function pick(c: Chip) {
    active = active === c.params ? null : c.params;
    load(active);
  }

  $effect(() => {
    const li = ui.loggedIn;
    if (cacheFor !== li) {
      cache.clear();
      cacheFor = li;
    }
    active = null;
    page = null;
    chips = [];
    // Minimalist Home doesn't show recommendations, so it doesn't fetch them.
    if (!minimal) untrack(() => load());
  });

  async function loadMore() {
    if (!more || loadingMore) return;
    loadingMore = true;
    const s = serial;
    try {
      const p = await api.more(more);
      if (s !== serial) return;
      shelves = [...shelves, ...p.shelves];
      more = p.continuation;
    } catch {
      more = null;
    } finally {
      loadingMore = false;
    }
  }

  $effect(() => {
    // On Discover, endless Home shelves would push Discover's own below reach.
    if (!sentinel || part === "recs") return;
    const io = new IntersectionObserver((e) => e[0].isIntersecting && loadMore(), { rootMargin: "600px" });
    io.observe(sentinel);
    return () => io.disconnect();
  });
</script>

<div class="home">
  {#if part === "all" && settings.s.showGreeting}
    <div class="greeting-row" bind:this={row}>
      <h1 class:music={fromMusic} style:--greeting-colors={colors} aria-label={full}>
        <span class="ghost" aria-hidden="true">{greet.pre}<em>{greet.name}</em>{greet.post}</span>
        <span class="typed" aria-hidden="true"
          >{cut(greet.pre, 0)}<em>{cut(greet.name, greet.pre.length)}</em>{cut(greet.post, greet.pre.length + greet.name.length)}<i
            class="caret"
            class:done
          ></i></span
        >
      </h1>
    </div>
  {/if}
  {#if minimal}
    {#if library}<MyLibrary all />{:else}<p class="empty">Sign in to see your playlists here. Recommendations are in Discover.</p>{/if}
  {:else if err}
    <div class="err">
      <p>Couldn't reach YouTube Music.</p>
      <small>{err}</small>
      <button onclick={() => load(null)}>Retry</button>
    </div>
  {:else if !page}
    <Skeleton />
  {:else}
    {#if moods.length}
      <div class="chips"><Chips chips={moods} {active} onpick={pick} /></div>
    {/if}
    {#if library}<MyLibrary />{/if}
    <div class="body" class:swapping>
      {#if qpShelf}<QuickPicks items={qpShelf.items} title={qpShelf.title || "Quick picks"} onrefresh={refreshPicks} />{/if}
      {#each rest as s, i (s.title + i)}
        <Shelf shelf={s} />
      {/each}
      {#if !shelves.length}<p class="empty">Nothing here right now.</p>{/if}
      <div bind:this={sentinel} class="sentinel"></div>
    </div>
  {/if}
</div>

<style>
  .greeting-row {
    margin-bottom: 26px;
  }
  h1 {
    display: inline-grid;
    margin: 0;
    max-width: 100%;
    font-family: "Bricolage Grotesque Variable", var(--font);
    font-size: 40px;
    font-weight: 780;
    font-variation-settings: "wdth" 92;
    letter-spacing: -0.035em;
    line-height: 1.1;
    background: linear-gradient(105deg, var(--greeting-colors));
    background-clip: text;
    -webkit-background-clip: text;
    color: transparent;
  }
  /* Song colours: the accent, sliding toward a lighter neighbouring hue. */
  h1.music {
    background-image: linear-gradient(
      105deg,
      var(--accent),
      oklch(from var(--accent) max(l, 0.82) c calc(h + 55))
    );
  }
  h1 em {
    font-family: "Fraunces Variable", Georgia, serif;
    font-style: italic;
    font-weight: 560;
    letter-spacing: -0.01em;
    padding-right: 0.04em;
  }
  .ghost,
  .typed {
    grid-area: 1 / 1;
    overflow-wrap: anywhere;
  }
  .ghost {
    visibility: hidden;
  }
  .caret {
    display: inline-block;
    width: 3px;
    height: 0.9em;
    margin-left: 3px;
    vertical-align: -0.08em;
    border-radius: 2px;
    background: var(--text);
  }
  /* Blink a few times once typing stops, then go away (no endless animation). */
  .caret.done {
    animation:
      blink 1.05s step-end 3,
      gone 0.2s ease-out 3.15s forwards;
  }
  @keyframes blink {
    50% { opacity: 0; }
  }
  @keyframes gone {
    to { opacity: 0; }
  }
  .chips {
    margin-bottom: 20px;
  }
  .body {
    transition: opacity 0.15s ease-out;
  }
  .body.swapping {
    opacity: 0.45;
    pointer-events: none;
  }
  .err {
    padding: 40px 0;
    color: var(--text-2);
  }
  .err small {
    display: block;
    margin: 6px 0 16px;
    color: var(--text-3);
  }
  .err button {
    height: 36px;
    padding: 0 18px;
    border-radius: 99px;
    background: var(--text);
    color: #000;
    font-weight: 600;
    transition: filter 0.15s ease-out;
  }
  .err button:hover {
    filter: brightness(0.9);
  }
  .err button:active {
    filter: brightness(0.8);
  }
  .err button:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }
  .empty {
    color: var(--text-2);
  }
  .sentinel {
    height: 1px;
  }
</style>
