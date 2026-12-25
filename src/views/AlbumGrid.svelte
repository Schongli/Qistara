<script lang="ts">
  import { tx } from '../lib/i18n.svelte'
  import Icon from '../components/Icon.svelte'
  import Artwork from '../components/Artwork.svelte'
  import type { Album } from '../lib/library.svelte'
  import { nav } from '../lib/nav.svelte'
  import { queue } from '../lib/queue.svelte'
  import { openMenu, trackMenu } from '../lib/menu.svelte'

  // row: one line that scrolls sideways (Home)
  let { albums, title = '', showArtist = true, row = false }: { albums: Album[]; title?: string; showArtist?: boolean; row?: boolean } = $props()
  // thousands of tiles take half a second to make: the first screens come at once, the rest right after, a few at a time
  let made = $state(120)
  $effect(() => {
    if (made >= albums.length) return
    const t = setTimeout(() => (made += 240), 16)
    return () => clearTimeout(t)
  })
</script>

{#if title}<h1 class="t-title">{title}</h1>{/if}
<div class="grid" class:row data-scroll={row || undefined} role="list">
  {#each albums.slice(0, made) as a (a.key)}
    <div class="tile" data-key={a.key} oncontextmenu={(e) => openMenu(e, trackMenu(a.tracks, { album: a }))} role="listitem">
      <div class="cover">
        <button class="open press" aria-label={tx('Open {0}', a.title)} onclick={() => nav.go({ name: 'album', key: a.key })}>
          <Artwork art={a.art} />
        </button>
        <button class="play press" aria-label={tx('Play {0}', a.title)} onclick={() => queue.play(a.tracks)}><Icon name="Play" size={16} weight="fill" /></button>
      </div>
      <button class="name ellipsis" onclick={() => nav.go({ name: 'album', key: a.key })}>{a.title}</button>
      {#if showArtist}
        <button class="t-sub ellipsis artist" onclick={() => nav.go({ name: 'artists', artist: a.artist })}>{a.artist}</button>
      {:else}
        <div class="t-sub">{a.year ?? ''}</div>
      {/if}
    </div>
  {/each}
</div>

<style>
  h1 { margin: 0 0 20px; }
  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(164px, 1fr)); gap: 26px 22px; }
  .grid.row { grid-template-columns: none; grid-auto-flow: column; grid-auto-columns: 164px; overflow-x: auto; padding-bottom: 8px; scroll-snap-type: x proximity; }
  .row .tile { scroll-snap-align: start; content-visibility: visible; }
  .tile { min-width: 0; content-visibility: auto; contain-intrinsic-size: auto 230px; }
  .cover { position: relative; margin-bottom: 8px; }
  .open { display: block; width: 100%; border-radius: var(--r-art); }
  .play {
    position: absolute; left: 10px; bottom: 10px; width: 30px; height: 30px; border-radius: 50%;
    display: grid; place-items: center; color: #fff; background: rgba(0, 0, 0, 0.45);
    backdrop-filter: blur(12px); opacity: 0; transform: scale(0.9);
    transition: opacity 140ms, transform 140ms var(--ease-out), background-color 120ms;
  }
  .play:hover { background: var(--accent); }
  .tile:hover .play, .play:focus-visible { opacity: 1; transform: none; }
  @media (hover: none) { .play { opacity: 1; transform: none; } }
  @media (max-width: 600px) { .grid { grid-template-columns: repeat(auto-fill, minmax(140px, 1fr)); gap: 20px 14px; } }
  .name { display: block; width: 100%; text-align: left; font-weight: 550; line-height: 17px; }
  .artist { display: block; width: 100%; text-align: left; }
  .artist:hover, .name:hover { text-decoration: underline; text-underline-offset: 2px; }
</style>
