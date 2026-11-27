<script lang="ts">
  import { img } from "$lib/api";
  let { art = "", intensity = 1 }: { art?: string; intensity?: number } = $props();
</script>

<div class="bg" style:--k={intensity}>
  {#if art}
    <img src={img(art, 120)} alt="" class="art" loading="lazy" decoding="async" />
  {/if}
  <div class="shade"></div>
</div>

<style>
  .bg {
    position: absolute;
    inset: 0;
    overflow: hidden;
    contain: strict;
    background:
      radial-gradient(100% 100% at 10% 0%, var(--c1), transparent 65%),
      radial-gradient(100% 100% at 100% 10%, var(--c2), transparent 65%),
      radial-gradient(100% 100% at 20% 100%, var(--c3), transparent 65%),
      radial-gradient(100% 100% at 100% 100%, var(--c4), #050506 75%);
  }
  .art {
    position: absolute;
    left: 50%;
    top: 50%;
    width: 120px;
    height: 120px;
    object-fit: cover;
    filter: blur(12px) saturate(1.5);
    opacity: calc(0.5 * var(--k));
    transform: translate(-50%, -50%) scale(12);
  }
  .shade {
    position: absolute;
    inset: 0;
    background:
      radial-gradient(120% 90% at 30% 40%, transparent, rgba(0, 0, 0, 0.35)),
      linear-gradient(to bottom, rgba(0, 0, 0, 0.1), rgba(0, 0, 0, 0.45));
  }
</style>
