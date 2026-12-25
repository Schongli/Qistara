<script lang="ts">
  // Appearance › Background: the playing cover, blurred, or a picture of yours behind the whole app, under as much of the
  // theme's own colour as the slider says, so text stays readable.
  import { artUrl } from '../lib/library.svelte'
  import { queue } from '../lib/queue.svelte'
  import { settings } from '../lib/settings.svelte'

  const cover = $derived(settings.backdrop === 'cover')
  const src = $derived(artUrl(cover ? queue.current?.art : settings.backdropArt))
</script>

<div class="wall" class:cover style:--dim="{Math.round(settings.backdropDim * 100)}%" aria-hidden="true">{#key src}{#if src}<img {src} alt="" />{/if}{/key}</div>

<style>
  .wall { position: absolute; inset: 0; z-index: -1; overflow: hidden; background: var(--bg); }
  img { width: 100%; height: 100%; object-fit: cover; animation: in 500ms var(--ease-out); }
  .wall::after { content: ''; position: absolute; inset: 0; background: color-mix(in srgb, var(--bg) var(--dim), transparent); }
  /* (a quarter-size copy, blurred and scaled up: see Field.svelte) */
  .cover img { position: absolute; left: 37.5%; top: 37.5%; width: 25%; height: 25%; filter: blur(12.5px) saturate(1.4); transform: scale(5); }
  @keyframes in { from { opacity: 0; } }
  @media (prefers-reduced-motion: reduce) { img { animation: none; } }
  @media (prefers-reduced-transparency: reduce) { .wall { display: none; } }
</style>
