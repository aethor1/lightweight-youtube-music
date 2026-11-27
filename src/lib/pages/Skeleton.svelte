<script lang="ts">
  let { rows = 2 }: { rows?: number } = $props();
</script>

{#each Array(rows) as _, r}
  <div class="sk" style:animation-delay="{r * 120}ms">
    <div class="h"></div>
    <div class="cards">
      {#each Array(7) as _, i}
        <div class="c" style:animation-delay="{i * 60}ms"><div class="a"></div><div class="l"></div><div class="l s"></div></div>
      {/each}
    </div>
  </div>
{/each}

<style>
  .sk {
    margin-bottom: 40px;
  }
  .h {
    width: 220px;
    height: 24px;
    border-radius: 8px;
    margin-bottom: 18px;
  }
  .cards {
    display: flex;
    gap: 22px;
    overflow: hidden;
  }
  .c {
    width: 176px;
    flex-shrink: 0;
  }
  .a {
    aspect-ratio: 1;
    border-radius: 12px;
  }
  .l {
    height: 12px;
    border-radius: 6px;
    margin-top: 12px;
    width: 80%;
  }
  .l.s {
    width: 55%;
    margin-top: 8px;
  }
  .h,
  .a,
  .l {
    background: linear-gradient(90deg, rgba(255, 255, 255, 0.04), rgba(255, 255, 255, 0.09), rgba(255, 255, 255, 0.04));
    background-size: 300% 100%;
    animation: sh 1.6s ease-in-out infinite;
  }
  @keyframes sh {
    0% {
      background-position: 100% 0;
    }
    100% {
      background-position: -200% 0;
    }
  }
</style>
