<script lang="ts">
  import { Shuffle } from "@lucide/svelte";
  import { api, fmtTime, img, type Item, type Page, type Shelf as S } from "$lib/api";
  import { cachedBrowse, playItem } from "$lib/nav.svelte";
  import { player } from "$lib/player.svelte";
  import { rise } from "$lib/spring";
  import { ui } from "$lib/ui.svelte";
  import Art from "$lib/components/Art.svelte";
  import Artists from "$lib/components/Artists.svelte";
  import Glyph from "$lib/components/Glyph.svelte";
  import Shelf from "$lib/components/Shelf.svelte";
  import Skeleton from "./Skeleton.svelte";

  let { id, hint }: { id: string; hint?: Item } = $props();
  let page = $state<Page | null>(null);
  let shelves = $state<S[]>([]);
  let err = $state("");
  let sentinel = $state<HTMLDivElement>();
  let busy = false;

  const isArtist = $derived(id.startsWith("UC") || hint?.kind === "artist");
  const isAlbum = $derived(id.startsWith("MPRE") || hint?.kind === "album");
  const h = $derived(page?.header);
  const title = $derived(h?.title || hint?.title || "");
  const thumb = $derived(h?.thumb || hint?.thumb);
  const tracks = $derived(shelves.find((s) => s.layout === "list")?.items ?? []);
  const totalSecs = $derived(tracks.reduce((a, t) => a + (t.duration ?? 0), 0));

  $effect(() => {
    const cur = id;
    page = null;
    err = "";
    cachedBrowse(cur)
      .then((p) => {
        if (cur !== id) return;
        page = p;
        shelves = p.shelves;
      })
      .catch((e) => (err = String(e)));
  });

  async function loadMore() {
    const i = shelves.findIndex((s) => s.continuation);
    if (i < 0 || busy) return;
    busy = true;
    try {
      const p = await api.more(shelves[i].continuation!);
      const items = p.shelves.flatMap((s) => s.items);
      const cont = p.shelves.find((s) => s.continuation)?.continuation ?? null;
      shelves[i] = { ...shelves[i], items: [...shelves[i].items, ...items], continuation: items.length ? cont : null };
    } catch {
      shelves[i] = { ...shelves[i], continuation: null };
    } finally {
      busy = false;
    }
  }
  $effect(() => {
    if (!sentinel) return;
    const io = new IntersectionObserver((e) => e[0].isIntersecting && loadMore(), { rootMargin: "800px" });
    io.observe(sentinel);
    return () => io.disconnect();
  });

  function playAll(shuffle = false) {
    if (tracks.length && !isArtist) {
      api.play(tracks, 0, false).then(() => shuffle && player.shuffle());
    } else if (hint) playItem(hint, shuffle).catch((e) => ui.notify(String(e)));
    else if (tracks.length) api.play(tracks, 0, true).then(() => shuffle && player.shuffle());
  }
  let descOpen = $state(false);
</script>

