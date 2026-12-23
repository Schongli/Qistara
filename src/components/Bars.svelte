<script lang="ts">
  // Columns for one measure over time (Your Stats). Each says its value when pointed at or focused.
  import type { Bar } from '../lib/recap'

  let { bars, value, format, label }: { bars: Bar[]; value: (b: Bar) => number; format: (b: Bar) => string; label: string } = $props()
  const max = $derived(Math.max(1, ...bars.map(value)))
  // room for a name under every column, or under every few
  const every = $derived(bars.length > 24 ? 5 : bars.length > 14 ? 3 : 1)
  let at = $state<number | null>(null)
</script>

<div class="chart" role="list" aria-label={label} onpointerleave={() => (at = null)}>
  {#each bars as b, i (i)}
    <!-- svelte-ignore a11y_no_noninteractive_tabindex (each column's value is read with the arrow of Tab) -->
    <div class="slot" role="listitem" tabindex="0" aria-label="{b.title}: {format(b)}" onpointerenter={() => (at = i)} onfocus={() => (at = i)} onblur={() => (at = null)}>
      <div class="plot"><div class="bar" class:none={!value(b)} style:height="{(value(b) / max) * 100}%"></div></div>
      <span class="name" aria-hidden="true">{i % every === 0 ? b.label : ''}</span>
      {#if at === i}
        <div class="tip" class:left={i > bars.length * 0.8} class:right={i < bars.length * 0.2} aria-hidden="true"><strong>{format(b)}</strong><span>{b.title}</span></div>
      {/if}
    </div>
  {/each}
</div>

<style>
  .chart { display: flex; height: 150px; }
  .slot { position: relative; flex: 1; min-width: 0; display: flex; flex-direction: column; }
  .slot:focus-visible { outline-offset: -2px; }
  .plot { flex: 1; display: flex; align-items: flex-end; justify-content: center; border-bottom: 1px solid var(--sep); }
  .bar { width: calc(100% - 2px); max-width: 24px; min-height: 2px; border-radius: 4px 4px 0 0; background: var(--accent); }
  .bar.none { min-height: 0; }
  .slot:hover .bar, .slot:focus-visible .bar { filter: brightness(1.15); }
  .name { height: 20px; padding-top: 5px; font-size: 11px; line-height: 15px; color: var(--text-2); text-align: center; white-space: nowrap; overflow: visible; font-variant-numeric: tabular-nums; }
  .tip {
    position: absolute; z-index: 5; bottom: calc(100% - 14px); left: 50%; transform: translateX(-50%); display: grid; padding: 6px 10px; border-radius: var(--r-sm);
    background: var(--bg-2); border: 1px solid var(--sep); box-shadow: var(--shadow-pop); white-space: nowrap; font-size: 12px; pointer-events: none;
  }
  .tip.right { left: 0; transform: none; }
  .tip.left { left: auto; right: 0; transform: none; }
  .tip span { color: var(--text-2); }
</style>
