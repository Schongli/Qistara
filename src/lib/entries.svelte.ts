// Playlists, Favorites and History hold library songs and YouTube songs side by side: their entries as tracks.
import { tx } from './i18n.svelte'
import { entryOf, createPlaylist, lib, setPlaylistItems, type Entry, type Playlist, type Track } from './library.svelte'
import { plural } from './format'
import { nav, toast } from './nav.svelte'
import { evaluate, type Rules } from './smart'
import { revive } from './youtube.svelte'
import { saved } from './ytsaved.svelte'

export function entryTrack(e: Entry): Track | null {
  if (typeof e === 'number') return lib.byId.get(e) ?? null
  const s = lib.streams.get(e)
  return s ? revive({ ...s, kind: 'audio' }) : null
}

const isTrack = (t: Track | null): t is Track => !!t

/** A playlist's songs: its entries, or what its rules pick from the library. */
export const playlistTracks = (p: Playlist): Track[] =>
  p.rules ? evaluate(lib.tracks, JSON.parse(p.rules) as Rules) : p.items.map(entryTrack).filter(isTrack)

/** Adds songs to a playlist, at the end or before entry `at`. */
export async function addTo(p: Playlist, tracks: Track[], at = p.items.length) {
  const entries = tracks.map(entryOf).filter((e): e is Entry => e !== null)
  if (!entries.length) return toast(tx('Only songs from your library and YouTube can go in a playlist.'))
  const before = p.items
  await setPlaylistItems(p.id, before.toSpliced(at, 0, ...entries), tracks)
  toast(tx('Added {0} to “{1}”.', plural(entries.length, 'song'), p.name), { label: tx('Undo'), run: () => setPlaylistItems(p.id, before) })
}

/** A new playlist of these songs, opened. */
export async function newPlaylistOf(name: string, tracks: Track[]) {
  const entries = tracks.map(entryOf).filter((e): e is Entry => e !== null)
  nav.root({ name: 'playlist', id: await createPlaylist(name, null, entries, tracks) })
}

/** The songs you love, newest first, then the YouTube songs you saved. */
export const favorites = (): Track[] => [
  ...lib.songs.filter((t) => t.loved).sort((a, b) => b.addedAt - a.addedAt),
  ...saved.songs.map(revive).filter(isTrack),
]

/** The last hundred songs you played, files and YouTube alike. */
export const history = (): Track[] =>
  [...lib.songs.map((t) => [t.lastPlayed, t.id] as const), ...[...lib.streams.values()].map((s) => [s.lastPlayed, s.path] as const)]
    .filter(([at]) => at)
    .sort(([a], [b]) => b! - a!)
    .slice(0, 100)
    .map(([, e]) => entryTrack(e))
    .filter(isTrack)
