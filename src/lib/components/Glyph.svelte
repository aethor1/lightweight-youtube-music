<script lang="ts">
  // Filled transport glyphs (lucide's are stroke-only, which reads thin at large sizes).
  let { name, size = 20 }: { name: "play" | "pause" | "next" | "prev"; size?: number } = $props();
</script>

<svg width={size} height={size} viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
  {#if name === "play"}
    <path d="M7.2 4.4c0-1.1 1.2-1.8 2.2-1.2l11 7.1c.9.6.9 1.9 0 2.5l-11 7.1c-1 .6-2.2-.1-2.2-1.2V4.4z" />
  {:else if name === "pause"}
    <rect x="5.5" y="3.5" width="4.6" height="17" rx="1.6" />
    <rect x="13.9" y="3.5" width="4.6" height="17" rx="1.6" />
  {:else if name === "next"}
    <path d="M3.5 6.1c0-.9 1-1.4 1.7-.9l7.1 5c.6.4.6 1.3 0 1.7l-7.1 5c-.7.5-1.7 0-1.7-.9V6.1z" />
    <path d="M12 6.1c0-.9 1-1.4 1.7-.9l7.1 5c.6.4.6 1.3 0 1.7l-7.1 5c-.7.5-1.7 0-1.7-.9V6.1z" />
  {:else}
    <path d="M20.5 6.1c0-.9-1-1.4-1.7-.9l-7.1 5c-.6.4-.6 1.3 0 1.7l7.1 5c.7.5 1.7 0 1.7-.9V6.1z" />
    <path d="M12 6.1c0-.9-1-1.4-1.7-.9l-7.1 5c-.6.4-.6 1.3 0 1.7l7.1 5c.7.5 1.7 0 1.7-.9V6.1z" />
  {/if}
</svg>
