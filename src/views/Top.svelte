<script lang="ts" module>
  import type { Period } from '../lib/recap'
  let period = $state<Period>('month') // kept across visits
</script>

<script lang="ts">
  import { lang, tx } from '../lib/i18n.svelte'
  // Your Stats: how much you listened and when, and your most played songs, artists and albums for a period, files and
  // YouTube songs alike. All of it from the play history on this computer.
  import { invoke } from '@tauri-apps/api/core'
  import Artwork from '../components/Artwork.svelte'
  import Bars from '../components/Bars.svelte'
  import TrackTable from '../components/TrackTable.svelte'
  import { entryTrack } from '../lib/entries.svelte'
  import { plural, totalTime } from '../lib/format'
  import { albumArtist, albumKey, lib, type Entry, type Track } from '../lib/library.svelte'
  import { nav } from '../lib/nav.svelte'
  import { albumRoute } from '../lib/servers.svelte'
  import { bars, startOf, streak, totals, type Bar, type Day } from '../lib/recap'
  import { openSearch } from '../lib/ytmusic.svelte'

  const PERIODS: [Period, string][] = [['week', 'Last 7 Days'], ['month', 'This Month'], ['year', 'This Year'], ['all', 'All Time']]
  let rows = $state.raw<[Entry, number][]>([])
  let when = $state.raw<{ days: Day[]; hours: number[] } | null>(null)
  const now = new Date()

  $effect(() => {
    const from = startOf(period, now)
    from.setHours(0, 0, 0, 0)
    const since = Math.floor(from.getTime() / 1000)
    void lib.tracks, lib.streams // again when a play is counted
    const is = period
    Promise.all([invoke<[Entry, number][]>('top', { since }), invoke<{ days: Day[]; hours: number[] }>('when_played', { since })])
      .then(([t, w]) => is === period && ((rows = t), (when = w)), (e) => console.warn('stats:', e))
  })

  const played = $derived(rows.map(([e, n]) => ({ t: entryTrack(e), n })).filter((x): x is { t: Track; n: number } => !!x.t))
  const songs = $derived(played.map((x) => x.t))
  const counts = $derived(new Map(played.map(({ t, n }) => [t.id, n])))
  function tally(key: (t: Track) => string) {
    const m = new Map<string, { n: number; t: Track }>()
    for (const { t, n } of played) {
      const k = key(t)
      if (!k) continue
      const e = m.get(k)
      m.set(k, { n: (e?.n ?? 0) + n, t: e?.t ?? t })
    }
    return [...m.values()].sort((a, b) => b.n - a.n).slice(0, 8)
  }
  const artists = $derived(tally((t) => albumArtist(t).toLowerCase()))
  // "YouTube" and "YT Music" stand in for an album that isn't known
  const albums = $derived(tally((t) => (t.id > 0 || !/^(youtube|yt music)?$/i.test(t.album) ? albumKey(t) : '')))
  const openArtist = (name: string) => (lib.artists.some((a) => a.name === name) ? nav.go({ name: 'artists', artist: name }) : openSearch(name))
  const openAlbum = (t: Track) => {
    const to = albumRoute(t)
    return to ? nav.go(to) : openSearch(`${t.album} ${t.artist}`)
  }

  const total = $derived(when && totals(when.days, period, now))
  const run = $derived(when && streak(when.days, now))
  const chart = $derived(when ? bars(when.days, period, now, lang.now) : [])
  const hour = (h: number) => new Date(2000, 0, 1, h).toLocaleTimeString(lang.now, { hour: 'numeric' })
  const hours = $derived((when?.hours ?? []).map((plays, h): Bar => ({ label: hour(h), title: `${hour(h)} – ${hour((h + 1) % 24)}`, plays, secs: 0 })))
</script>

