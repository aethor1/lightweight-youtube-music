<script lang="ts">
  import { onMount } from "svelte";
  import { Search, X, Music2 } from "@lucide/svelte";
  import { api, img, type Item } from "$lib/api";
  import { nav, open } from "$lib/nav.svelte";
  import { ui } from "$lib/ui.svelte";

  let dialog: HTMLDialogElement;
  let input: HTMLInputElement;
  let rows = $state<Item[]>([]);
  let highlighted = $state(-1);
  let loading = $state(false);
  let err = $state("");

  onMount(() => {
    dialog.showModal();
    input.focus();
  });

  $effect(() => {
    const q = ui.searchQ.trim();
    let active = true;
    rows = [];
    highlighted = -1;
    err = "";
    loading = !!q;
    const timer = setTimeout(async () => {
      if (!q) return;
      try {
        const page = await api.search(q);
        if (!active) return;
        const top = page.shelves.find((s) => s.layout === "top")?.items[0];
        const items = page.shelves.flatMap((s) => s.items);
        const ordered = [
          ...(top ? [top] : []),
          ...items.filter((it) => it.kind === "song"),
          ...items.filter((it) => ["artist", "album", "playlist"].includes(it.kind)),
          ...items.filter((it) => it.kind === "video"),
        ];
        const seen = new Set<string>();
        rows = ordered.filter((it) => {
          const key = `${it.kind}:${it.id}`;
          if (seen.has(key)) return false;
          seen.add(key);
          return true;
        }).slice(0, 8);
      } catch (e) {
        if (active) err = String(e);
      } finally {
        if (active) loading = false;
      }
    }, 200);
    return () => { active = false; clearTimeout(timer); };
  });

  function choose(item: Item) {
    open(item);
    ui.searchOpen = false;
  }

  function keys(e: KeyboardEvent) {
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      if (!rows.length) return;
      highlighted = highlighted < 0
        ? (e.key === "ArrowDown" ? 0 : rows.length - 1)
        : (highlighted + (e.key === "ArrowDown" ? 1 : -1) + rows.length) % rows.length;
      document.getElementById(`search-result-${highlighted}`)?.scrollIntoView({ block: "nearest" });
    } else if (e.key === "Enter" && !e.isComposing) {
      e.preventDefault();
      if (rows[highlighted]) choose(rows[highlighted]);
      else if (ui.searchQ.trim()) {
        nav.go({ name: "search", q: ui.searchQ.trim() });
        ui.searchOpen = false;
      }
    }
  }
</script>

<dialog bind:this={dialog} aria-label="Search music" oncancel={() => (ui.searchOpen = false)} onclick={(e) => { if (e.target === dialog) ui.searchOpen = false; }}>
  <div class="panel">
    <div class="field">
      <Search size={19} />
      <input bind:this={input} bind:value={ui.searchQ} onkeydown={keys} role="combobox" aria-label="Search music" aria-autocomplete="list" aria-expanded="true" aria-controls="search-results" aria-activedescendant={highlighted >= 0 ? `search-result-${highlighted}` : undefined} placeholder="Songs, albums, artists, playlists" spellcheck="false" />
      <button class="close" onclick={() => (ui.searchOpen = false)} aria-label="Close search"><X size={17} /></button>
    </div>
    <div class="results" id="search-results" role="listbox" aria-label="Search results" aria-busy={loading}>
      {#each rows as item, i (item.kind + item.id)}
        <button class="result" class:highlighted={highlighted === i} role="option" aria-selected={highlighted === i} id="search-result-{i}" tabindex="-1" onpointermove={() => (highlighted = i)} onmousedown={(e) => e.preventDefault()} onclick={() => choose(item)}>
          <span class="art" class:round={item.kind === "artist"}>
            {#if item.thumb}<img src={img(item.thumb, 80)} alt="" loading="lazy" decoding="async" />{:else}<Music2 size={18} />{/if}
          </span>
          <span class="meta"><span class="title ellipsis">{item.title}</span><span class="sub ellipsis">{item.subtitle || item.kind}</span></span>
        </button>
      {/each}
    </div>
    <p class="status" role="status">{err || (loading ? "Searching…" : !ui.searchQ.trim() ? "Search YouTube Music" : !rows.length ? "No results. Try another search." : "Enter opens a result. Enter without a selection shows all results.")}</p>
  </div>
</dialog>

<style>
  dialog { width: min(620px, calc(100vw - 40px)); max-height: 78vh; margin: 14vh auto 0; padding: 0; border: 0; border-radius: 14px; color: var(--text); background: transparent; overflow: visible; }
  dialog::backdrop { background: rgba(0, 0, 0, 0.62); }
  .panel { overflow: hidden; border: 1px solid var(--line); border-radius: 14px; background: var(--bg-raised); box-shadow: 0 24px 70px #0008; }
  .field { display: flex; align-items: center; gap: 12px; height: 58px; padding: 0 14px 0 18px; border-bottom: 1px solid var(--line); color: var(--text-2); }
  input { flex: 1; min-width: 0; height: 40px; border: 0; border-radius: 4px; outline: none; background: transparent; font-size: 15px; user-select: text; }
  input::placeholder { color: var(--text-3); }
  input:hover { background: var(--surface); }
  input:active { background: var(--surface-hover); }
  input:focus-visible { outline: 1px solid var(--accent); outline-offset: 3px; }
  .close { width: 28px; height: 28px; display: grid; place-items: center; border-radius: 7px; }
  .results { max-height: min(448px, 58vh); overflow-y: auto; padding: 6px; }
  .results:empty { display: none; }
  .result { display: flex; align-items: center; gap: 12px; width: 100%; min-height: 54px; padding: 7px 10px; border-radius: 8px; text-align: left; }
  .art { width: 40px; height: 40px; flex-shrink: 0; display: grid; place-items: center; overflow: hidden; border-radius: 6px; background: var(--surface-active); color: var(--text-3); }
  .art.round { border-radius: 50%; }
  img { width: 100%; height: 100%; object-fit: cover; }
  .meta { display: flex; flex-direction: column; gap: 3px; min-width: 0; }
  .title { font-size: 13px; font-weight: 600; }
  .sub, .status { font-size: 12px; color: var(--text-3); }
  .status { margin: 0; padding: 12px 18px; border-top: 1px solid var(--line); }
  button { transition: transform 150ms ease-out; }
  button:hover, .highlighted { background: var(--surface-hover); }
  button:active { background: var(--surface-active); transform: scale(0.98); }
  button:focus-visible { outline: 2px solid var(--accent); outline-offset: -2px; }
</style>
