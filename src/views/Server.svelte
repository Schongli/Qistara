<script lang="ts">
  import { tx } from '../lib/i18n.svelte'
  import { why } from '../lib/why'
  // One of your music servers: its newest, most played and all its albums, its artists, playlists and the songs you love
  // there, and a search of it.
  import Icon from '../components/Icon.svelte'
  import RemoteGrid from '../components/RemoteGrid.svelte'
  import Skeleton from '../components/Skeleton.svelte'
  import TrackTable from '../components/TrackTable.svelte'
  import { openMenu, serverMenu, shuffle } from '../lib/menu.svelte'
  import { nav, toast } from '../lib/nav.svelte'
  import { queue } from '../lib/queue.svelte'
  import { ask, cardTracks, forget, forgetPages, openPage, serverName, serverOf, type Ask, type Page } from '../lib/servers.svelte'
  import { seen } from '../lib/touch'
  import type { Item } from '../lib/ytmusic.svelte'

  let { id, tab = 'newest' }: { id: string; tab?: string } = $props()
  const TABS = [['newest', 'New'], ['name', 'Albums A–Z'], ['played', 'Most Played'], ['recent', 'Played Lately'], ['artists', 'Artists'], ['playlists', 'Playlists'], ['loved', 'Favorites']]
  const s = $derived(serverOf(id))
  let query = $state('')
  let page = $state.raw<Page | null>(null)
  let err = $state('')

  const what = (t: string, offset = 0): Ask =>
    t.startsWith('?') ? { call: 'search', query: t.slice(1) } : t === 'artists' || t === 'playlists' || t === 'loved' ? { call: t } : { call: 'albums', sort: t as 'newest', offset }

  // only the last thing asked for is shown: a slow answer mustn't land on the tab opened since
  let turn = 0
  function load() {
    const mine = ++turn
    page = null
    err = ''
    ask(id, what(tab)).then((p) => mine === turn && (page = p), (e) => mine === turn && (err = why(e)))
  }
  $effect(() => {
    if (tab.startsWith('?')) query = tab.slice(1)
    if (s?.ready) load()
  })
  // the tab is part of the address: Back from an album finds it again
  const show = (t: string) => nav.replace({ name: 'server', id, tab: t })
  async function more() {
    const was = page
    if (!was) return
    const next = await ask(id, what(tab, was.items.length)).catch((e) => (toast(why(e)), { ...was, items: [], more: false }))
    if (page === was) page = { ...was, items: [...was.items, ...next.items], more: next.more }
  }
  const songs = (get: () => Promise<Page>) => get().then((p) => (p.tracks.length ? shuffle(p.tracks) : toast(tx('Nothing to play here.'))), (e) => toast(why(e)))
  const open = (i: Item) => openPage(id, i.kind as 'album', i.id)
  const play = (i: Item) => void cardTracks(id, i).then((t) => queue.play(t), (e) => toast(why(e)))
  const cards = $derived(tab.startsWith('?') ? [...new Set(page?.items.map((i) => i.kind))].map((k) => [k === 'artist' ? 'Artists' : 'Albums', page!.items.filter((i) => i.kind === k)] as const) : [['', page?.items ?? []] as const])
</script>

{#if !s}
  <p class="t-sub">{tx('You signed out of this server.')}</p>
{:else}
  <div class="top">
    <div>
      <h1 class="t-title">{serverName(s)}</h1>
      <p class="t-sub">{tx('{0} on {1}', s.user, s.address.replace(/^https?:\/\//, ''))}</p>
    </div>
    {#if s.ready}
      <button class="btn press" onclick={() => songs(() => ask(id, { call: 'random' }))}><Icon name="Shuffle" size={15} weight="bold" />{tx('Shuffle Everything')}</button>
      <button class="icon-btn press" aria-label={tx('More')} title={tx('More')} onclick={(e) => openMenu(e, [
        { label: tx('Reload'), action: () => { forgetPages(); load() } },
        { label: tx('Manage in Accounts'), action: () => nav.root({ name: 'providers' }) },
        'sep',
        { label: tx('Sign Out'), action: () => { nav.root({ name: 'providers' }); void forget(id) } },
      ])}><Icon name="DotsThree" size={20} weight="bold" /></button>
    {/if}
  </div>
  {#if !s.ready}
    <p class="again">{tx('Your password for this server is no longer on this computer. Sign in again to go on.')}</p>
    <button class="btn primary press" onclick={() => nav.root({ name: 'providers' })}>{tx('Sign In')}</button>
  {:else}
    <div class="bar">
      <div class="tabs" role="tablist" aria-label={tx('Browse')}>
        {#each TABS as [t, label] (t)}<button role="tab" class="press" class:on={tab === t} aria-selected={tab === t} onclick={() => show(t)}>{tx(label)}</button>{/each}
      </div>
      <form class="search" onsubmit={(e) => (e.preventDefault(), query.trim() && show(`?${query.trim()}`))}>
        <Icon name="MagnifyingGlass" size={14} weight="bold" />
        <input bind:value={query} placeholder={tx('Search the server')} aria-label={tx('Search the server')} spellcheck="false" autocomplete="off" />
      </form>
    </div>
    {#if err}
      <p class="err">{err}</p>
      <button class="btn press" onclick={load}>{tx('Try again')}</button>
    {:else if !page}
      <Skeleton cards={12} label={tx('Loading…')} />
    {:else}
      {#if page.tracks.length}<section>{#if tab !== 'loved'}<h2 class="t-h2">{tx('Songs')}</h2>{/if}<TrackTable tracks={page.tracks} /></section>{/if}
      {#each cards as [title, items] (title)}
        {#if items.length}<section>{#if title}<h2 class="t-h2">{tx(title)}</h2>{/if}<RemoteGrid {items} onopen={open} onplay={play} menu={(i) => serverMenu(id, i)} /></section>{/if}
      {/each}
      {#if page.more}{#key page}<div use:seen={more}><Skeleton cards={6} label={tx('Loading more')} /></div>{/key}{/if}
      {#if !page.tracks.length && !page.items.length}<p class="t-sub">{tab.startsWith('?') ? tx('Nothing found for “{0}”.', tab.slice(1)) : tx('Nothing here yet.')}</p>{/if}
    {/if}
  {/if}
{/if}

<style>
  .top { display: flex; align-items: center; gap: 8px; margin-bottom: 18px; }
  .top > div { flex: 1; min-width: 0; }
  h1 { margin: 0 0 4px; }
  p { margin: 0; }
  .again { max-width: 60ch; margin-bottom: 12px; line-height: 1.5; }
  .bar { display: flex; align-items: center; justify-content: space-between; gap: 10px 16px; flex-wrap: wrap; margin-bottom: 22px; }
  .tabs { display: flex; flex-wrap: wrap; gap: 2px; margin-left: -12px; }
  .tabs button { height: 30px; padding: 0 12px; border-radius: 15px; font-weight: 600; color: var(--text-2); }
  .tabs button:hover { color: var(--text); background: var(--fill); }
  .tabs .on { color: var(--text); background: var(--fill-2); }
  .search { display: flex; align-items: center; gap: 7px; height: 32px; padding: 0 12px; border-radius: 16px; background: var(--fill-2); color: var(--text-2); }
  .search:focus-within { box-shadow: 0 0 0 2px var(--accent); }
  .search input { width: 180px; border: 0; background: none; outline: none; color: var(--text); }
  .search input::placeholder { color: var(--text-2); }
  section { margin-bottom: 30px; }
  h2 { margin: 0 0 12px; }
  .err { margin-bottom: 12px; color: var(--signal-veil); }
</style>
