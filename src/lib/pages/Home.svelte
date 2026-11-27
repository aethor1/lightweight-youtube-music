<script lang="ts">
  import { api, type Page, type Shelf as S } from "$lib/api";
  import { rise } from "$lib/spring";
  import { ui } from "$lib/ui.svelte";
  import Shelf from "$lib/components/Shelf.svelte";
  import Skeleton from "./Skeleton.svelte";

  let page = $state<Page | null>(null);
  let shelves = $state<S[]>([]);
  let err = $state("");
  let more = $state<string | null>(null);
  let loadingMore = false;
  let sentinel = $state<HTMLDivElement>();

  const hour = new Date().getHours();
  const greet = hour < 5 ? "Late night" : hour < 12 ? "Good morning" : hour < 18 ? "Good afternoon" : "Good evening";

  let cached: Page | null = null;
  async function load() {
    err = "";
    try {
      page = cached ?? (await api.home());
      cached = page;
      shelves = page.shelves;
      more = page.continuation;
    } catch (e) {
      err = String(e);
    }
  }
  $effect(() => {
    void ui.loggedIn;
    cached = null;
    load();
  });

  async function loadMore() {
    if (!more || loadingMore) return;
    loadingMore = true;
    try {
      const p = await api.more(more);
      shelves = [...shelves, ...p.shelves];
      more = p.continuation;
    } catch {
      more = null;
    } finally {
      loadingMore = false;
    }
  }

  $effect(() => {
    if (!sentinel) return;
    const io = new IntersectionObserver((e) => e[0].isIntersecting && loadMore(), { rootMargin: "600px" });
    io.observe(sentinel);
    return () => io.disconnect();
  });
</script>

<div class="home">
  <h1 in:rise|global={{ y: 20, blur: 6 }}>{greet}{ui.account?.name ? `, ${ui.account.name.split(" ")[0]}` : ""}</h1>
  {#if err}
    <div class="err">
      <p>Couldn't reach YouTube Music.</p>
      <small>{err}</small>
      <button class="press" onclick={load}>Retry</button>
    </div>
  {:else if !page}
    <Skeleton />
  {:else}
    {#each shelves as s, i (s.title + i)}
      <Shelf shelf={s} delay={Math.min(i, 4) * 60} />
    {/each}
    <div bind:this={sentinel} class="sentinel"></div>
  {/if}
</div>

<style>
  h1 {
    margin: 0 0 28px;
    font-size: 40px;
    font-weight: 820;
    letter-spacing: -0.035em;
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
    padding: 8px 18px;
    border-radius: 99px;
    background: var(--text);
    color: #000;
    font-weight: 600;
  }
  .sentinel {
    height: 1px;
  }
</style>
