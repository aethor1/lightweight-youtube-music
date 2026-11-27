<script lang="ts">
  import type { Chip } from "$lib/api";

  let { chips, active = null, onpick }: { chips: Chip[]; active?: string | null; onpick: (c: Chip) => void } = $props();
</script>

<div class="chips" role="group" aria-label="Moods">
  {#each chips as c (c.params)}
    <button class:on={active === c.params} aria-pressed={active === c.params} onclick={() => onpick(c)}>{c.title}</button>
  {/each}
</div>

<style>
  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  button {
    height: 36px;
    padding: 0 16px;
    border-radius: 99px;
    background: var(--surface);
    border: 1px solid var(--line);
    font-size: 13.5px;
    font-weight: 550;
    color: var(--text-2);
    transition:
      background 0.15s ease-out,
      color 0.15s ease-out,
      border-color 0.15s ease-out;
  }
  button:hover {
    background: var(--surface-hover);
    color: var(--text);
  }
  button:active {
    background: var(--surface-active);
  }
  button:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }
  button.on {
    background: var(--accent);
    border-color: transparent;
    color: #0b0b0e;
    font-weight: 600;
  }
  button.on:hover {
    filter: brightness(1.08);
  }
  button:disabled {
    opacity: 0.45;
    pointer-events: none;
  }
</style>
