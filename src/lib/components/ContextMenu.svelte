<script lang="ts">
  import { Disc3, ListEnd, ListStart, Play, Radio, User } from "@lucide/svelte";
  import { api } from "$lib/api";
  import { nav, playItem } from "$lib/nav.svelte";
  import { pop } from "$lib/spring";
  import { ui } from "$lib/ui.svelte";

  let el = $state<HTMLDivElement>();
  let pos = $state({ x: 0, y: 0 });

  $effect(() => {
    const m = ui.menu;
    if (!m) return;
    pos = { x: m.x, y: m.y };
    queueMicrotask(() => {
      if (!el) return;
      const r = el.getBoundingClientRect();
      pos = { x: Math.min(m.x, innerWidth - r.width - 8), y: Math.min(m.y, innerHeight - r.height - 8) };
    });
  });

  function close() {
    ui.menu = null;
  }
  function run(f: () => unknown) {
    return () => {
      Promise.resolve(f()).catch((e) => ui.notify(String(e)));
      close();
    };
  }
  const it = $derived(ui.menu?.item);
  const track = $derived(it?.kind === "song" || it?.kind === "video");
</script>

<svelte:window onkeydown={(e) => e.key === "Escape" && close()} />

{#if ui.menu && it}
  <button class="catch" onclick={close} oncontextmenu={(e) => (e.preventDefault(), close())} aria-label="Close menu"></button>
  <div class="menu" bind:this={el} style:left="{pos.x}px" style:top="{pos.y}px" in:pop={{ from: 0.92, preset: "snappy" }}>
    <div class="head ellipsis">{it.title}</div>
    <button onclick={run(() => playItem(it))}><Play size={15} /> Play</button>
    {#if track}
      <button onclick={run(() => api.enqueue([it], true))}><ListStart size={15} /> Play next</button>
      <button onclick={run(() => api.enqueue([it], false))}><ListEnd size={15} /> Add to queue</button>
      <button onclick={run(() => api.play([it], 0, true))}><Radio size={15} /> Start radio</button>
      <div class="sep"></div>
      {#if it.album?.id}
        <button onclick={run(() => nav.go({ name: "browse", id: it.album!.id! }))}><Disc3 size={15} /> Go to album</button>
      {/if}
      {#each it.artists.filter((a) => a.id).slice(0, 2) as a}
        <button onclick={run(() => nav.go({ name: "browse", id: a.id! }))}><User size={15} /> Go to {a.name}</button>
      {/each}
    {:else}
      <button onclick={run(() => playItem(it, true))}><Radio size={15} /> Shuffle</button>
    {/if}
  </div>
{/if}

<style>
  .catch {
    position: fixed;
    inset: 0;
    z-index: 90;
    cursor: default;
  }
  .menu {
    position: fixed;
    z-index: 91;
    min-width: 220px;
    max-width: 300px;
    padding: 6px;
    border-radius: 14px;
    background: rgba(30, 30, 36, 0.92);
    backdrop-filter: blur(30px) saturate(1.6);
    border: 1px solid rgba(255, 255, 255, 0.08);
    box-shadow: 0 20px 50px rgba(0, 0, 0, 0.55);
    transform-origin: top left;
  }
  .head {
    padding: 8px 10px 6px;
    font-size: 12px;
    font-weight: 650;
    color: var(--text-3);
  }
  button {
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    padding: 8px 10px;
    border-radius: 8px;
    font-size: 13.5px;
    text-align: left;
  }
  .menu button:hover {
    background: var(--accent);
    color: #0b0b0e;
  }
  .sep {
    height: 1px;
    margin: 5px 6px;
    background: var(--line);
  }
</style>
