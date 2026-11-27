<script lang="ts">
  import { Volume1, Volume2, VolumeX } from "@lucide/svelte";
  import { player } from "$lib/player.svelte";

  let { width = 96 }: { width?: number } = $props();
  let track: HTMLDivElement;
  let drag = $state(false);
  let saved = 0.8;

  const v = $derived(player.snap.volume);
  function set(e: PointerEvent) {
    const r = track.getBoundingClientRect();
    player.volume(Math.min(1, Math.max(0, (e.clientX - r.left) / r.width)));
  }
  function mute() {
    if (v > 0) {
      saved = v;
      player.volume(0);
    } else player.volume(saved || 0.8);
  }
  function wheel(e: WheelEvent) {
    e.preventDefault();
    player.volume(Math.min(1, Math.max(0, v - Math.sign(e.deltaY) * 0.05)));
  }
</script>

<div class="vol" class:drag onwheel={wheel}>
  <button class="press" onclick={mute} title="Mute">
    {#if v === 0}<VolumeX size={18} />{:else if v < 0.5}<Volume1 size={18} />{:else}<Volume2 size={18} />{/if}
  </button>
  <div
    class="track"
    style:width="{width}px"
    bind:this={track}
    role="slider"
    tabindex="-1"
    aria-valuenow={v}
    onpointerdown={(e) => {
      drag = true;
      track.setPointerCapture(e.pointerId);
      set(e);
    }}
    onpointermove={(e) => drag && set(e)}
    onpointerup={() => (drag = false)}
  >
    <div class="rail"><div class="fill" style:transform="scaleX({v})"></div></div>
  </div>
</div>

<style>
  .vol {
    display: flex;
    align-items: center;
    gap: 8px;
    color: var(--text-2);
  }
  button {
    display: grid;
    place-items: center;
    width: 30px;
    height: 30px;
    border-radius: 50%;
  }
  button:hover {
    color: var(--text);
  }
  button:focus-visible,
  .track:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }
  button:active {
    transform: scale(0.94);
  }
  .track {
    height: 18px;
    display: flex;
    align-items: center;
    cursor: pointer;
    touch-action: none;
  }
  .rail {
    width: 100%;
    height: 4px;
    border-radius: 4px;
    background: rgba(255, 255, 255, 0.14);
    overflow: hidden;
  }
  .track:hover .rail,
  .drag .rail {
    height: 7px;
  }
  .fill {
    height: 100%;
    background: var(--text-2);
    transform-origin: left;
  }
  .track:hover .fill,
  .drag .fill {
    background: var(--accent);
  }
</style>
