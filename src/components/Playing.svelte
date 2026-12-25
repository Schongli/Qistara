<script lang="ts">
  import { tx } from '../lib/i18n.svelte'
  // Three bars that move while playing, a still icon when paused (or with reduced motion).
  let { paused }: { paused: boolean } = $props()
</script>

<span class="eq" class:paused role="img" aria-label={paused ? tx('Paused') : tx('Now playing')}><i></i><i></i><i></i></span>

<style>
  .eq { display: inline-flex; align-items: flex-end; gap: 2px; width: 12px; height: 11px; }
  /* (scaled, not resized: the page isn't laid out again for every frame, all the time music plays) */
  i { flex: 1; height: 100%; background: var(--accent); border-radius: 1px; transform: scaleY(0.4); transform-origin: bottom; animation: b 0.9s ease-in-out infinite alternate; }
  i:nth-child(2) { animation-delay: -0.45s; transform: scaleY(0.9); }
  i:nth-child(3) { animation-delay: -0.2s; transform: scaleY(0.6); }
  .paused i { animation-play-state: paused; }
  @keyframes b { from { transform: scaleY(0.25); } to { transform: none; } }
  @media (prefers-reduced-motion: reduce) { i { animation: none; } }
</style>
