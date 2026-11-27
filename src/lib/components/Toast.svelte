<script lang="ts">
  import { rise, sink } from "$lib/spring";
  import { ui } from "$lib/ui.svelte";
</script>

{#if ui.toast}
  {#key ui.toast.id}
    <div class="toast" in:rise|global={{ y: 20, scale: 0.94, preset: "snappy" }} out:sink={{ y: 10 }}>{ui.toast.text}</div>
  {/key}
{/if}

<style>
  .toast {
    position: fixed;
    left: 50%;
    bottom: calc(var(--playerbar) + 18px);
    translate: -50% 0;
    z-index: 95;
    max-width: 560px;
    padding: 12px 18px;
    border-radius: 14px;
    background: rgba(32, 32, 38, 0.94);
    backdrop-filter: blur(24px);
    border: 1px solid rgba(255, 255, 255, 0.08);
    box-shadow: 0 16px 40px rgba(0, 0, 0, 0.5);
    font-size: 13.5px;
    line-height: 1.4;
  }
</style>
