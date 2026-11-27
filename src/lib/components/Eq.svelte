<script lang="ts">
  let { playing = true }: { playing?: boolean } = $props();
</script>

<span class="eq" class:playing>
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
    height: 30%;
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
      height: 25%;
    }
    50% {
      height: 100%;
    }
  }
</style>
