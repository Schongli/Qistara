<script lang="ts">
  import { tx } from '../lib/i18n.svelte'
  // Quick Search (Ctrl+K): your songs, albums, artists and playlists, every page, and every action, from the keyboard.
  import Picker, { type Choice } from './Picker.svelte'
  import { NAV, serverItems } from './Sidebar.svelte'
  import { entryTrack, history, playlistTracks } from '../lib/entries.svelte'
  import { best, words } from '../lib/find'
  import { KEYS, shown } from '../lib/keys.svelte'
  import { lib, rescan, search, type Album, type Track } from '../lib/library.svelte'
  import { newPlaylist, shuffle } from '../lib/menu.svelte'
  import { nav, ui, type Route } from '../lib/nav.svelte'
  import { SHOWS_VIDEO } from '../lib/os'
  import { followLink, knowsLink } from '../lib/open'
  import { importPlaylist } from '../lib/playlistio'
  import { queue } from '../lib/queue.svelte'
  import { shortcutsFor } from '../lib/shortcuts'
  import { setSleep, sleep } from '../lib/sleep.svelte'
  import { isYouTubeLink } from '../lib/videolink'
  import { openSearch } from '../lib/ytmusic.svelte'
  import { saved } from '../lib/ytsaved.svelte'

  let { onclose }: { onclose: () => void } = $props()
  let query = $state('')
  const q = $derived(words(query))

  const go = (id: string, label: string, icon: string, route: Route): Choice => ({ id: `go-${id}`, label, icon, run: () => nav.root(route) })
  const PAGES: Choice[] = [
    ...NAV.flatMap((g) => g.items).filter((i) => i.id !== 'search' && (!i.when || i.when())).map((i) => go(i.id, tx(i.label), i.icon, i.route)),
    ...serverItems().map((i) => go(i.id, i.label, i.icon, i.route)),
    go('eq', tx('Equalizer'), 'SlidersHorizontal', { name: 'eq' }),
    go('duplicates', tx('Duplicates'), 'Cards', { name: 'duplicates' }),
    ...[['general', tx('General')], ['appearance', tx('Appearance')], ['playback', tx('Playback')], ['lyrics', tx('Lyrics')], ['integrations', tx('Integrations')]]
      .map(([tab, name]) => go(`set-${tab}`, tx('Settings: {0}', name), 'Gear', { name: 'settings', tab })),
  ]
  const act = (id: string, label: string, icon: string, run: () => unknown): Choice => ({ id: `do-${id}`, label, icon, run })
  const ICONS: Record<string, string> = { Playback: 'Play', Library: 'FolderOpen', Window: 'SquaresFour' }
  const ACTIONS: Choice[] = [
    act('shuffle-all', tx('Shuffle all songs'), 'Shuffle', () => shuffle(lib.songs)),
    ...shortcutsFor(SHOWS_VIDEO)
      .filter((s) => s.group !== 'Video' && KEYS[s.keys] && !['Ctrl+K', 'Ctrl+F', 'Esc'].includes(s.keys))
      .map((s) => ({ id: `key-${s.keys}`, label: tx(s.label), icon: ICONS[s.group], keys: shown(s.keys), run: KEYS[s.keys].run })),
    act('now', tx('Now Playing'), 'ArrowsOutSimple', () => (ui.nowPlaying = !!queue.current)),
    ...[15, 30, 60].map((m) => act(`sleep-${m}`, tx('Sleep timer: {0} minutes', m), 'Moon', () => setSleep(m))),
    act('sleep-song', tx('Sleep timer: end of this song'), 'Moon', () => setSleep('song')),
    ...(sleep.until || sleep.endOfSong ? [act('sleep-off', tx('Sleep timer: off'), 'Moon', () => setSleep(null))] : []),
    act('clear', tx('Clear Up Next'), 'X', () => queue.clearUpNext()),
    act('smart', tx('New smart playlist'), 'Sparkle', () => (ui.editor = { name: tx('New Smart Playlist') })),
    act('import', tx('Import a playlist (M3U)'), 'Playlist', importPlaylist),
    act('import-link', tx('Import a playlist from a link (Spotify, Apple Music, Tidal, Deezer)'), 'Playlist', () => (ui.importLink = '')),
    act('rescan', tx('Rescan the library'), 'ArrowsClockwise', rescan),
  ]

  const song = (t: Track): Choice => ({ id: `song-${t.id}`, label: t.title, sub: [t.artist, t.album].filter(Boolean).join(' — '), art: t.art, run: (also) => (also ? queue.playNext([t]) : queue.play([t])) })
  const album = (a: Album): Choice => ({ id: `album-${a.key}`, label: a.title, sub: a.artist, art: a.art, run: (also) => (also ? queue.playNext(a.tracks) : nav.go({ name: 'album', key: a.key })) })

  /** The songs Qistara knows that aren't files, YouTube's and your servers': in your playlists, saved, or played before. */
  const known = $derived([...new Map([...lib.streams.values(), ...saved.songs].map((s) => [s.path, s])).values()])
  const groups = $derived.by(() => {
    if (knowsLink(query)) return [{ title: tx('Link'), items: [isYouTubeLink(query) ? act('link', tx('Open this link'), 'YoutubeLogo', () => followLink(query)) : act('link', tx('Import this playlist'), 'Playlist', () => followLink(query))] }]
    if (!q.length) return [{ title: tx('Played lately'), items: history().slice(0, 6).map(song) }, { title: tx('Actions'), items: ACTIONS.slice(0, 8) }]
    const r = search(query)
    const yt = best(q, known, (s) => [s.title, s.artist], 4)
    const pick = (list: Choice[], n: number) => best(q, list, (c) => [c.label], n)
    return [
      { title: tx('Songs'), items: r.songs.slice(0, 6).map(song) },
      { title: tx('Streamed songs'), items: yt.map((s) => entryTrack(s.path) ?? null).filter((t): t is Track => !!t).map(song) },
      { title: tx('Albums'), items: r.albums.slice(0, 4).map(album) },
      { title: tx('Artists'), items: r.artists.slice(0, 4).map((a) => ({ id: `artist-${a.name}`, label: a.name, art: a.art, round: true, run: (also: boolean) => (also ? queue.playNext(a.albums.flatMap((x) => x.tracks)) : nav.go({ name: 'artists', artist: a.name })) })) },
      { title: tx('Playlists'), items: best(q, lib.playlists, (p) => [p.name], 4).map((p) => ({ id: `list-${p.id}`, label: p.name, icon: p.rules ? 'Sparkle' : 'Playlist', run: (also: boolean) => (also ? queue.playNext(playlistTracks(p)) : nav.root({ name: 'playlist', id: p.id })) })) },
      { title: tx('Go to'), items: pick(PAGES, 4) },
      { title: tx('Actions'), items: pick(ACTIONS, 5) },
      { title: tx('Online'), items: [act('ytm', tx('Search YT Music for “{0}”', query.trim()), 'YoutubeLogo', () => openSearch(query.trim()))] },
    ]
  })
</script>

<Picker label={tx('Quick Search')} placeholder={tx('Songs, albums, pages, actions…')} bind:query {groups} {onclose} hint={tx('Enter opens or plays it. Shift+Enter plays music next.')} />
