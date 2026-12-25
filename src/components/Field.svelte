<script lang="ts">
  // The light of a cover behind the top of a page: the picture itself, blurred until only its colours are left. (A
  // quarter-size copy is blurred and then scaled up, which costs the GPU a sixteenth.)
  import { isDark } from '../lib/appearance.svelte'
  import { artUrl } from '../lib/library.svelte'

  let { art, height = 440 }: { art: string | null | undefined; height?: number } = $props()
  const url = $derived(artUrl(art))
</script>

<div class="field" class:light={!isDark()} style:height="{height}px" aria-hidden="true">{#key url}{#if url}<img src={url} alt="" />{/if}{/key}</div>

<style>
  /* it runs out towards the scroll bar, whose strip it can't reach */
  .field {
    position: absolute; z-index: -1; inset: 0 0 auto 0; overflow: hidden; pointer-events: none;
    mask: linear-gradient(#000 25%, transparent) intersect, linear-gradient(to left, transparent, #000 72px);
  }
  img {
    position: absolute; left: -5%; top: -20%; width: 27.5%; height: 35%; object-fit: cover; transform: scale(4); transform-origin: 0 0;
    filter: blur(16px) saturate(1.35) brightness(0.58); opacity: 0.85; animation: in 600ms var(--ease-out);
  }
  .light img { filter: blur(16px) saturate(1.2) brightness(1.3); opacity: 0.4; }
  @keyframes in { from { opacity: 0; } }
  @media (prefers-reduced-motion: reduce) { img { animation: none; } }
  @media (prefers-reduced-transparency: reduce) { .field { display: none; } }
</style>
