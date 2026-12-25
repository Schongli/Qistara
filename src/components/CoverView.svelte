<script lang="ts">
  // A cover as large as it comes, over everything else. A click or Esc closes it.
  import { tx } from '../lib/i18n.svelte'
  import { artUrl, largeCover } from '../lib/library.svelte'

  let { art, path, title, onclose }: { art: string | null; path: string; title: string; onclose: () => void } = $props()
  let big = $state<string | null>(null)
  $effect(() => void largeCover({ path, art }).then((u) => (big = u), () => {}))
  const focus = (el: HTMLElement) => el.focus()
</script>

<button class="view" aria-label={tx('Close')} {@attach focus} onclick={onclose} onkeydown={(e) => e.key === 'Escape' && (e.stopPropagation(), onclose())}>
  {#if big ?? artUrl(art)}<img src={big ?? artUrl(art)} alt={tx('Cover of {0}', title)} />{/if}
</button>

<style>
  .view { position: fixed; inset: 0; z-index: 80; display: grid; place-items: center; padding: 5vmin; background: rgba(8, 9, 12, 0.86); backdrop-filter: blur(18px); cursor: zoom-out; animation: in 160ms var(--ease-out); }
  img { max-width: 100%; max-height: 90vh; min-width: min(60vmin, 100%); border-radius: var(--r); box-shadow: var(--shadow-pop); object-fit: contain; }
  @keyframes in { from { opacity: 0; } }
  @media (prefers-reduced-motion: reduce) { .view { animation: none; } }
</style>
