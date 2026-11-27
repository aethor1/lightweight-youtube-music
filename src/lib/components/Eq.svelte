<script lang="ts">
  import { player } from "$lib/player.svelte";
  let { playing = player.snap.playing }: { playing?: boolean } = $props();
</script>

<span class="eq" class:playing={playing && player.snap.playing && !player.snap.loading && player.documentVisible}>
  <i></i><i></i><i></i>
</span>

<style>
  .eq {
    display: inline-flex;
    align-items: flex-end;
    gap: 2px;
    height: 14px;
    width: 14px;
  }
  i {
    flex: 1;
    height: 100%;
    transform: scaleY(0.3);
    transform-origin: bottom;
    border-radius: 2px;
    background: var(--accent);
  }
  .playing i {
    animation: b 0.9s ease-in-out infinite;
  }
  .playing i:nth-child(2) {
    animation-delay: -0.3s;
    animation-duration: 0.8s;
  }
  .playing i:nth-child(3) {
    animation-delay: -0.55s;
    animation-duration: 1s;
  }
  @keyframes b {
    0%,
    100% {
      transform: scaleY(0.25);
    }
    50% {
      transform: scaleY(1);
    }
  }
</style>
