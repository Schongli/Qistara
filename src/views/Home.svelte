<script lang="ts" module>
  /** What Home offers when nothing is in Up Next: what you played last. */
  const last = (a: Album) => a.tracks.reduce((m, t) => Math.max(m, t.lastPlayed ?? 0), 0)
  const plays = (a: Album) => a.tracks.reduce((s, t) => s + t.plays, 0)
  const top = (score: (a: Album) => number) =>
    lib.albums.map((a) => [a, score(a)] as const).filter(([, s]) => s > 0).sort((x, y) => y[1] - x[1]).slice(0, 18).map(([a]) => a)
</script>

<script lang="ts">
  import { tx } from '../lib/i18n.svelte'
  import { why } from '../lib/why'
  // Home: the song that plays (or played last) on its beam, what you go back to, then what's new from the artists you
  // follow, what you heard on YouTube lately, and your newest and most played albums.
  import AlbumGrid from './AlbumGrid.svelte'
  import Artwork from '../components/Artwork.svelte'
  import Beam from '../components/Beam.svelte'
  import Field from '../components/Field.svelte'
  import Icon from '../components/Icon.svelte'
  import RemoteGrid from '../components/RemoteGrid.svelte'
  import { history, playlistTracks } from '../lib/entries.svelte'
  import { newReleases } from '../lib/follow.svelte'
  import { plural, quality, time } from '../lib/format'
  import { albumKey, lib, type Album, type Track } from '../lib/library.svelte'
  import { openMenu, playlistMenu, serverMenu, trackMenu, type MenuItem } from '../lib/menu.svelte'
  import { nav, toast, ui, type Route } from '../lib/nav.svelte'
  import { pins } from '../lib/pins.svelte'
  import { mpv, playing, seek, togglePause } from '../lib/player.svelte'
  import { queue } from '../lib/queue.svelte'
  import { ask, cardTracks, openPage, serverName, servers } from '../lib/servers.svelte'
  import { signal } from '../lib/signal.svelte'
  import { revive } from '../lib/youtube.svelte'
  import { openItem, playItem } from '../lib/ytmusic.svelte'
  import { loveAny, lovedAny, saved } from '../lib/ytsaved.svelte'

  const hour = new Date().getHours()
  const greeting = hour < 5 ? tx('Good night') : hour < 12 ? tx('Good morning') : hour < 18 ? tx('Good afternoon') : tx('Good evening')

  const recent = $derived(top(last))
  const past = $derived(history())
  const t = $derived<Track | undefined>(queue.current ?? past[0] ?? lib.recent[0]?.tracks[0])
  const on = $derived(!!queue.current)
  const live = $derived(t?.codec === 'Stream')
  const length = $derived((on && mpv.duration) || t?.duration || 0)
  const next = $derived(queue.upNext.slice(0, 5))
  const loved = $derived(t ? lovedAny(t) : null)

  /** Goes on with what's here: the song that waits, or the last one with the rest of its album. */
  function play() {
    if (on || !t) return togglePause()
    const album = t.id > 0 ? lib.albums.find((a) => a.key === albumKey(t)) : null
    if (album) queue.play(album.tracks, Math.max(0, album.tracks.findIndex((x) => x.id === t.id)))
    else queue.play(past.length ? past : [t])
  }

  interface Tile { key: string; name: string; sub: string; art: string | null; route: Route; tracks: () => Track[]; menu: () => MenuItem[] }
  const album = (a: Album): Tile => ({ key: a.key, name: a.title, sub: a.artist, art: a.art, route: { name: 'album', key: a.key }, tracks: () => a.tracks, menu: () => trackMenu(a.tracks, { album: a }) })
  // where you go back to: pinned albums, your playlists, the albums played last
  const tiles = $derived.by(() => {
    const pinned = pins.items.flatMap((p) => lib.albums.find((a) => a.key === p.key) ?? [])
    const lists = lib.playlists.filter((p) => p.rules || p.items.length).slice(0, 4).map((p): Tile => ({
      key: `list ${p.id}`, name: p.name, sub: p.rules ? tx('Smart Playlist') : plural(p.items.length, 'song'), art: playlistTracks(p).find((x) => x.art)?.art ?? null,
      route: { name: 'playlist', id: p.id }, tracks: () => playlistTracks(p), menu: () => playlistMenu(p),
    }))
    const seen = new Set<string>()
    return [...pinned.map(album), ...lists, ...recent.map(album)].filter((x) => !seen.has(x.key) && seen.add(x.key))
  })

  // two full rows of them, however wide the window is
  let room = $state(980)
  const cols = $derived(Math.max(2, Math.floor((room + 10) / 240)))
  const shownTiles = $derived(tiles.slice(0, cols > 2 ? cols * 2 : 6))

  const news = $derived(newReleases())
  const lately = $derived(saved.heard.slice(0, 12).map(revive).filter((x): x is Track => !!x))
  const shelves = $derived(
    [
      { title: tx('Recently added'), albums: lib.recent.slice(0, 18), more: { name: 'recent' } as Route },
      { title: tx('Most played'), albums: top(plays), more: { name: 'top' } as Route },
    ].filter((s) => s.albums.length),
  )