<h1 class="t-title">{tx('Your Stats')}</h1>
<div class="seg" role="tablist" aria-label={tx('Period')}>
  {#each PERIODS as [p, label] (p)}
    <button role="tab" aria-selected={period === p} class:sel={period === p} onclick={() => (period = p)}>{tx(label)}</button>
  {/each}
</div>

{#if when && !rows.length}
  <p class="t-sub">{tx('Nothing yet. A song counts once you have heard half of it (or 4 minutes).')}</p>
{:else if total && run}
  <dl class="tiles">
    <div><dt>{tx('Time listened')}</dt><dd>{totalTime(total.secs)}</dd></div>
    <div><dt>{tx('Plays')}</dt><dd>{total.plays.toLocaleString()}</dd></div>
    <div><dt>{tx('Days with music')}</dt><dd>{total.days.toLocaleString()}</dd></div>
    <div><dt>{tx('Days in a row')}</dt><dd>{run.current.toLocaleString()}</dd><dd class="t-sub">{tx('Longest: {0}', run.longest.toLocaleString())}</dd></div>
  </dl>
  <div class="charts">
    <section>
      <h2 class="t-h2">{tx('Time listened')}</h2>
      <Bars bars={chart} value={(b) => b.secs} format={(b) => (b.plays ? `${totalTime(b.secs)}, ${plural(b.plays, 'play')}` : 'Nothing played')} label={tx('Time listened')} />
    </section>
    <section>
      <h2 class="t-h2">{tx('Time of day')}</h2>
      <Bars bars={hours} value={(b) => b.plays} format={(b) => plural(b.plays, 'play')} label={tx('Plays by time of day')} />
    </section>
  </div>
  <div class="cards">
    <section>
      <h2 class="t-h2">{tx('Top Artists')}</h2>
      {#each artists as a, i (i)}
        <button class="line" onclick={() => openArtist(albumArtist(a.t))}>
          <span class="rank">{i + 1}</span><Artwork art={a.t.art} size="40px" radius="50%" shadow={false} />
          <span class="ellipsis grow">{albumArtist(a.t)}</span><span class="t-sub">{plural(a.n, 'play')}</span>
        </button>
      {/each}
    </section>
    {#if albums.length}
      <section>
        <h2 class="t-h2">{tx('Top Albums')}</h2>
        {#each albums as a, i (i)}
          <button class="line" onclick={() => openAlbum(a.t)}>
            <span class="rank">{i + 1}</span><Artwork art={a.t.art} size="40px" radius="4px" shadow={false} />
            <span class="ellipsis grow">{a.t.album || tx('Unknown Album')}<span class="t-sub">{' — '}{albumArtist(a.t)}</span></span><span class="t-sub">{plural(a.n, 'play')}</span>
          </button>
        {/each}
      </section>
    {/if}
  </div>
  <h2 class="t-h2 songs">{tx('Top Songs')}</h2>
  <TrackTable tracks={songs.slice(0, 100)} {counts} />
{/if}

<style>
  h1 { margin: 0 0 14px; }
  .seg { display: inline-flex; padding: 2px; border-radius: var(--r); background: var(--fill-2); margin-bottom: 16px; }
  .seg button { height: 26px; padding: 0 14px; border-radius: var(--r-sm); font-weight: 550; color: var(--text-2); }
  .seg button.sel { background: var(--bg); color: var(--text); box-shadow: 0 1px 3px rgba(0, 0, 0, 0.12); }
  .tiles { display: flex; flex-wrap: wrap; gap: 8px 44px; margin: 4px 0 24px; }
  dt { font-size: 12px; color: var(--text-2); }
  dd { margin: 0; font-size: 26px; font-weight: 700; letter-spacing: -0.02em; line-height: 1.25; }
  dd.t-sub { font-size: 12px; font-weight: 400; letter-spacing: 0; }
  .charts, .cards { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(320px, 100%), 1fr)); gap: 20px; margin-bottom: 20px; }
  .cards { margin-bottom: 28px; }
  section { min-width: 0; padding: 14px; border-radius: var(--r-lg); background: var(--fill); }
  h2 { margin: 0 0 8px; }
  .charts h2 { margin-bottom: 18px; }
  .songs { margin-bottom: 12px; }
  .line { display: flex; align-items: center; gap: 12px; width: 100%; padding: 6px; border-radius: var(--r); text-align: left; }
  .line:hover { background: var(--fill-2); }
  .rank { width: 18px; text-align: right; color: var(--text-2); font-variant-numeric: tabular-nums; font-weight: 600; }
  .grow { flex: 1; min-width: 0; }
</style>
