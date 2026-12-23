<script lang="ts">
  import { tx } from '../lib/i18n.svelte'
  // A YT Music album, playlist or artist: the header with Play, Shuffle and Radio, the songs, then the shelves.
  import Icon from '../components/Icon.svelte'
  import Artwork from '../components/Artwork.svelte'
  import TrackTable from '../components/TrackTable.svelte'
  import RemoteGrid from '../components/RemoteGrid.svelte'
  import Skeleton from '../components/Skeleton.svelte'
  import { nav, toast } from '../lib/nav.svelte'
  import { openMenu, ytmMenu } from '../lib/menu.svelte'
  import { morePage, openItem, page, playItem, playPage, songTrack, startRadio, type Page } from '../lib/ytmusic.svelte'
  import { seen } from '../lib/touch'
  import { follows, toggleFollow } from '../lib/follow.svelte'

  let { kind, id }: { kind: 'album' | 'artist' | 'playlist'; id: string } = $props()
  let p = $state.raw<Page | null>(null)
  let err = $state('')
  $effect(() => {
    p = null
    err = ''
    const want = id
    page(kind, want).then((r) => id === want && (p = r), (e) => id === want && (err = String(e)))
  })
  const tracks = $derived(p?.tracks.map(songTrack) ?? [])
  const LABEL = { album: 'Album', playlist: 'Playlist', artist: 'Artist' }

  async function more() {
    const was = p
    if (!was) return
    const next = await morePage(was).catch((e) => (toast(String(e)), { ...was, more: null }))
    if (p === was) p = next
  }
  const play = (shuffle = false) => p && playPage(p, shuffle).catch((e) => toast(String(e)))
  const artistLink = (a: { id: string | null }) => a.id && nav.go({ name: 'ytmArtist', id: a.id })
</script>

{#if err}
  <p class="err">{err}</p>
{:else if !p}
  <div class="wait"><span class="skel"></span></div>
  <Skeleton rows={8} label={tx('Loading {0}', LABEL[kind].toLowerCase())} />
{:else}
  <header class="hero" class:artist={kind === 'artist'}>
    <Artwork art={p.thumb} size="200px" radius={kind === 'artist' ? '50%' : undefined} />
    <div class="meta">
      <span class="kind">{tx(LABEL[kind])}</span>
      <h1 class="t-title">{p.title}</h1>
      {#if p.artists.length && kind !== 'artist'}
        <div class="by">
          {#each p.artists as a, n (n)}{#if n}, {/if}{#if a.id}<button class="link" onclick={() => artistLink(a)}>{a.name}</button>{:else}{a.name}{/if}{/each}
        </div>
      {/if}
      {#if p.subtitle}<div class="t-sub">{p.subtitle}</div>{/if}
      <div class="acts">
        <button class="btn primary press" disabled={!tracks.length} onclick={() => play()}><Icon name="Play" size={15} weight="fill" />{tx('Play')}</button>
        <button class="btn press" disabled={!tracks.length} onclick={() => play(true)}><Icon name="Shuffle" size={15} />{tx('Shuffle')}</button>
        {#if tracks.length}<button class="btn press" onclick={() => startRadio(tracks[0])}><Icon name="Radio" size={15} />{tx('Radio')}</button>{/if}
        {#if kind === 'artist'}
          {@const on = follows(id)}
          <button class="btn press" aria-pressed={on} title={on ? tx('Stop following') : tx('See new albums and singles on Home')} onclick={() => p && toggleFollow(id, p)}><Icon name={on ? 'Check' : 'Plus'} size={14} weight="bold" />{on ? tx('Following') : tx('Follow')}</button>
        {/if}
        <button class="btn press" aria-label={tx('More')} title={tx('More')} onclick={(e) => p && openMenu(e, ytmMenu({ kind, id, title: p.title, subtitle: p.subtitle, artists: p.artists, album: null, duration: null, thumb: p.thumb }, openItem))}><Icon name="DotsThree" size={18} weight="bold" /></button>
      </div>
    </div>
  </header>

  {#if tracks.length}
    <section>
      {#if kind === 'artist'}<h2 class="t-h2">{tx('Top songs')}</h2>{/if}
      <TrackTable {tracks} />
      {#if p.more}{#key p.more}<div use:seen={more}><Skeleton rows={4} label={tx('Loading more songs')} /></div>{/key}{/if}
    </section>
  {/if}
  {#each p.shelves as s, n (n + s.title)}
    <section>
      <h2 class="t-h2">{s.title}</h2>
      <RemoteGrid items={s.items} row onopen={openItem} onplay={(i) => playItem(i)} />
    </section>
  {/each}
{/if}

<style>
  .hero { display: flex; align-items: flex-end; gap: 24px; margin-bottom: 28px; flex-wrap: wrap; }
  .wait { margin-bottom: 28px; }
  .wait .skel { display: block; width: 200px; aspect-ratio: 1; border-radius: var(--r-art); }
  .meta { display: grid; gap: 6px; min-width: 0; flex: 1 1 280px; }
  .kind { font-size: 11px; font-weight: 650; letter-spacing: 0.06em; text-transform: uppercase; color: var(--text-2); }
  h1 { margin: 0; overflow-wrap: anywhere; }
  .by { font-weight: 600; }
  .link:hover { text-decoration: underline; text-underline-offset: 2px; }
  .acts { display: flex; flex-wrap: wrap; gap: 8px; margin-top: 10px; }
  .btn:disabled { opacity: 0.5; }
  section { margin-bottom: 30px; }
  section h2 { margin: 0 0 12px; }
  .err { color: var(--signal-veil); }
</style>
