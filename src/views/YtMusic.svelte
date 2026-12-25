<script lang="ts">
  import { tx } from '../lib/i18n.svelte'
  import { why } from '../lib/why'
  // YT Music: Home shelves to start from (yours when signed in), the songs you saved, your Library, and search by
  // songs, albums, artists or playlists.
  import { shown } from '../lib/keys.svelte'
  import Icon from '../components/Icon.svelte'
  import Skeleton from '../components/Skeleton.svelte'
  import TrackTable from '../components/TrackTable.svelte'
  import RemoteGrid from '../components/RemoteGrid.svelte'
  import YtmSearch from '../components/YtmSearch.svelte'
  import { nav } from '../lib/nav.svelte'
  import { loadHome, loadLibrary, moreHome, openItem, playItem, search, songCard, songTrack, view, ytm, type Filter, type Shelf } from '../lib/ytmusic.svelte'
  import { account } from '../lib/account.svelte'
  import { warmUp } from '../lib/player.svelte'
  import { queue, type Kept } from '../lib/queue.svelte'
  import { revive } from '../lib/youtube.svelte'
  import { forgetHeard, saved } from '../lib/ytsaved.svelte'
  import { followed, newReleases } from '../lib/follow.svelte'
  import { seen } from '../lib/touch'
  import type { Track } from '../lib/library.svelte'

  const FILTERS: [Filter, string][] = [['', 'All'], ['songs', 'Songs'], ['albums', 'Albums'], ['artists', 'Artists'], ['playlists', 'Playlists']]
  let busy = $state(false)
  let err = $state('')
  // the Library needs a sign-in; a search shows its results instead of any tab
  const tab = $derived(view.tab === 'library' && !account.info ? 'home' : view.tab)
  $effect(() => {
    if (tab === 'library') loadLibrary()
  })

  loadHome()
  warmUp()
  if (view.q.trim() && !view.found) void run()

  async function run() {
    const query = view.q.trim()
    if (!query) return void (view.found = null)
    const filter = view.filter
    busy = true
    err = ''
    try {
      const found = await search(query, filter)
      // a newer search may already be on its way
      if (query === view.q.trim() && filter === view.filter) view.found = found
    } catch (e) {
      err = why(e)
    } finally {
      busy = false
    }
  }
  const pick = (f: Filter) => ((view.filter = f), view.q.trim() && run())
  const show = (t: typeof view.tab) => Object.assign(view, { tab: t, q: '', found: null })

  const tracks = (k: Kept[]) => k.map(revive).filter((t): t is Track => !!t)
  const mine = $derived(tab === 'saved' && !view.found ? tracks(saved.songs) : [])
  const again = $derived(tab === 'home' && !view.found ? tracks(saved.heard).slice(0, 20).map(songCard) : [])

  const news = $derived(tab === 'home' && !view.found ? newReleases() : [])
  const artists = $derived(tab === 'saved' && !view.found ? followed() : [])

  const shelves = $derived(view.found ?? (tab === 'library' ? ytm.library : tab === 'home' ? ytm.home : null) ?? [])
  const songs = (s: Shelf) => s.items.every((i) => i.kind === 'song')
</script>

<div class="head">
  <h1 class="t-title">YT Music</h1>
  <button class="btn press" onclick={() => nav.go({ name: 'youtube' })} title={tx('Search YouTube itself, open links, and your Liked Music')}>
    <Icon name="YoutubeLogo" size={15} />{tx('Links & Videos')}
  </button>
</div>

