<script lang="ts">
  // Quick Search (Ctrl+K): your songs, albums, artists and playlists, every page, and every action, from the keyboard.
  import Picker, { type Choice } from './Picker.svelte'
  import { NAV } from './Sidebar.svelte'
  import { entryTrack, history, playlistTracks } from '../lib/entries.svelte'
  import { best, words } from '../lib/find'
  import { KEYS, shown } from '../lib/keys.svelte'
  import { lib, rescan, search, type Album, type Track } from '../lib/library.svelte'
  import { newPlaylist, shuffle } from '../lib/menu.svelte'
  import { nav, ui, type Route } from '../lib/nav.svelte'
  import { SHOWS_VIDEO } from '../lib/os'
  import { importPlaylist } from '../lib/playlistio'
  import { queue } from '../lib/queue.svelte'
  import { shortcutsFor } from '../lib/shortcuts'
  import { setSleep, sleep } from '../lib/sleep.svelte'
  import { isYouTubeLink } from '../lib/videolink'
  import { openLink } from '../lib/youtube.svelte'
  import { openSearch } from '../lib/ytmusic.svelte'
  import { saved } from '../lib/ytsaved.svelte'

  let { onclose }: { onclose: () => void } = $props()
  let query = $state('')
  const q = $derived(words(query))

  const go = (id: string, label: string, icon: string, route: Route): Choice => ({ id: `go-${id}`, label, icon, run: () => nav.root(route) })
  const PAGES: Choice[] = [
    ...NAV.flatMap((g) => g.items).filter((i) => i.id !== 'search' && (!i.when || i.when())).map((i) => go(i.id, i.label, i.icon, i.route)),
    go('eq', 'Equalizer', 'SlidersHorizontal', { name: 'eq' }),
    go('duplicates', 'Duplicates', 'Cards', { name: 'duplicates' }),
    ...[['general', 'General'], ['appearance', 'Appearance'], ['playback', 'Playback'], ['lyrics', 'Lyrics'], ['integrations', 'Integrations']]
      .map(([tab, name]) => go(`set-${tab}`, `Settings: ${name}`, 'Gear', { name: 'settings', tab })),
  ]
  const act = (id: string, label: string, icon: string, run: () => unknown): Choice => ({ id: `do-${id}`, label, icon, run })
  const ICONS: Record<string, string> = { Playback: 'Play', Library: 'FolderOpen', Window: 'SquaresFour' }
  const ACTIONS: Choice[] = [
    act('shuffle-all', 'Shuffle all songs', 'Shuffle', () => shuffle(lib.songs)),
    ...shortcutsFor(SHOWS_VIDEO)
      .filter((s) => s.group !== 'Video' && KEYS[s.keys] && !['Ctrl+K', 'Ctrl+F', 'Esc'].includes(s.keys))
      .map((s) => ({ id: `key-${s.keys}`, label: s.label, icon: ICONS[s.group], keys: shown(s.keys), run: KEYS[s.keys].run })),
    act('now', 'Now Playing', 'ArrowsOutSimple', () => (ui.nowPlaying = !!queue.current)),
    ...[15, 30, 60].map((m) => act(`sleep-${m}`, `Sleep timer: ${m} minutes`, 'Moon', () => setSleep(m))),
    act('sleep-song', 'Sleep timer: end of this song', 'Moon', () => setSleep('song')),
    ...(sleep.until || sleep.endOfSong ? [act('sleep-off', 'Sleep timer: off', 'Moon', () => setSleep(null))] : []),
    act('clear', 'Clear Up Next', 'X', () => queue.clearUpNext()),
    act('smart', 'New smart playlist', 'Sparkle', () => (ui.editor = { name: 'New Smart Playlist' })),
    act('import', 'Import a playlist (M3U)', 'Playlist', importPlaylist),
    act('rescan', 'Rescan the library', 'ArrowsClockwise', rescan),
  ]

  const song = (t: Track): Choice => ({ id: `song-${t.id}`, label: t.title, sub: [t.artist, t.album].filter(Boolean).join(' — '), art: t.art, run: (also) => (also ? queue.playNext([t]) : queue.play([t])) })
  const album = (a: Album): Choice => ({ id: `album-${a.key}`, label: a.title, sub: a.artist, art: a.art, run: (also) => (also ? queue.playNext(a.tracks) : nav.go({ name: 'album', key: a.key })) })

  /** The YouTube songs Qistara knows: in your playlists, saved, or played before. */
  const known = $derived([...new Map([...lib.streams.values(), ...saved.songs].map((s) => [s.path, s])).values()])
  const groups = $derived.by(() => {
    if (isYouTubeLink(query)) return [{ title: 'YouTube', items: [act('link', 'Open this link', 'YoutubeLogo', () => openLink(query.trim()))] }]
    if (!q.length) return [{ title: 'Played lately', items: history().slice(0, 6).map(song) }, { title: 'Actions', items: ACTIONS.slice(0, 8) }]
    const r = search(query)
    const yt = best(q, known, (s) => [s.title, s.artist], 4)
    const pick = (list: Choice[], n: number) => best(q, list, (c) => [c.label], n)
    return [
      { title: 'Songs', items: r.songs.slice(0, 6).map(song) },
      { title: 'YouTube songs', items: yt.map((s) => entryTrack(s.path) ?? null).filter((t): t is Track => !!t).map(song) },
      { title: 'Albums', items: r.albums.slice(0, 4).map(album) },
      { title: 'Artists', items: r.artists.slice(0, 4).map((a) => ({ id: `artist-${a.name}`, label: a.name, art: a.art, round: true, run: (also: boolean) => (also ? queue.playNext(a.albums.flatMap((x) => x.tracks)) : nav.go({ name: 'artists', artist: a.name })) })) },
      { title: 'Playlists', items: best(q, lib.playlists, (p) => [p.name], 4).map((p) => ({ id: `list-${p.id}`, label: p.name, icon: p.rules ? 'Sparkle' : 'Playlist', run: (also: boolean) => (also ? queue.playNext(playlistTracks(p)) : nav.root({ name: 'playlist', id: p.id })) })) },
      { title: 'Go to', items: pick(PAGES, 4) },
      { title: 'Actions', items: pick(ACTIONS, 5) },
      { title: 'Online', items: [act('ytm', `Search YT Music for “${query.trim()}”`, 'YoutubeLogo', () => openSearch(query.trim()))] },
    ]
  })
</script>

<Picker label="Quick Search" placeholder="Songs, albums, pages, actions…" bind:query {groups} {onclose} hint="Enter opens or plays it. Shift+Enter plays music next." />
