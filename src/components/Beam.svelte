<script lang="ts">
  // The song's length as the beam of a balance: marked like a ruler, with a needle where it plays. A Slider underneath
  // (Slider.svelte), so it's dragged, clicked and stepped through with the keyboard like any other.
  import { tx } from '../lib/i18n.svelte'
  import Slider from './Slider.svelte'
  import { time } from '../lib/format'

  let { at, max, onseek }: { at: number; max: number; onseek: (s: number) => void } = $props()
  let width = $state(800)
  // marks far enough apart to read, for a two-minute song and a two-hour mix alike
  const px = $derived(width / max)
  const every = $derived([5, 10, 30, 60, 300, 600, 1800].find((s) => s * px >= 5) ?? 3600)
  const named = $derived([30, 60, 120, 300, 600, 1800, 3600].find((s) => s * px >= 72 && s >= every) ?? 7200)
  const marks = $derived(Array.from({ length: Math.floor(max / every) + 1 }, (_, i) => i * every))
  const times = $derived(marks.filter((s) => s && s % named === 0 && (max - s) * px > 34))
</script>

<div class="beam" bind:clientWidth={width}>
  <svg viewBox="0 0 {width} 14" aria-hidden="true"><path d={marks.map((s) => `M${(s * px).toFixed(1)} 0V${s % named === 0 ? 13 : s % (every * 6) === 0 ? 9 : 5}`).join('')} /></svg>
  {#each times as s (s)}<small style:left="{s * px}px" aria-hidden="true">{time(s)}</small>{/each}
  <Slider class="beam-line" label={tx('Seek')} value={at} {max} tip={time} onchange={onseek} />
  <span class="now" class:turned={max && at / max > 0.9} style:left="{max ? Math.min(100, (at / max) * 100) : 0}%" aria-hidden="true">{time(at)}</span>
</div>

<style>
  .beam { position: relative; height: 44px; padding-top: 2px; }
  svg { position: absolute; top: 11px; left: 0; width: 100%; height: 14px; overflow: visible; }
  path { stroke: color-mix(in srgb, var(--text) 40%, transparent); stroke-width: 1; fill: none; }
  small { position: absolute; top: 26px; transform: translateX(-50%); font-size: 11px; color: var(--text-2); font-variant-numeric: tabular-nums; }
  .now { position: absolute; top: 27px; padding-left: 12px; font-size: 12px; font-weight: 650; font-variant-numeric: tabular-nums; pointer-events: none; text-shadow: 0 0 6px var(--bg), 0 0 6px var(--bg); }
  .now.turned { transform: translateX(-100%); padding: 0 12px 0 0; }
  .beam :global(.track) { height: 1px; border-radius: 0; background: color-mix(in srgb, var(--text) 32%, transparent); overflow: visible; }
  .beam :global(.slider:hover .track), .beam :global(.dragging .track) { height: 1px; }
  .beam :global(.fill) { height: 3px; margin-top: -1px; background: var(--accent); }
  /* the knob is the needle: a blade over the beam, standing on its fulcrum */
  .beam :global(.knob) { width: 2px; height: 30px; margin: -9px 0 0 -1px; border-radius: 0; background: var(--accent); box-shadow: none; opacity: 1; transform: none; }
  .beam :global(.knob)::after { content: ''; position: absolute; left: -5px; bottom: -7px; border: 6px solid transparent; border-top: 0; border-bottom: 8px solid var(--accent); }
</style>
