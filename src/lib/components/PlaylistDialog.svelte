<script lang="ts">
  import { Plus } from "@lucide/svelte";
  import { tick } from "svelte";
  import { api, type Item } from "$lib/api";
  import { clearBrowseCache } from "$lib/nav.svelte";
  import { pop } from "$lib/spring";
  import { ui } from "$lib/ui.svelte";
  import Art from "./Art.svelte";

  let dlg = $state<HTMLDivElement>();
  let input = $state<HTMLInputElement>();
  let title = $state("");
  let lists = $state<Item[] | null>(null);
  let loadErr = $state("");
  let busy = $state(false);
  let opener: HTMLElement | null = null;

  const ids = $derived((ui.playlistDialog?.items ?? []).filter((i) => i.kind === "song" || i.kind === "video").map((i) => i.id));
  const label = $derived(ids.length === 1 ? ui.playlistDialog?.items[0]?.title : `${ids.length} songs`);

  async function loadLists() {
    lists = null;
    loadErr = "";
    try {
      lists = await api.myPlaylists();
    } catch (e) {
      loadErr = String(e);
    }
  }

  $effect(() => {
    if (!ui.playlistDialog) return;
    if (!ui.loggedIn) {
      ui.playlistDialog = null;
      ui.notify("Sign in to make playlists");
      return;
    }
    opener = document.activeElement as HTMLElement | null;
    title = "";
    busy = false;
    loadLists();
    tick().then(() => input?.focus());
    return () => {
      if (opener?.isConnected) opener.focus?.();
    };
  });

  function close() {
    ui.playlistDialog = null;
  }

  async function create() {
    const t = title.trim();
    if (!t || busy || !ids.length) return;
    busy = true;
    try {
      await api.createPlaylist(t, ids);
      clearBrowseCache();
      ui.notify(`Created ${t}`);
      close();
    } catch (e) {
      ui.notify(String(e));
      busy = false;
    }
  }
  async function add(p: Item) {
    if (busy || !ids.length) return;
    busy = true;
    try {
      await api.addToPlaylist(p.playlistId ?? p.id.replace(/^VL/, ""), ids);
      clearBrowseCache();
      ui.notify(`Added to ${p.title}`);
      close();
    } catch (e) {
      ui.notify(String(e));
      busy = false;
    }
  }

  function onkey(e: KeyboardEvent) {
    if (!ui.playlistDialog) return;
    if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      close();
    } else if (e.key === "Tab" && dlg) {
      const f = [...dlg.querySelectorAll<HTMLElement>("button:not(:disabled), input")];
      if (!f.length) return;
      const first = f[0];
      const last = f[f.length - 1];
      if (!dlg.contains(document.activeElement)) {
        e.preventDefault();
        first.focus();
      } else if (e.shiftKey && document.activeElement === first) {
        e.preventDefault();
        last.focus();
      } else if (!e.shiftKey && document.activeElement === last) {
        e.preventDefault();
        first.focus();
      }
    }
  }
</script>

<svelte:window onkeydowncapture={onkey} />

