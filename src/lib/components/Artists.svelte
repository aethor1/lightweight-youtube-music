<script lang="ts">
  import type { Link } from "$lib/api";
  import { nav } from "$lib/nav.svelte";
  import { ui } from "$lib/ui.svelte";
  let { artists, fallback = "" }: { artists: Link[]; fallback?: string } = $props();
</script>

{#if artists.length}
  {#each artists as a, i}
    <button class="link" onclick={(e) => {
      e.stopPropagation();
      ui.nowPlaying = false;
      nav.go(a.id ? { name: "browse", id: a.id } : { name: "search", q: a.name });
    }}>{a.name}</button>{#if i < artists.length - 1}<span>, </span>{/if}
  {/each}
{:else}
  <span>{fallback}</span>
{/if}

<style>
  button {
    display: inline;
    font-size: inherit;
    color: inherit;
  }
</style>
