<script lang="ts">
  import { img } from "$lib/api";
  let {
    src,
    size = 226,
    round = false,
    radius = 10,
    id = undefined,
    wide = false,
  }: { src: string | null | undefined; size?: number; round?: boolean; radius?: number; id?: string; wide?: boolean } = $props();
  let loaded = $state(false);
  let width = $state(0);
  const url = $derived(width > 0 ? img(src, Math.min(size, Math.ceil(width * devicePixelRatio))) : "");
  $effect(() => {
    void url;
    loaded = false;
  });
</script>

<div bind:clientWidth={width} class="art" class:round class:wide {id} style:--r="{radius}px">
  {#if url}
    <img src={url} alt="" class:loaded onload={() => (loaded = true)} loading="lazy" decoding="async" />
  {/if}
</div>

<style>
  .art {
    position: relative;
    width: 100%;
    aspect-ratio: 1;
    border-radius: var(--r);
    overflow: hidden;
    background: linear-gradient(135deg, rgba(255, 255, 255, 0.07), rgba(255, 255, 255, 0.02));
    flex-shrink: 0;
  }
  .wide {
    aspect-ratio: 16 / 9;
  }
  .round {
    border-radius: 50%;
  }
  img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    opacity: 0;
    transform: scale(1.04);
    transition: opacity 200ms ease-out, transform 200ms ease-out;
  }
  img.loaded {
    opacity: 1;
    transform: none;
  }
</style>
