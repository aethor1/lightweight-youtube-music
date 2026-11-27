<script lang="ts">
  import { fmtTime } from "$lib/api";
  import { player } from "$lib/player.svelte";

  let { big = false, times = true }: { big?: boolean; times?: boolean } = $props();

  let track: HTMLDivElement;
  let dragging = $state(false);
  let hover = $state(false);
  let dragPos = $state(0);
  let hoverX = $state(0);

  const dur = $derived(player.dur || player.current?.duration || 0);
  const shown = $derived(dragging ? dragPos : player.pos);
  const frac = $derived(dur > 0 ? Math.min(1, shown / dur) : 0);

  function at(e: PointerEvent) {
    const r = track.getBoundingClientRect();
    return Math.min(1, Math.max(0, (e.clientX - r.left) / r.width));
  }
  function down(e: PointerEvent) {
    if (!dur) return;
    dragging = true;
    track.setPointerCapture(e.pointerId);
    dragPos = at(e) * dur;
  }
  function move(e: PointerEvent) {
    hoverX = at(e);
    if (dragging) dragPos = hoverX * dur;
  }
  function up(e: PointerEvent) {
    if (!dragging) return;
    dragging = false;
    player.seek(at(e) * dur);
  }
</script>

<div class="scrub" class:big class:active={hover || dragging}>
  {#if times}<span class="t">{fmtTime(shown)}</span>{/if}
  <div
    class="track"
    bind:this={track}
    role="slider"
    tabindex="-1"
    aria-valuenow={shown}
    aria-valuemin={0}
    aria-valuemax={dur}
    onpointerdown={down}
    onpointermove={move}
    onpointerup={up}
    onpointerenter={() => (hover = true)}
    onpointerleave={() => (hover = false)}
  >
    <div class="rail">
      <div class="fill" style:transform="scaleX({frac})"></div>
      {#if hover && !dragging && dur}
        <div class="ghost" style:transform="scaleX({hoverX})"></div>
      {/if}
    </div>
    <div class="knob" style:left="{frac * 100}%"></div>
    {#if (hover || dragging) && dur}
      <div class="tip" style:left="{(dragging ? frac : hoverX) * 100}%">{fmtTime((dragging ? frac : hoverX) * dur)}</div>
    {/if}
  </div>
  {#if times}<span class="t r">{fmtTime(dur)}</span>{/if}
</div>

<style>
  .scrub {
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
  }
  .t {
    font-size: 11px;
    font-variant-numeric: tabular-nums;
    color: var(--text-3);
    min-width: 34px;
  }
  .t.r {
    text-align: right;
  }
  .big .t {
    font-size: 12px;
    color: var(--text-2);
  }
  .track {
    position: relative;
    flex: 1;
    height: 18px;
    display: flex;
    align-items: center;
    cursor: pointer;
    touch-action: none;
  }
  .rail {
    position: relative;
    width: 100%;
    height: 4px;
    border-radius: 4px;
    background: rgba(255, 255, 255, 0.14);
    overflow: hidden;
    transition: height var(--spring-snappy-ms) var(--spring-snappy);
  }
  .big .rail {
    height: 6px;
    background: rgba(255, 255, 255, 0.2);
  }
  .active .rail {
    height: 7px;
  }
  .big.active .rail {
    height: 10px;
  }
  .fill,
  .ghost {
    position: absolute;
    inset: 0;
    transform-origin: left;
    border-radius: inherit;
  }
  .fill {
    background: var(--text);
    opacity: 0.9;
  }
  .active .fill {
    background: var(--accent);
    opacity: 1;
  }
  .ghost {
    background: rgba(255, 255, 255, 0.12);
  }
  .knob {
    position: absolute;
    width: 14px;
    height: 14px;
    margin-left: -7px;
    border-radius: 50%;
    background: #fff;
    box-shadow: 0 2px 8px rgba(0, 0, 0, 0.4);
    transform: scale(0);
    transition: transform var(--spring-bouncy-ms) var(--spring-bouncy);
    pointer-events: none;
  }
  .active .knob {
    transform: scale(1);
  }
  .tip {
    position: absolute;
    bottom: 22px;
    transform: translateX(-50%);
    padding: 3px 7px;
    border-radius: 6px;
    background: rgba(20, 20, 24, 0.9);
    backdrop-filter: blur(10px);
    font-size: 11px;
    font-variant-numeric: tabular-nums;
    pointer-events: none;
    white-space: nowrap;
  }
</style>