<div class="browse">
  {#if err}
    <p class="err">{err}</p>
  {:else}
    {#if isArtist}
      <div class="artist-hero" in:rise|global={{ y: 0, scale: 1.04, blur: 10, preset: "gentle" }}>
        {#if thumb}<img src={img(thumb, 1400)} alt="" />{/if}
        <div class="fade"></div>
        <div class="ah-content">
          <h1 in:rise|global={{ delay: 80, y: 20 }}>{title}</h1>
          {#if h?.subtitle}<div class="ah-sub">{h.subtitle}</div>{/if}
          <div class="actions" in:rise|global={{ delay: 140 }}>
            <button class="play press" onclick={() => playAll()}><Glyph name="play" size={18} /> Play</button>
            <button class="ghost press" onclick={() => playAll(true)}><Shuffle size={16} /> Shuffle</button>
          </div>
        </div>
      </div>
    {:else}
      <header class="hdr">
        <div class="cover" in:rise|global={{ y: 24, scale: 0.92, preset: "smooth" }}>
          <Art src={thumb} size={600} radius={16} />
        </div>
        <div class="info">
          <div class="kind" in:rise|global={{ delay: 60 }}>{h?.subtitle || (isAlbum ? "Album" : "Playlist")}</div>
          <h1 class:long={title.length > 28} in:rise|global={{ delay: 90, y: 18 }}>{title}</h1>
          <div class="by" in:rise|global={{ delay: 120 }}>
            {#if h?.artists.length}<Artists artists={h.artists} />{/if}
            {#if tracks.length}
              <span class="muted">· {h?.secondSubtitle || `${tracks.length} songs${totalSecs ? ", " + fmtTime(totalSecs) : ""}`}</span>
            {/if}
          </div>
          {#if h?.description}
            <button class="desc" class:open={descOpen} onclick={() => (descOpen = !descOpen)} in:rise|global={{ delay: 150 }}>{h.description}</button>
          {/if}
          <div class="actions" in:rise|global={{ delay: 180 }}>
            <button class="play press" onclick={() => playAll()} disabled={!page}><Glyph name="play" size={18} /> Play</button>
            <button class="ghost press" onclick={() => playAll(true)} disabled={!page}><Shuffle size={16} /> Shuffle</button>
          </div>
        </div>
      </header>
    {/if}

    <div class="content" class:pad={isArtist}>
      {#if !page}
        <Skeleton rows={1} />
      {:else}
        {#each shelves as s, i (s.title + i)}
          <Shelf shelf={s} numbered={isAlbum && s.layout === "list"} wrap={!isArtist && s.layout === "list"} delay={120 + Math.min(i, 4) * 60} />
        {/each}
        <div bind:this={sentinel}></div>
      {/if}
    </div>
  {/if}
</div>

<style>
  .hdr {
    display: flex;
    align-items: flex-end;
    gap: 32px;
    margin-bottom: 36px;
  }
  .cover {
    width: 232px;
    flex-shrink: 0;
    border-radius: 16px;
    box-shadow: 0 24px 60px rgba(0, 0, 0, 0.5);
  }
  .info {
    min-width: 0;
    flex: 1;
  }
  .kind {
    font-size: 13px;
    font-weight: 600;
    color: var(--text-2);
  }
  h1 {
    margin: 6px 0 10px;
    font-size: 52px;
    font-weight: 850;
    letter-spacing: -0.04em;
    line-height: 1.02;
  }
  h1.long {
    font-size: 38px;
  }
  .by {
    font-size: 14.5px;
    font-weight: 600;
  }
  .muted {
    color: var(--text-2);
    font-weight: 500;
    margin-left: 4px;
  }
  .desc {
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
    max-width: 720px;
    margin-top: 12px;
    text-align: left;
    font-size: 13.5px;
    line-height: 1.5;
    color: var(--text-2);
    white-space: pre-line;
  }
  .desc.open {
    -webkit-line-clamp: unset;
    line-clamp: unset;
  }
  .actions {
    display: flex;
    gap: 10px;
    margin-top: 20px;
  }
  .actions button {
    display: flex;
    align-items: center;
    gap: 8px;
    height: 44px;
    padding: 0 22px;
    border-radius: 99px;
    font-weight: 650;
    font-size: 14.5px;
  }
  .actions button:disabled {
    opacity: 0.5;
  }
  .play {
    background: var(--accent);
    color: #0b0b0e;
    box-shadow: 0 10px 26px color-mix(in srgb, var(--accent) 30%, transparent);
  }
  .play:hover {
    filter: brightness(1.08);
  }
  .ghost {
    background: rgba(255, 255, 255, 0.1);
  }
  .ghost:hover {
    background: rgba(255, 255, 255, 0.16);
  }
  .artist-hero {
    position: relative;
    height: 360px;
    margin: calc(-1 * var(--page-pad-top)) calc(-1 * var(--page-pad-x)) 0;
    overflow: hidden;
  }
  .artist-hero img {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: cover;
    object-position: center 25%;
  }
  .fade {
    position: absolute;
    inset: 0;
    background: linear-gradient(to bottom, rgba(9, 9, 11, 0.1) 0%, rgba(9, 9, 11, 0.4) 55%, var(--bg) 100%);
  }
  .ah-content {
    position: absolute;
    left: var(--page-pad-x);
    right: var(--page-pad-x);
    bottom: 24px;
  }
  .ah-content h1 {
    font-size: 64px;
    text-shadow: 0 4px 30px rgba(0, 0, 0, 0.4);
  }
  .ah-sub {
    color: var(--text-2);
    font-size: 14px;
  }
  .content.pad {
    padding-top: 28px;
  }
  .err {
    color: var(--text-2);
  }
</style>
