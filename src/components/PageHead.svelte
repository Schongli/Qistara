<script lang="ts">
  // The top of an album, artist or playlist page, wherever it comes from: its cover in its own light, its name, what's
  // known about it, and what can be done with it. Scrolled away, its name and Play move into the bar (TopBar).
  import { tx } from '../lib/i18n.svelte'
  import type { Snippet } from 'svelte'
  import Artwork from './Artwork.svelte'
  import Field from './Field.svelte'
  import Icon from './Icon.svelte'
  import { ui } from '../lib/nav.svelte'

  let { art, covers = [], title, name, by, meta = [], note = '', round = false, play, shuffle, actions, zoom }: {
    art: string | null
    /** four covers make a mosaic (a playlist) */
    covers?: string[]
    title: string
    /** drawn in the title's place (a field to rename it) */
    name?: Snippet
    by?: Snippet
    meta?: unknown[]
    note?: string
    round?: boolean
    play?: (() => unknown) | null
    shuffle?: (() => unknown) | null
    actions?: Snippet
    /** a file whose cover can be seen full size */
    zoom?: string
  } = $props()

  $effect(() => {
    ui.headline = { title, play: play ?? null }
    return () => (ui.headline = null)
  })
  const watch = (el: HTMLElement) => {
    const io = new IntersectionObserver(([e]) => (ui.past = !e.isIntersecting && e.boundingClientRect.top < 100), { rootMargin: '-48px 0px 0px' })
    io.observe(el)
    return () => (io.disconnect(), (ui.past = false))
  }
</script>

<Field {art} />
<header class="head">
  <div class="art">
    {#if covers.length >= 4}
      <div class="mosaic">{#each covers.slice(0, 4) as c (c)}<Artwork art={c} radius="0" shadow={false} />{/each}</div>
    {:else if zoom !== undefined && art}
      <button class="zoom press" aria-label={tx('See the cover full size')} class:round onclick={() => (ui.cover = { art, path: zoom, title })}><Artwork {art} radius={round ? '50%' : undefined} /></button>
    {:else}
      <Artwork {art} radius={round ? '50%' : undefined} />
    {/if}
  </div>
  <div class="info">
    {#if name}{@render name()}{:else}<h1>{title}</h1>{/if}
    {#if by}<div class="by">{@render by()}</div>{/if}
    {#if meta.some(Boolean)}<p class="meta">{#each meta.filter(Boolean) as m, i (i)}<span>{m}</span>{/each}</p>{/if}
    {#if note}<p class="note">{note}</p>{/if}
    <div class="acts" {@attach watch}>
      {#if play !== undefined}<button class="btn primary big press" disabled={!play} onclick={() => play?.()}><Icon name="Play" size={16} weight="fill" />{tx('Play')}</button>{/if}
      {#if shuffle !== undefined}<button class="btn round-btn press" disabled={!shuffle} aria-label={tx('Shuffle')} title={tx('Shuffle')} onclick={() => shuffle?.()}><Icon name="Shuffle" size={17} weight="bold" /></button>{/if}
      {@render actions?.()}
    </div>
  </div>
</header>

<style>
  .head { display: flex; gap: 30px; align-items: flex-end; margin-bottom: 30px; --text-2: color-mix(in srgb, var(--text) 76%, transparent); --fill-2: color-mix(in srgb, var(--text) 12%, transparent); }
  .art { flex: none; width: clamp(150px, 24%, 232px); }
  .zoom { display: block; width: 100%; cursor: zoom-in; border-radius: var(--r-art); }
  .zoom.round { border-radius: 50%; }
  .mosaic { display: grid; grid-template-columns: 1fr 1fr; border-radius: var(--r-art); overflow: hidden; box-shadow: var(--shadow-art); }
  .info { min-width: 0; flex: 1; }
  h1 { margin: 0; font-size: clamp(30px, 4.4vw, 56px); font-weight: 750; line-height: 1.04; letter-spacing: -0.033em; text-wrap: balance; overflow-wrap: anywhere; unicode-bidi: plaintext; }
  .by { margin-top: 10px; font-size: 15px; font-weight: 650; }
  .meta, .note { margin: 6px 0 0; font-size: 13px; color: var(--text-2); font-variant-numeric: tabular-nums; }
  .meta span { display: inline-block; }
  .meta span + span::before { content: '·'; margin: 0 7px; }
  .note { max-width: 65ch; line-height: 1.5; }
  .acts { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; margin-top: 20px; }
  .acts :global(.icon-btn) { width: 40px; height: 40px; border-radius: 50%; }
  .btn:disabled { opacity: 0.5; }
  @media (max-width: 600px) { .head { flex-direction: column; align-items: flex-start; gap: 16px; } .art { width: min(200px, 56vw); } }
</style>