{#if ui.playlistDialog && ui.loggedIn}
  <div class="scrim" role="presentation" onclick={(e) => e.target === e.currentTarget && close()}>
    <div class="dlg" role="dialog" aria-modal="true" aria-labelledby="pl-title" tabindex="-1" bind:this={dlg} in:pop={{ from: 0.96, preset: "snappy" }}>
      <h3 id="pl-title">Add to playlist</h3>
      <p class="for ellipsis">{label}</p>

      <form
        class="new"
        onsubmit={(e) => {
          e.preventDefault();
          create();
        }}
      >
        <input bind:this={input} bind:value={title} placeholder="New playlist name" aria-label="New playlist name" spellcheck="false" maxlength="150" />
        <button type="submit" class="primary" disabled={!title.trim() || busy || !ids.length}><Plus size={15} /> Create</button>
      </form>

      <div class="lists">
        {#if loadErr}
          <div class="state">
            <span>Couldn't load your playlists.</span>
            <button class="retry" onclick={loadLists}>Retry</button>
          </div>
        {:else if !lists}
          {#each Array(3) as _}<div class="sk"></div>{/each}
        {:else if !lists.length}
          <div class="state"><span>No playlists yet. Name one above.</span></div>
        {:else}
          {#each lists as p, i (p.id + ":" + i)}
            <button class="pl" disabled={busy} onclick={() => add(p)}>
              <span class="th"><Art src={p.thumb} size={96} radius={6} /></span>
              <span class="nm ellipsis">{p.title}</span>
            </button>
          {/each}
        {/if}
      </div>

      <div class="foot">
        <button class="ghost" onclick={close}>Cancel</button>
      </div>
    </div>
  </div>
{/if}

<style>
  .scrim {
    position: fixed;
    inset: 0;
    z-index: 100;
    display: grid;
    place-items: center;
    background: rgba(0, 0, 0, 0.5);
  }
  .dlg {
    display: flex;
    flex-direction: column;
    width: min(420px, 90vw);
    max-height: min(560px, 86vh);
    padding: 22px;
    border-radius: 16px;
    background: #17171b;
    border: 1px solid rgba(255, 255, 255, 0.1);
    box-shadow: 0 24px 60px rgba(0, 0, 0, 0.55);
    outline: none;
  }
  h3 {
    margin: 0;
    font-size: 18px;
    font-weight: 650;
  }
  .for {
    margin: 4px 0 16px;
    font-size: 13px;
    color: var(--text-2);
  }
  .new {
    display: flex;
    gap: 8px;
    margin-bottom: 14px;
  }
  input {
    flex: 1;
    min-width: 0;
    height: 40px;
    padding: 0 12px;
    border-radius: 10px;
    border: 1px solid var(--line);
    background: rgba(0, 0, 0, 0.25);
    outline: none;
    font-size: 14px;
    user-select: text;
    transition: border-color 0.15s ease-out;
  }
  input::placeholder {
    color: var(--text-3);
  }
  input:focus-visible {
    border-color: var(--accent);
  }
  .primary {
    display: flex;
    align-items: center;
    gap: 6px;
    height: 40px;
    padding: 0 16px;
    border-radius: 99px;
    background: var(--accent);
    color: #0b0b0e;
    font-weight: 600;
    font-size: 13.5px;
    transition:
      filter 0.15s ease-out,
      opacity 0.15s ease-out;
  }
  .primary:hover:not(:disabled) {
    filter: brightness(1.1);
  }
  .primary:active:not(:disabled) {
    transform: scale(0.97);
  }
  .primary:disabled {
    opacity: 0.4;
    cursor: default;
  }
  .primary:focus-visible,
  .ghost:focus-visible,
  .retry:focus-visible,
  .pl:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }
  .lists {
    flex: 1;
    min-height: 120px;
    overflow-y: auto;
    margin: 0 -8px;
    padding: 0 8px;
  }
  .pl {
    display: flex;
    align-items: center;
    gap: 12px;
    width: 100%;
    height: 52px;
    padding: 0 8px;
    border-radius: 10px;
    text-align: left;
    font-size: 14px;
    font-weight: 500;
    transition: background 0.15s ease-out;
  }
  .pl:hover:not(:disabled) {
    background: var(--surface-hover);
  }
  .pl:active:not(:disabled) {
    background: var(--surface-active);
  }
  .pl:disabled {
    opacity: 0.5;
    cursor: default;
  }
  .th {
    width: 36px;
    flex-shrink: 0;
  }
  .nm {
    min-width: 0;
  }
  .state {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 8px;
    padding: 12px 0;
    font-size: 13.5px;
    color: var(--text-2);
  }
  .retry {
    height: 36px;
    padding: 0 16px;
    border-radius: 99px;
    background: var(--surface-active);
    font-weight: 600;
  }
  .retry:hover {
    background: var(--surface-hover);
  }
  .sk {
    height: 36px;
    margin: 8px 0;
    border-radius: 8px;
    background: var(--surface);
  }
  .foot {
    display: flex;
    justify-content: flex-end;
    margin-top: 14px;
  }
  .ghost {
    height: 36px;
    padding: 0 16px;
    border-radius: 99px;
    font-weight: 600;
    font-size: 13.5px;
    color: var(--text-2);
  }
  .ghost:hover {
    background: var(--surface-hover);
    color: var(--text);
  }
  .ghost:active {
    background: var(--surface-active);
  }
</style>
