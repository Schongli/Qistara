<script lang="ts">
  import { tx } from '../lib/i18n.svelte'
  // Home: shelves made from your own library and listening, and what's new from the artists you follow.
  import AlbumGrid from './AlbumGrid.svelte'
  import { lib, type Album } from '../lib/library.svelte'
  import { pins } from '../lib/pins.svelte'
  import { nav, type Route } from '../lib/nav.svelte'
  import RemoteGrid from '../components/RemoteGrid.svelte'
  import { newReleases } from '../lib/follow.svelte'
  import { revive } from '../lib/youtube.svelte'
  import { openItem, playItem, songCard, type Item } from '../lib/ytmusic.svelte'
  import { saved } from '../lib/ytsaved.svelte'

  const hour = new Date().getHours()
  const greeting = hour < 5 ? tx('Good night') : hour < 12 ? tx('Good morning') : hour < 18 ? tx('Good afternoon') : tx('Good evening')

  const last = (a: Album) => a.tracks.reduce((m, t) => Math.max(m, t.lastPlayed ?? 0), 0)
  const plays = (a: Album) => a.tracks.reduce((s, t) => s + t.plays, 0)
  const top = (score: (a: Album) => number) =>
    lib.albums.map((a) => [a, score(a)] as const).filter(([, s]) => s > 0).sort((x, y) => y[1] - x[1]).slice(0, 18).map(([a]) => a)

  const news = $derived(newReleases())
  const lately = $derived(saved.heard.slice(0, 20).map(revive).flatMap((t) => (t ? [songCard(t)] : [])))
  const shelves = $derived(
    [
      { title: tx('Pinned'), albums: pins.items.flatMap((p) => lib.albums.find((a) => a.key === p.key) ?? []) },
      { title: tx('Jump back in'), albums: top(last), more: { name: 'recentPlayed' } as Route },
      { title: tx('Recently added'), albums: lib.recent.slice(0, 18), more: { name: 'recent' } as Route },
      { title: tx('Most played'), albums: top(plays), more: { name: 'top' } as Route },
    ].filter((s) => s.albums.length),
  )
</script>

<h1 class="t-title">{greeting}</h1>
{#snippet online(title: string, items: Item[])}
  {#if items.length}
    <section>
      <div class="head"><h2 class="t-h2">{title}</h2></div>
      <RemoteGrid {items} row onopen={openItem} onplay={(i) => playItem(i)} />
    </section>
  {/if}
{/snippet}

{@render online(tx('New releases'), news)}
{@render online(tx('Lately on YouTube'), lately)}
{#each shelves as s (s.title)}
  <section>
    <div class="head">
      <h2 class="t-h2">{s.title}</h2>
      {#if s.more}<button class="see press" onclick={() => s.more && nav.root(s.more)}>{tx('See all')}</button>{/if}
    </div>
    <AlbumGrid albums={s.albums} row />
  </section>
{:else}
  {#if !news.length && !lately.length}<p class="t-sub">{tx('Play something and it shows up here.')}</p>{/if}
{/each}

<style>
  h1 { margin: 0 0 22px; }
  section { margin-bottom: 30px; }
  .head { display: flex; align-items: baseline; justify-content: space-between; margin-bottom: 12px; }
  h2 { margin: 0; }
  .see { font-size: 12px; font-weight: 600; color: var(--text-2); }
  .see:hover { color: var(--text); }
</style>
