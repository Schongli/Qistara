import { joinPath, pathKey } from './paths'
import { convertFileSrc, invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { best, words } from './find'
import { byName, collator } from './format'
import { tx } from './i18n.svelte'
import { SvelteMap } from 'svelte/reactivity'
import { serverSong, youtubeSongId } from './lyricsources'
import { why } from './why'

export interface Track {
  id: number
  path: string
  kind: 'audio' | 'video'
  title: string
  artist: string
  albumArtist: string
  album: string
  genre: string
  composer: string
  year: number | null
  track: number | null
  disc: number | null
  duration: number
  codec: string
  sampleRate: number | null
  bitDepth: number | null
  channels: number | null
  bitrate: number | null
  lossless: boolean
  art: string | null
  rating: number
  loved: boolean
  plays: number
  skips: number
  lastPlayed: number | null
  addedAt: number
}

export interface Album {
  key: string
  title: string
  artist: string
  year: number | null
  genre: string
  art: string | null
  tracks: Track[]
  addedAt: number
  duration: number
}

/** A playlist's entry: a library song (its id) or a YouTube song (its ytdl:// path, described in lib.streams). */
export type Entry = number | string

export interface Playlist {
  id: number
  name: string
  rules: string | null // JSON smart rules; null = manual
  folder: string // the sidebar folder it's in, '' = none
  items: Entry[]
}

/** A YouTube song as the database keeps it, for playlists and play history (user.rs). */
export type Stream = Pick<Track, 'path' | 'title' | 'artist' | 'album' | 'duration' | 'art' | 'plays' | 'lastPlayed'>

export interface Artist {
  name: string
  albums: Album[]
  art: string | null
}

class Library {
  // raw: 50k tracks must not become 50k deep proxies; updates replace the array
  tracks = $state.raw<Track[]>([])
  folders = $state.raw<string[]>([])
  playlists = $state.raw<Playlist[]>([])
  streams = $state.raw(new Map<string, Stream>())
  artDir = $state('')
  streamArtDir = $state('')
  loaded = $state(false)
  scan = $state<{ done: number; total: number } | null>(null)
  error = $state('')

  #grouped = $derived(group(this.tracks))
  get albums() { return this.#grouped.albums }
  get artists() { return this.#grouped.artists }
  get genres() { return this.#grouped.genres }
  songs = $derived(this.tracks.filter((t) => t.kind === 'audio').sort((a, b) => collator.compare(a.title, b.title)))
  videos = $derived(this.tracks.filter((t) => t.kind === 'video').sort((a, b) => collator.compare(a.title, b.title)))
  recent = $derived([...this.#grouped.albums].sort((a, b) => b.addedAt - a.addedAt))
  byId = $derived(new Map(this.tracks.map((t) => [t.id, t])))
  composers = $derived.by(() => {
    const m = new Map<string, Track[]>()
    for (const t of this.tracks) {
      if (t.kind !== 'audio' || !t.composer) continue
      const of = m.get(t.composer)
      if (of) of.push(t)
      else m.set(t.composer, [t])
    }
    return [...m.entries()].sort((a, b) => byName(a[0], b[0])).map(([name, tracks]) => ({ name, tracks }))
  })

  async load() {
    try {
      const l = await invoke<{ tracks: Track[]; folders: string[]; playlists: Playlist[]; streams: Stream[]; artDir: string; streamArtDir: string }>('library')
      this.tracks = l.tracks
      this.folders = l.folders
      this.playlists = l.playlists
      this.streams = new Map(l.streams.map((s) => [s.path, s]))
      this.artDir = l.artDir
      this.streamArtDir = l.streamArtDir
      this.loaded = true
    } catch (e) {
      this.error = why(e)
    }
  }
}

export const lib = new Library()

/** Replaces one track in place so every derived view updates, without a reload. */
export function patchTrack(id: number, patch: Partial<Track>) {
  lib.tracks = lib.tracks.map((t) => (t.id === id ? { ...t, ...patch } : t))
}

export async function rate(t: Track, rating: number) {
  patchTrack(t.id, { rating })
  await invoke('rate', { id: t.id, rating })
}

export async function love(t: Track, loved = !t.loved) {
  patchTrack(t.id, { loved })
  await invoke('love', { id: t.id, loved })
}

/** Whether a song that isn't a file can be kept by its path: YouTube's and your servers' can, a radio stream isn't one. */
export const keeps = (path: string) => !!youtubeSongId(path) || !!serverSong(path)
/** What a playlist keeps of a song. */
export const entryOf = (t: Track): Entry | null => (t.id > 0 ? t.id : keeps(t.path) ? t.path : null)

/** The songs among `tracks` that aren't files, described for the database; the page knows them from now on. */
function describe(tracks: Track[]): Stream[] {
  const songs = tracks
    .filter((t) => typeof entryOf(t) === 'string')
    .map(({ path, title, artist, album, duration, art }) => {
      const { plays = 0, lastPlayed = null } = lib.streams.get(path) ?? {}
      return { path, title, artist, album, duration, art, plays, lastPlayed }
    })
  if (songs.length) lib.streams = new Map([...lib.streams, ...songs.map((s) => [s.path, s] as const)])
  return songs
}

/** `added`: the tracks among `items`, so YouTube songs that are new to the database are described to it. */
export async function createPlaylist(name: string, rules: string | null = null, items: Entry[] = [], added: Track[] = []) {
  const id = await invoke<number>('playlist_create', { name, rules, items, streams: describe(added) })
  lib.playlists = [...lib.playlists, { id, name, rules, folder: '', items }]
  return id
}

export async function updatePlaylist(id: number, name: string, rules: string | null) {
  lib.playlists = lib.playlists.map((p) => (p.id === id ? { ...p, name, rules } : p))
  await invoke('playlist_update', { id, name, rules })
}

export async function setPlaylistItems(id: number, items: Entry[], added: Track[] = []) {
  const streams = describe(added)
  lib.playlists = lib.playlists.map((p) => (p.id === id ? { ...p, items } : p))
  await invoke('playlist_items', { id, items, streams })
}

/** The sidebar's order and folders. */
export async function arrangePlaylists(list: Playlist[]) {
  lib.playlists = list
  await invoke('playlist_arrange', { order: list.map((p) => [p.id, p.folder]) })
}

/** A song that isn't a file was heard: it joins the history and Your Stats. */
export async function streamPlayed(t: Track) {
  const [song] = describe([t])
  const at = song && (await invoke<number | null>('stream_played', { song }))
  if (at) lib.streams = new Map(lib.streams).set(song.path, { ...song, plays: song.plays + 1, lastPlayed: at })
}

export async function deletePlaylist(id: number) {
  lib.playlists = lib.playlists.filter((p) => p.id !== id)
  await invoke('playlist_delete', { id })
}

listen<[number, number]>('scan-progress', (e) => (lib.scan = { done: e.payload[0], total: e.payload[1] }))
listen('library-changed', () => {
  lib.scan = null
  lib.load()
})
listen<string>('scan-error', (e) => {
  lib.scan = null
  lib.error = e.payload
})

// covers from your servers, fetched once each into streaming/art (servers.rs): "server:<server>/<cover>" → its name there
const fetched = new SvelteMap<string, string | null>()
const asked = new Set<string>()
function serverArt(art: string): string | null {
  if (!asked.has(art)) {
    asked.add(art)
    invoke<string | null>('server_cover', { art }).then((name) => fetched.set(art, name), () => fetched.set(art, null))
  }
  return fetched.get(art) ?? null
}
/** After Settings › Storage empties streaming/: fetch covers again instead of pointing at deleted files. */
export function forgetCovers() {
  asked.clear()
  fetched.clear()
}

/**
 * A cover as the page can show it: a library cover by cache name, a server's, a streamed one ("stream:<name>", kept in
 * streaming/art), a remote https picture as it is, or a session host's small JPEG.
 */
export function artUrl(art: string | null | undefined): string | null {
  if (!art) return null
  if (art.startsWith('server:')) return artUrl(serverArt(art))
  if (art.startsWith('https://') || art.startsWith('data:image/jpeg;base64,')) return art
  if (art.startsWith('stream:')) return lib.streamArtDir ? convertFileSrc(joinPath(lib.streamArtDir, art.slice(7))) : null
  return lib.artDir ? convertFileSrc(joinPath(lib.artDir, art)) : null
}

export const addFolder = (path: string) => invoke('add_folder', { path })
export const removeFolder = (path: string) => invoke('remove_folder', { path })
export const rescan = () => invoke('rescan')
/** The biggest picture there is of a song's cover: its file's own, its server's, or YT Music's at a larger size. */
export const largeCover = ({ path, art }: Pick<Track, 'path' | 'art'>): Promise<string | null> =>
  art?.startsWith('https://')
    ? Promise.resolve(art.replace(/=w\d+-h\d+/, '=w1200-h1200'))
    : invoke<string | null>('cover', { path, art }).then((p) => (p ? convertFileSrc(p) : null))

let extensions: Promise<{ audio: string[]; video: string[] }> | null = null
/** Supported file extensions, from the scanner so the lists never drift. */
export const mediaExtensions = () => (extensions ??= invoke('extensions'))

let adHoc = -1
/** A track for a file outside the library (opened, dropped, downloaded), or the library's own when it has it. Null when
 *  it isn't there or isn't something mpv plays. */
export async function fileTrack(path: string): Promise<Track | null> {
  const known = lib.tracks.find((t) => pathKey(t.path) === pathKey(path))
  if (known) return known
  const t = await invoke<Track | null>('file_track', { path })
  return t && { ...t, id: adHoc-- }
}

export const albumArtist = (t: Track) => t.albumArtist || t.artist || tx('Unknown Artist')
/** Names an album wherever it's kept (pins): the same in every language. */
export const albumKey = (t: Track) => `${(t.albumArtist || t.artist || 'Unknown Artist').toLowerCase()}\u0000${(t.album || 'Unknown Album').toLowerCase()}`

const trackOrder = (x: Track, y: Track) =>
  (x.disc ?? 1) - (y.disc ?? 1) || (x.track ?? 999) - (y.track ?? 999) || collator.compare(x.title, y.title)

export function group(tracks: Track[]) {
  const albums = new Map<string, Album>()
  for (const t of tracks) {
    if (t.kind !== 'audio') continue
    const key = albumKey(t)
    let a = albums.get(key)
    if (!a) {
      a = { key, title: t.album || tx('Unknown Album'), artist: albumArtist(t), year: null, genre: '', art: null, tracks: [], addedAt: 0, duration: 0 }
      albums.set(key, a)
    }
    a.tracks.push(t)
    a.year ??= t.year
    a.genre ||= t.genre
    a.art ??= t.art
    a.addedAt = Math.max(a.addedAt, t.addedAt)
    a.duration += t.duration
  }
  const list = [...albums.values()]
  for (const a of list) a.tracks.sort(trackOrder)
  list.sort((x, y) => byName(x.artist, y.artist) || (x.year ?? 0) - (y.year ?? 0) || collator.compare(x.title, y.title))

  const artists = new Map<string, Artist>()
  const genres = new Map<string, Album[]>()
  for (const a of list) {
    const k = a.artist.toLowerCase()
    let ar = artists.get(k)
    if (!ar) artists.set(k, (ar = { name: a.artist, albums: [], art: null }))
    ar.albums.push(a)
    ar.art ??= a.art
    const g = a.genre || tx('Unknown Genre')
    const of = genres.get(g)
    if (of) of.push(a)
    else genres.set(g, [a])
  }
  return {
    albums: list,
    artists: [...artists.values()].sort((x, y) => byName(x.name, y.name)),
    genres: [...genres.entries()].sort((x, y) => collator.compare(x[0], y[0])).map(([name, albums]) => ({ name, albums })),
  }
}

export function search(q: string) {
  const w = words(q)
  return {
    artists: best(w, lib.artists, (a) => [a.name], 12),
    albums: best(w, lib.albums, (a) => [a.title, a.artist], 24),
    songs: best(w, lib.songs, (t) => [t.title, t.artist, t.album, t.composer], 100),
    videos: best(w, lib.videos, (t) => [t.title], 24),
  }
}
