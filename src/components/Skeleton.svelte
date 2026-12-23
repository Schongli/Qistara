<script lang="ts">
  // What a page of songs or cards will look like, shown while it loads.
  let { rows = 0, cards = 0, label = 'Loading' }: { rows?: number; cards?: number; label?: string } = $props()
</script>

<div role="status" aria-label={label}>
  {#each { length: rows } as _, i (i)}
    <div class="row"><span class="skel art"></span><span class="lines"><span class="skel" style:width="{34 + ((i * 17) % 30)}%"></span><span class="skel sub" style:width="{18 + ((i * 11) % 16)}%"></span></span></div>
  {/each}
  {#if cards}
    <div class="skel head"></div>
    <div class="cards">
      {#each { length: cards } as _, i (i)}<div><div class="skel cover"></div><div class="skel line" style:width="{60 + ((i * 13) % 30)}%"></div></div>{/each}
    </div>
  {/if}
</div>

<style>
  .row { display: flex; align-items: center; gap: 12px; height: calc(50px * var(--density)); padding: 0 8px 0 48px; }
  .art { width: 34px; height: 34px; flex: none; }
  .lines { flex: 1; display: grid; gap: 7px; }
  .lines .skel, .line { height: 9px; }
  .lines .sub { height: 7px; }
  .head { width: 180px; height: 18px; margin-bottom: 14px; }
  .cards { display: grid; grid-auto-flow: column; grid-auto-columns: 164px; gap: 22px; overflow: hidden; margin-bottom: 30px; }
  .cover { aspect-ratio: 1; border-radius: var(--r-art); margin-bottom: 10px; }
  @media (max-width: 600px) { .row { padding-left: 32px; } }
</style>