<div class="views" role="tablist" aria-label="YT Music">
  {#each [['home', 'Home'], ['saved', 'Saved'], ...(account.info ? [['library', 'Library']] : [])] as [id, label] (id)}
    {@const on = tab === id && !view.found}
    <button class="view press" role="tab" aria-selected={on} class:on onclick={() => show(id as typeof view.tab)}>{tx(label)}</button>
  {/each}
</div>

<YtmSearch bind:q={view.q} {busy} onsearch={run} onpick={openItem} />
<div class="chips" role="radiogroup" aria-label={tx('Show')}>
  {#each FILTERS as [f, label] (f)}
    <button class="chip press" role="radio" aria-checked={view.filter === f} class:on={view.filter === f} onclick={() => pick(f)}>{tx(label)}</button>
  {/each}
</div>

{#if news.length}
  <section>
    <h2 class="t-h2">{tx('New releases')}</h2>
    <RemoteGrid items={news} row onopen={openItem} onplay={(i) => playItem(i)} />
  </section>
{/if}
{#if again.length}
  <section>
    <div class="row"><h2 class="t-h2">{tx('Listen again')}</h2><button class="link" onclick={forgetHeard}>{tx('Clear')}</button></div>
    <RemoteGrid items={again} row onopen={openItem} onplay={(i) => playItem(i)} />
  </section>
{/if}
{#if tab === 'saved' && !view.found}
  {#if artists.length}
    <section>
      <h2 class="t-h2">{tx('Artists you follow')}</h2>
      <RemoteGrid items={artists} row onopen={openItem} onplay={(i) => playItem(i)} />
    </section>
  {/if}
  {#if mine.length}
    <div class="acts">
      <button class="btn primary press" onclick={() => queue.play(mine)}><Icon name="Play" size={14} weight="fill" />{tx('Play')}</button>
      <button class="btn press" onclick={() => queue.play(mine, Math.floor(Math.random() * mine.length), true)}><Icon name="Shuffle" size={14} />{tx('Shuffle')}</button>
    </div>
    <section><TrackTable tracks={mine} /></section>
  {:else}
    <p class="t-sub">{tx('Songs you save and artists you follow stay here, without an account. Press the heart beside a YouTube song, or {0} while it plays.', shown('Ctrl+L') || tx('the one in the player'))}</p>
  {/if}
{/if}

{#if err}
  <p class="err">{err} <button class="link" onclick={run}>{tx('Try again')}</button></p>
{:else if !view.found && tab === 'home' && ytm.error}
  <p class="err">{ytm.error} <button class="link" onclick={() => loadHome(true)}>{tx('Try again')}</button></p>
{:else if !view.found && tab === 'library' && ytm.libraryError}
  <p class="err">{ytm.libraryError} <button class="link" onclick={() => loadLibrary(true)}>{tx('Try again')}</button></p>
{:else if busy && !view.found}
  <Skeleton rows={8} label={tx('Searching')} />
{:else if !view.found && ((tab === 'home' && !ytm.home) || (tab === 'library' && !ytm.library))}
  <Skeleton cards={8} label={tx('Loading YT Music')} />
  <Skeleton cards={8} label={tx('Loading YT Music')} />
{:else if view.found && !view.found.length}
  <p class="t-sub">{tx('Nothing found for “{0}”.', view.q.trim())}</p>
{/if}

<div class:stale={busy}>
  {#each shelves as s, n (n + s.title)}
    <section>
      <h2 class="t-h2">{s.title}</h2>
      {#if songs(s)}
        <TrackTable tracks={s.items.slice(0, view.found ? 50 : 12).map(songTrack)} />
      {:else}
        <RemoteGrid items={s.items} row={!view.found || s.items.length > 6} onopen={openItem} onplay={(i) => playItem(i)} />
      {/if}
    </section>
  {/each}
</div>
{#if ytm.more && ytm.home && !view.found && tab === 'home'}
  {#key ytm.more}<div use:seen={moreHome}><Skeleton cards={8} label={tx('Loading more')} /></div>{/key}
{/if}
<p class="t-sub note">
  {#if account.info}{tx('From YouTube Music, signed in as {0}.', account.info.name)}{:else}{tx('From YouTube Music, without signing in:')} <button class="link" onclick={() => nav.root({ name: 'providers' })}>{tx('sign in')}</button> {tx('for your Home and Library.')}{/if}
  {tx('Songs stream straight from YouTube through Qistara’s streaming engine.')}
</p>

<style>
  .head { display: flex; align-items: center; justify-content: space-between; gap: 12px; margin-bottom: 14px; }
  h1 { margin: 0; }
  .chips { display: flex; flex-wrap: wrap; gap: 6px; margin: 12px 0 22px; }
  .chip { height: 28px; padding: 0 12px; border-radius: 14px; background: var(--fill); font-weight: 600; font-size: 12.5px; }
  .chip.on { background: var(--accent); color: var(--on-accent); }
  section { margin-bottom: 30px; }
  section h2 { margin: 0 0 12px; }
  .row { display: flex; align-items: baseline; justify-content: space-between; gap: 12px; }
  .err { color: var(--signal-veil); }
  .note { margin-top: 10px; }
  .acts { display: flex; gap: 8px; margin-bottom: 14px; }
  /* the old results stay, dimmed, while a new search is on its way */
  .stale { opacity: 0.5; transition: opacity 160ms; }
  .views { display: flex; gap: 4px; margin-bottom: 14px; }
  .view { height: 30px; padding: 0 14px; border-radius: 15px; font-weight: 600; font-size: 13px; color: var(--text-2); }
  .view:hover { color: var(--text); background: var(--fill); }
  .view.on { color: var(--text); background: var(--fill-2); }
  .link { color: var(--accent); text-decoration: underline; text-underline-offset: 2px; }
</style>
