<script lang="ts">
  import { Disc3, Download, ListEnd, ListPlus, ListStart, Play, Shuffle, Trash2, User } from "@lucide/svelte";
  import { api } from "$lib/api";
  import { downloads } from "$lib/downloads.svelte";
  import { loadTracks, nav, playItem } from "$lib/nav.svelte";
  import { pop } from "$lib/spring";
  import { ui } from "$lib/ui.svelte";
  import PlaylistDialog from "./PlaylistDialog.svelte";

  let el = $state<HTMLDivElement>();
  let pos = $state({ x: 0, y: 0 });

  $effect(() => {
    const m = ui.menu;
    if (!m) return;
    pos = { x: m.x, y: m.y };
    queueMicrotask(() => {
      if (!el) return;
      const r = el.getBoundingClientRect();
      pos = { x: Math.max(8, Math.min(m.x, innerWidth - r.width - 8)), y: Math.max(8, Math.min(m.y, innerHeight - r.height - 8)) };
      el.querySelector<HTMLButtonElement>("button")?.focus();
    });
  });

  function close() {
    ui.menu = null;
  }
  function run(f: () => unknown) {
    return () => {
      Promise.resolve()
        .then(f)
        .catch((e) => ui.notify(String(e)));
      close();
    };
  }
  function onkey(e: KeyboardEvent) {
    if (!ui.menu) return;
    if (e.key === "Escape") close();
    else if ((e.key === "ArrowDown" || e.key === "ArrowUp") && el) {
      e.preventDefault();
      const bs = [...el.querySelectorAll<HTMLButtonElement>("button:not(:disabled)")];
      const i = bs.indexOf(document.activeElement as HTMLButtonElement);
      bs[(i + (e.key === "ArrowDown" ? 1 : -1) + bs.length) % bs.length]?.focus();
    }
  }

  const it = $derived(ui.menu?.item);
  const track = $derived(it?.kind === "song" || it?.kind === "video");
  const coll = $derived(it?.kind === "album" || it?.kind === "playlist");
  const artist = $derived(it?.artists.find((a) => a.id));

  async function saveAsPlaylist(x: typeof it) {
    if (!x) return;
    if (!ui.loggedIn) return ui.notify("Sign in to make playlists");
    const items = await loadTracks(x);
    if (!items.length) return ui.notify("No songs to save");
    ui.playlistDialog = { items };
  }
  async function downloadAll(x: typeof it) {
    if (!x) return;
    const items = await loadTracks(x);
    if (!items.length) return ui.notify("No songs to download");
    await downloads.add(items);
    ui.notify(`Downloading ${items.length} songs`);
  }
</script>

<svelte:window onkeydown={onkey} />

{#if ui.menu && it}
  <button class="catch" onclick={close} oncontextmenu={(e) => (e.preventDefault(), close())} aria-label="Close menu" tabindex="-1"></button>
  <div class="menu" role="menu" bind:this={el} style:left="{pos.x}px" style:top="{pos.y}px" in:pop={{ from: 0.96, preset: "snappy" }}>
    <div class="head ellipsis">{it.title}</div>
    {#if track}
      <button role="menuitem" onclick={run(() => api.enqueue([it], true))}><ListStart size={15} /> Play next</button>
      <button role="menuitem" onclick={run(() => api.enqueue([it], false))}><ListEnd size={15} /> Add to queue</button>
      <button
        role="menuitem"
        onclick={run(() => (ui.loggedIn ? (ui.playlistDialog = { items: [it] }) : ui.notify("Sign in to make playlists")))}
        ><ListPlus size={15} /> Add to playlist…</button
      >
      {#if artist || it.album?.id}<div class="sep"></div>{/if}
      {#if artist}
        <button role="menuitem" onclick={run(() => nav.go({ name: "browse", id: artist.id! }))}><User size={15} /> Go to artist</button>
      {/if}
      {#if it.album?.id}
        <button role="menuitem" onclick={run(() => nav.go({ name: "browse", id: it.album!.id! }))}><Disc3 size={15} /> Go to album</button>
      {/if}
      <div class="sep"></div>
      {#if downloads.has(it.id)}
        <button role="menuitem" onclick={run(() => downloads.remove(it.id))}><Trash2 size={15} /> Remove download</button>
      {:else}
        <button role="menuitem" disabled={downloads.busy(it.id)} onclick={run(() => downloads.add([it]))}><Download size={15} /> Download</button>
      {/if}
    {:else}
      <button role="menuitem" onclick={run(() => playItem(it))}><Play size={15} /> Play</button>
      <button role="menuitem" onclick={run(() => playItem(it, true))}><Shuffle size={15} /> Shuffle</button>
      {#if coll}
        <button
          role="menuitem"
          onclick={run(async () => {
            const items = await loadTracks(it);
            if (items.length) await api.enqueue(items, false);
          })}><ListEnd size={15} /> Add to queue</button
        >
        <button role="menuitem" onclick={run(() => saveAsPlaylist(it))}><ListPlus size={15} /> Save as new playlist</button>
        <div class="sep"></div>
        <button role="menuitem" onclick={run(() => downloadAll(it))}><Download size={15} /> Download</button>
      {/if}
    {/if}
  </div>
{/if}

<PlaylistDialog />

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
    border-radius: 12px;
    background: rgba(26, 26, 31, 0.96);
    backdrop-filter: blur(24px);
    border: 1px solid rgba(255, 255, 255, 0.1);
    box-shadow: 0 16px 40px rgba(0, 0, 0, 0.5);
    transform-origin: top left;
  }
  .head {
    padding: 8px 10px 6px;
    font-size: 12px;
    font-weight: 600;
    color: var(--text-3);
  }
  .menu button {
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    min-height: 36px;
    padding: 0 10px;
    border-radius: 8px;
    font-size: 13.5px;
    text-align: left;
    transition: background 0.1s ease-out;
  }
  .menu button:hover,
  .menu button:focus-visible {
    background: var(--surface-active);
    outline: none;
  }
  .menu button:active {
    background: var(--surface-hover);
  }
  .menu button:disabled {
    opacity: 0.4;
    pointer-events: none;
  }
  .sep {
    height: 1px;
    margin: 5px 6px;
    background: var(--line);
  }
</style>
