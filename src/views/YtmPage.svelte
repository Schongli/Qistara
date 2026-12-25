<script lang="ts">
  import { tx } from '../lib/i18n.svelte'
  import { why } from '../lib/why'
  // A YT Music album, playlist or artist: the header with Play, Shuffle and Radio, the songs, then the shelves.
  import Icon from '../components/Icon.svelte'
  import PageHead from '../components/PageHead.svelte'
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
  function load() {
    p = null
    err = ''
    const want = id
    page(kind, want).then((r) => id === want && (p = r), (e) => id === want && (err = why(e)))
  }
  $effect(load)
  const tracks = $derived(p?.tracks.map(songTrack) ?? [])
  const LABEL = { album: 'Album', playlist: 'Playlist', artist: 'Artist' }

  async function more() {
    const was = p
    if (!was) return
    const next = await morePage(was).catch((e) => (toast(why(e)), { ...was, more: null }))
    if (p === was) p = next
  }
  const play = (shuffle = false) => p && playPage(p, shuffle).catch((e) => toast(why(e)))
  const artistLink = (a: { id: string | null }) => a.id && nav.go({ name: 'ytmArtist', id: a.id })
</script>

{#snippet by()}{#each p?.artists ?? [] as a, n (n)}{#if n}, {/if}{#if a.id}<button class="link" onclick={() => artistLink(a)}>{a.name}</button>{:else}{a.name}{/if}{/each}{/snippet}

{#if err}
  <p class="err">{err}</p>
  <button class="btn press" onclick={load}>{tx('Try again')}</button>
{:else if !p}
  <div class="wait"><span class="skel"></span></div>
  <Skeleton rows={8} label={tx('Loading {0}', tx(LABEL[kind]).toLowerCase())} />
{:else}
  <PageHead
    art={p.thumb} title={p.title} meta={[p.subtitle]} round={kind === 'artist'} zoom=""
    play={tracks.length ? () => play() : null} shuffle={tracks.length ? () => play(true) : null} by={p.artists.length && kind !== 'artist' ? by : undefined}
  >
    {#snippet actions()}
      {#if tracks.length}<button class="btn round-btn press" aria-label={tx('Radio')} title={tx('Start Radio')} onclick={() => startRadio(tracks[0])}><Icon name="Radio" size={18} /></button>{/if}
      {#if kind === 'artist'}
        {@const on = follows(id)}
        <button class="btn big press" aria-pressed={on} title={on ? tx('Stop following') : tx('See new albums and singles on Home')} onclick={() => p && toggleFollow(id, p)}><Icon name={on ? 'Check' : 'Plus'} size={14} weight="bold" />{on ? tx('Following') : tx('Follow')}</button>
      {/if}
      <button class="icon-btn press" aria-label={tx('More')} title={tx('More')} onclick={(e) => p && openMenu(e, ytmMenu({ kind, id, title: p.title, subtitle: p.subtitle, artists: p.artists, album: null, duration: null, thumb: p.thumb }, openItem))}><Icon name="DotsThree" size={20} weight="bold" /></button>
    {/snippet}
  </PageHead>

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
  .wait { margin-bottom: 28px; }
  .wait .skel { display: block; width: 232px; max-width: 24%; aspect-ratio: 1; border-radius: var(--r-art); }
  .link:hover { text-decoration: underline; text-underline-offset: 2px; }
  section { margin-bottom: 30px; }
  section h2 { margin: 0 0 12px; }
  .err { color: var(--signal-veil); }
</style>