</script>

{#if t}
  <Field art={t.art} height={480} />
  <div class="room">
    <section class="deck" class:alone={!next.length} aria-label={on ? tx('Now Playing') : tx('Played last')}>
      <button class="cover press" aria-label={tx('Open Now Playing')} disabled={!on} onclick={() => (ui.nowPlaying = true)}><Artwork art={t.art} /></button>
      <div class="now">
        <h1>{(live && mpv.metadata?.['icy-title']) || t.title}</h1>
        <p class="by">{live ? t.title : t.artist}{#if t.album && !live}<span>{t.album}</span>{/if}</p>
        <div class="acts">
          <button class="btn primary big press ring" class:loading={on && mpv.loading} onclick={play}>
            <Icon name={on && playing() ? 'Pause' : 'Play'} size={16} weight="fill" />{on ? (playing() ? tx('Pause') : tx('Continue')) : tx('Play')}
          </button>
          {#if on}<button class="btn round-btn press" class:lit={queue.shuffle} aria-label={tx('Shuffle')} title={tx('Shuffle')} aria-pressed={queue.shuffle} onclick={() => queue.toggleShuffle()}><Icon name="Shuffle" size={17} weight="bold" /></button>{/if}
          {#if loved !== null}<button class="btn round-btn press" class:lit={loved} aria-label={loved ? tx('Unlove') : tx('Love')} title={loved ? tx('Unlove') : tx('Love')} aria-pressed={loved} onclick={() => loveAny(t)}><Icon name="Heart" size={17} weight={loved ? 'fill' : 'regular'} /></button>{/if}
          <button class="btn round-btn press" aria-label={tx('More for {0}', t.title)} onclick={(e) => openMenu(e, trackMenu([t]))}><Icon name="DotsThree" size={20} weight="bold" /></button>
          <!-- (a server song kept from last time: its format is known once the server is asked again) -->
          <span class="q">{t.sampleRate || t.bitrate || !t.path.startsWith('server://') ? quality(t).detail : ''}{#if on && signal.verdict.bitPerfect}<b>{tx('Bit-perfect')}</b>{/if}</span>
        </div>
      </div>
      {#if next.length}
        <ol class="next" aria-label={tx('Up Next')}>
          {#each next as n, i (`${i} ${n.id}`)}
            <li>
              <button class="press" onclick={() => queue.jump(queue.index + 1 + i)} oncontextmenu={(e) => openMenu(e, trackMenu([n]))}>
                <Artwork art={n.art} size="38px" radius="var(--r-sm)" shadow={false} />
                <span class="two"><b class="ellipsis">{n.title}</b><span class="ellipsis">{n.artist}</span></span>
                <em>{time(n.duration)}</em>
              </button>
            </li>
          {/each}
        </ol>
      {/if}
      {#if on && length && !live}<div class="line"><Beam at={mpv.time} max={length} onseek={seek} /></div>{/if}
    </section>
  </div>
{:else}
  <h1 class="t-title">{greeting}</h1>
  <p class="t-sub">{tx('Play something and it shows up here.')}</p>
{/if}

{#if tiles.length}
  <div class="tiles" role="list" bind:clientWidth={room} style:--cols={cols}>
    {#each shownTiles as q (q.key)}
      <div class="tile" role="listitem" oncontextmenu={(e) => openMenu(e, q.menu())}>
        <button class="open press" onclick={() => nav.go(q.route)}>
          <Artwork art={q.art} size="58px" radius="0" shadow={false} />
          <span class="two"><b class="ellipsis">{q.name}</b><span class="ellipsis">{q.sub}</span></span>
        </button>
        <button class="go press" aria-label={tx('Play {0}', q.name)} onclick={() => queue.play(q.tracks())}><Icon name="Play" size={14} weight="fill" /></button>
      </div>
    {/each}
  </div>
{/if}

{#if news.length}
  <section>
    <div class="head"><h2 class="t-h2">{tx('New from artists you follow')}</h2></div>
    <RemoteGrid items={news} row onopen={openItem} onplay={(i) => playItem(i)} />
  </section>
{/if}
{#if lately.length}
  <section>
    <div class="head"><h2 class="t-h2">{tx('Lately on YouTube')}</h2><button class="see press" onclick={() => nav.root({ name: 'ytm' })}>YT Music</button></div>
    <div class="rows">
      {#each lately as s, i (s.path)}
        <button class="press" onclick={() => queue.play(lately, i)} oncontextmenu={(e) => openMenu(e, trackMenu([s], { from: { list: lately, index: i } }))}>
          <Artwork art={s.art} size="46px" radius="var(--r-sm)" shadow={false} />
          <span class="two"><b class="ellipsis">{s.title}</b><span class="ellipsis">{s.artist}</span></span>
        </button>
      {/each}
    </div>
  </section>
{/if}
{#each servers.list.filter((s) => s.ready) as s (s.id)}
  {#await ask(s.id, { call: 'albums', sort: 'newest', offset: 0 }) then p}
    {#if p.items.length}
      <section>
        <div class="head"><h2 class="t-h2">{tx('New on {0}', serverName(s))}</h2><button class="see press" onclick={() => nav.root({ name: 'server', id: s.id })}>{tx('See all')}</button></div>
        <RemoteGrid items={p.items.slice(0, 18)} row onopen={(i) => openPage(s.id, 'album', i.id)} onplay={(i) => void cardTracks(s.id, i).then((t) => queue.play(t), (e) => toast(why(e)))} menu={(i) => serverMenu(s.id, i)} />
      </section>
    {/if}
  {:catch}<!-- the server is off or out of reach: its own page says so -->{/await}
{/each}
{#each shelves as s (s.title)}
  <section>
    <div class="head">
      <h2 class="t-h2">{s.title}</h2>
      <button class="see press" onclick={() => nav.root(s.more)}>{tx('See all')}</button>
    </div>
    <AlbumGrid albums={s.albums} row />
  </section>
{/each}

<style>
  /* on the cover's own light, greys are the text's colour thinned out: they stay readable over any hue */
  /* (how wide the page is, not the window: the side pane takes its share) */
  .room { container-type: inline-size; }
  .deck { display: grid; grid-template-columns: clamp(200px, 24%, 256px) minmax(0, 1fr) minmax(230px, 300px); gap: 0 32px; align-items: end; margin-bottom: 30px; --text-2: color-mix(in srgb, var(--text) 76%, transparent); --fill-2: color-mix(in srgb, var(--text) 12%, transparent); }
  .deck.alone { grid-template-columns: clamp(200px, 24%, 256px) minmax(0, 1fr); }
  .cover { display: block; width: 100%; border-radius: var(--r-art); }
  .now { min-width: 0; }
  h1 { margin: 0; }
  .deck h1 { font-size: clamp(28px, 6cqi, 62px); font-weight: 760; line-height: 1.02; letter-spacing: -0.035em; text-wrap: balance; overflow-wrap: anywhere; unicode-bidi: plaintext; display: -webkit-box; -webkit-box-orient: vertical; -webkit-line-clamp: 3; line-clamp: 3; overflow: hidden; padding-bottom: 0.08em; }
  .by { margin: 8px 0 0; font-size: 16px; font-weight: 650; }
  .by span { margin-left: 10px; font-weight: 400; color: var(--text-2); }
  .acts { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; margin-top: 20px; }
  .lit { color: var(--accent); }
  .q { margin-left: 6px; font-size: 12px; color: var(--text-2); font-variant-numeric: tabular-nums; }
  .q b { margin-left: 8px; font-weight: 650; color: var(--signal-pure); }
  .next { list-style: none; margin: 0; padding: 0; display: grid; gap: 1px; }
  .next button, .rows button { display: flex; align-items: center; gap: 11px; width: 100%; padding: 4px 8px 4px 5px; border-radius: var(--r); text-align: left; }
  .next button:hover, .rows button:hover { background: var(--fill-2); }
  .two { flex: 1; min-width: 0; display: grid; line-height: 1.35; }
  .two b { font-weight: 600; }
  .two span { font-size: 12px; color: var(--text-2); }
  em { font-style: normal; font-size: 12px; color: var(--text-2); font-variant-numeric: tabular-nums; }
  .line { grid-column: 1 / -1; margin-top: 22px; }
  .tiles { display: grid; grid-template-columns: repeat(var(--cols), minmax(0, 1fr)); gap: 10px; margin-bottom: 34px; }
  .tile { position: relative; border-radius: var(--r); overflow: hidden; background: var(--fill-2); }
  .tile:hover { background: color-mix(in srgb, var(--text) 15%, transparent); }
  .open { display: flex; align-items: center; gap: 12px; width: 100%; padding-right: 50px; text-align: left; }
  .go { position: absolute; right: 12px; top: 12px; display: grid; place-items: center; width: 34px; height: 34px; border-radius: 50%; background: var(--accent); color: var(--on-accent); opacity: 0; transition: opacity 120ms, transform 120ms var(--ease-out); }
  .tile:hover .go, .go:focus-visible { opacity: 1; }
  @media (hover: none) { .go { opacity: 1; } }
  section { margin-bottom: 32px; }
  .head { display: flex; align-items: baseline; justify-content: space-between; margin-bottom: 12px; }
  h2 { margin: 0; }
  .see { font-size: 12px; font-weight: 600; color: var(--text-2); }
  .see:hover { color: var(--text); }
  .rows { display: grid; grid-template-columns: repeat(auto-fill, minmax(260px, 1fr)); gap: 2px 16px; margin: 0 -5px; }
  @container (max-width: 936px) {
    .deck, .deck.alone { grid-template-columns: clamp(160px, 26%, 232px) minmax(0, 1fr); }
    .next { display: none; }
  }
  @media (max-width: 600px) {
    .deck, .deck.alone { grid-template-columns: 1fr; gap: 16px; }
    .cover { width: min(240px, 66vw); }
    .tiles { gap: 8px; }
    .open { padding-right: 8px; }
    .go { display: none; }
    .line { margin-top: 4px; }
  }
</style>
