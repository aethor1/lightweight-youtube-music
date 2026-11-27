<script lang="ts">
  import type { Link } from "$lib/api";
  import { nav } from "$lib/nav.svelte";
  let { artists, fallback = "" }: { artists: Link[]; fallback?: string } = $props();
</script>

{#if artists.length}
  {#each artists as a, i}
    {#if a.id}
      <button
        class="link"
        onclick={(e) => {
          e.stopPropagation();
          nav.go({ name: "browse", id: a.id! });
        }}>{a.name}</button
      >{:else}<span>{a.name}</span>{/if}{#if i < artists.length - 1}<span>, </span>{/if}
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
