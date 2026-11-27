<script lang="ts">
  // Apple-Music-style living backdrop: palette blobs drifting under a heavily
  // blurred copy of the artwork. Only transforms animate, so it stays cheap.
  import { fade } from "svelte/transition";
  let { art = "", intensity = 1 }: { art?: string; intensity?: number } = $props();
</script>

<div class="bg" style:--k={intensity}>
  <div class="blob b1"></div>
  <div class="blob b2"></div>
  <div class="blob b3"></div>
  <div class="blob b4"></div>
  {#key art}
    {#if art}
      <img src={art} alt="" class="art" transition:fade={{ duration: 1400 }} />
    {/if}
  {/key}
  <div class="shade"></div>
  <div class="grain"></div>
</div>

<style>
  .bg {
    position: absolute;
    inset: 0;
    overflow: hidden;
    background: color-mix(in srgb, var(--c1) 55%, #050506);
    contain: strict;
  }
  .blob {
    position: absolute;
    width: 90vmax;
    height: 90vmax;
    border-radius: 50%;
    opacity: calc(0.9 * var(--k));
    will-change: transform;
  }
  .b1 {
    background: radial-gradient(circle, var(--c1) 0%, transparent 62%);
    left: -30vmax;
    top: -35vmax;
    animation: d1 26s ease-in-out infinite alternate;
  }
  .b2 {
    background: radial-gradient(circle, var(--c2) 0%, transparent 62%);
    right: -35vmax;
    top: -20vmax;
    animation: d2 32s ease-in-out infinite alternate;
  }
  .b3 {
    background: radial-gradient(circle, var(--c3) 0%, transparent 62%);
    left: -10vmax;
    bottom: -45vmax;
    animation: d3 38s ease-in-out infinite alternate;
  }
  .b4 {
    background: radial-gradient(circle, var(--accent) 0%, transparent 60%);
    right: -30vmax;
    bottom: -40vmax;
    opacity: calc(0.35 * var(--k));
    animation: d4 44s ease-in-out infinite alternate;
  }
  @keyframes d1 {
    to {
      transform: translate(22vmax, 18vmax) scale(1.15) rotate(40deg);
    }
  }
  @keyframes d2 {
    to {
      transform: translate(-26vmax, 22vmax) scale(0.9) rotate(-50deg);
    }
  }
  @keyframes d3 {
    to {
      transform: translate(30vmax, -20vmax) scale(1.2) rotate(30deg);
    }
  }
  @keyframes d4 {
    to {
      transform: translate(-24vmax, -26vmax) scale(1.1);
    }
  }
  .art {
    position: absolute;
    inset: -20%;
    width: 140%;
    height: 140%;
    object-fit: cover;
    filter: blur(90px) saturate(1.5);
    opacity: 0.5;
    transform: translateZ(0);
  }
  .shade {
    position: absolute;
    inset: 0;
    background:
      radial-gradient(120% 90% at 30% 40%, transparent, rgba(0, 0, 0, 0.35)),
      linear-gradient(to bottom, rgba(0, 0, 0, 0.1), rgba(0, 0, 0, 0.45));
  }
  .grain {
    position: absolute;
    inset: 0;
    opacity: 0.06;
    mix-blend-mode: overlay;
    background-image: url("data:image/svg+xml;utf8,<svg xmlns='http://www.w3.org/2000/svg' width='160' height='160'><filter id='n'><feTurbulence type='fractalNoise' baseFrequency='.85' numOctaves='2' stitchTiles='stitch'/></filter><rect width='100%' height='100%' filter='url(%23n)'/></svg>");
  }
</style>
