// YouTube songs you saved and the ones you played lately, in kv like the rest of the app state (YT Music › Saved and
// Listen Again). They aren't in the library: they have no file, so no plays, ratings or tags.
import { tx } from './i18n.svelte'
import { kvLoad, kvSet } from './persist'
import { lib, love, type Track } from './library.svelte'
import { serverSong } from './lyricsources'
import { isLoved, toggleLove } from './servers.svelte'
import type { Kept } from './queue.svelte'
import { toast } from './nav.svelte'
import { whenPlayed } from './stats.svelte'
import { videoId } from './youtube.svelte'

const HEARD = 60

export const saved = $state({ songs: [] as Kept[], heard: [] as Kept[], loaded: false })
// nothing is saved until the stored lists are in, so they are never overwritten by shorter ones
Promise.all([kvLoad<Kept[]>('ytSaved'), kvLoad<Kept[]>('ytHeard')]).then(([songs, heard]) => {
  saved.songs = songs ?? []
  saved.heard = heard ?? []
  saved.loaded = true
}, (e) => console.warn('saved YouTube songs:', e))

const kept = ({ path, title, artist, album, duration, art }: Track): Kept => ({ path, title, artist, album, duration, art, kind: 'audio' })
const put = (songs: Kept[]) => {
  saved.songs = songs
  kvSet('ytSaved', $state.snapshot(songs))
}

export const isSaved = (t: Track) => saved.songs.some((s) => s.path === t.path)

/** Saves a YouTube song, or takes it out again (which can be undone). */
export function toggleSaved(t: Track) {
  if (!saved.loaded || !videoId(t)) return
  const at = saved.songs.findIndex((s) => s.path === t.path)
  if (at < 0) return put([kept(t), ...saved.songs])
  put(saved.songs.toSpliced(at, 1))
  toast(tx('Removed “{0}” from your saved songs.', t.title), { label: tx('Undo'), run: () => put(saved.songs.toSpliced(at, 0, kept(t))) })
}

/** Love for any song: a library song is loved here, a server's on its server, a YouTube song is saved. */
export const loveAny = (t: Track) => (t.id > 0 ? love(lib.byId.get(t.id) ?? t) : serverSong(t.path) ? toggleLove(t) : toggleSaved(t))
/** Whether it is (the library's own copy knows, not the queue's), or null for what can't be: a stream, an opened file. */
export const lovedAny = (t: Track): boolean | null =>
  t.id > 0 ? (lib.byId.get(t.id)?.loved ?? t.loved) : videoId(t) ? isSaved(t) : serverSong(t.path) ? isLoved(t) : null

const putHeard = (songs: Kept[]) => {
  saved.heard = songs.slice(0, HEARD)
  kvSet('ytHeard', $state.snapshot(saved.heard))
}
whenPlayed((t) => {
  if (saved.loaded && videoId(t)) putHeard([kept(t), ...saved.heard.filter((s) => s.path !== t.path)])
})
/** Empties Listen Again (which can be undone). */
export function forgetHeard() {
  const had = saved.heard
  putHeard([])
  toast(tx('Listen Again is cleared.'), { label: tx('Undo'), run: () => putHeard(had) })
}
