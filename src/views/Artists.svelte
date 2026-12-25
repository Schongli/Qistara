<script lang="ts">
  import { tx } from '../lib/i18n.svelte'
  import PageHead from '../components/PageHead.svelte'
  import Artwork from '../components/Artwork.svelte'
  import AlbumGrid from './AlbumGrid.svelte'
  import { lib } from '../lib/library.svelte'
  import { nav } from '../lib/nav.svelte'
  import { groupMenu, openMenu, shuffle } from '../lib/menu.svelte'
  import { queue } from '../lib/queue.svelte'
  import { plural } from '../lib/format'

  // the picked artist is part of the route, so Back from one of its albums returns to it
  let { artist }: { artist?: string } = $props()
  const name = $derived(artist ?? lib.artists[0]?.name)
  const a = $derived(lib.artists.find((x) => x.name === name))
  const tracks = $derived(a?.albums.flatMap((al) => al.tracks) ?? [])
</script>

<div class="split">
  <div class="list" data-scroll role="listbox" aria-label={tx('Artists')}>
    {#each lib.artists as ar (ar.name)}
      <button class="item press" class:sel={ar.name === name} role="option" aria-selected={ar.name === name} onclick={() => nav.replace({ name: 'artists', artist: ar.name })} oncontextmenu={(e) => openMenu(e, groupMenu(ar.albums.flatMap((al) => al.tracks), () => nav.replace({ name: 'artists', artist: ar.name }), ar.name))}>
        <Artwork art={ar.art} size="32px" radius="50%" shadow={false} />
        <span class="ellipsis">{ar.name}</span>
      </button>
    {/each}
  </div>
  <div class="detail" data-scroll>
    {#if a}
      <PageHead art={a.art} title={a.name} round meta={[plural(a.albums.length, 'album'), plural(tracks.length, 'song')]} play={() => queue.play(tracks)} shuffle={() => shuffle(tracks)} />
      <AlbumGrid albums={a.albums} showArtist={false} />
    {/if}
  </div>
</div>

<style>
  .split { position: absolute; inset: 0; display: grid; grid-template-columns: 250px 1fr; }
  /* a phone-width window: the list on top, what's chosen below */
  @media (max-width: 600px) { .split { grid-template-columns: 1fr; grid-template-rows: minmax(0, 38%) 1fr; } .list { border-right: 0; border-bottom: 1px solid var(--sep); } .detail { padding: 16px; } }
  .list { overflow-y: auto; padding: calc(var(--bar-h) + 12px) 8px 16px 14px; border-right: 1px solid var(--sep); }
  .item { display: flex; align-items: center; gap: 10px; width: 100%; height: 44px; padding: 0 8px; border-radius: var(--r); text-align: left; content-visibility: auto; contain-intrinsic-size: auto 44px; }
  .item:hover { background: var(--fill); }
  .item.sel { background: var(--fill-2); font-weight: 550; }
  .detail { position: relative; isolation: isolate; overflow-y: auto; padding: calc(var(--bar-h) + 24px) 28px 40px; }
</style>
