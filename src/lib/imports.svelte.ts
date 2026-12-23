// Importing a playlist from Spotify, Apple Music or Tidal as a playlist of your own matching files, and filling what you
// don't have with the same songs from YT Music.
import { entryOf, createPlaylist, lib, setPlaylistItems, type Entry, type Track } from './library.svelte'
import { entryTrack } from './entries.svelte'
import { kvGet, kvSet } from './persist'
import { matchTracks, type RemoteTrack } from './spotify'
import { search, songTrack } from './ytmusic.svelte'

export interface ImportResult {
  found: number
  total: number
  missing: RemoteTrack[]
  playlist?: number
  error?: string
  /** the playlist's songs in their order there, with what was found for each */
  songs?: { song: RemoteTrack; track: Track | null }[]
}

const isTrack = (t: Track | null): t is Track => !!t
const isYouTube = (e: Entry) => typeof e === 'string'

const result = (playlist: number, songs: { song: RemoteTrack; track: Track | null }[]): ImportResult => {
  const missing = songs.filter((s) => !s.track).map((s) => s.song)
  return { found: songs.length - missing.length, total: songs.length, missing, playlist, songs }
}

/** `mapKey` (kv): remote playlist id → our playlist id, so importing again updates the same playlist;
 *  each service's sign-out clears its map. */
export async function importInto(mapKey: string, id: string, name: string, list: RemoteTrack[]): Promise<ImportResult> {
  const map = (await kvGet<Record<string, number>>(mapKey)) ?? {}
  // update the earlier import unless it was deleted (or turned into something else)
  const earlier = lib.playlists.find((p) => p.id === map[id] && !p.rules)
  // your files first, then the YouTube songs that filled its gaps last time
  const filled = (earlier?.items ?? []).filter(isYouTube).map(entryTrack).filter(isTrack)
  const { found } = matchTracks(list, [...lib.tracks, ...filled])
  const songs = list.map((song, i) => ({ song, track: found[i] }))
  const tracks = found.filter(isTrack)
  const items = tracks.map(entryOf).filter((e) => e !== null)
  if (earlier) await setPlaylistItems(earlier.id, items, tracks)
  else map[id] = await createPlaylist(name, null, items, tracks)
  await kvSet(mapKey, map)
  return result(map[id], songs)
}

/** Looks the missing songs up on YT Music (their title and first artist) and puts the ones that are clearly the same
 *  song (title, artist and length) in their places. `progress`: how many have been looked up. */
export async function fillFromYtm(r: ImportResult, progress: (done: number) => void): Promise<ImportResult> {
  if (!r.songs || !r.playlist) return r
  const songs = r.songs.map((s) => ({ ...s }))
  const todo = songs.filter((s) => !s.track)
  let done = 0
  let failed: unknown = null
  async function worker() {
    for (let s = todo.shift(); s && !failed; s = todo.shift()) {
      try {
        const shelves = await search(`${s.song.title} ${s.song.artists[0] ?? ''}`.trim(), 'songs')
        const tracks = shelves.flatMap((x) => x.items).filter((i) => i.kind === 'song').slice(0, 10).map(songTrack)
        s.track = matchTracks([s.song], tracks).found[0]
      } catch (e) {
        failed = e
      }
      progress(++done)
    }
  }
  await Promise.all([worker(), worker(), worker()])
  const tracks = songs.map((s) => s.track).filter(isTrack)
  await setPlaylistItems(r.playlist, tracks.map(entryOf).filter((e) => e !== null), tracks)
  return { ...result(r.playlist, songs), ...(failed ? { error: String(failed) } : {}) }
}
