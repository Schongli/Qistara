// Playlist import/export as M3U8.
import { tx } from './i18n.svelte'
import { invoke } from '@tauri-apps/api/core'
import { open, save } from '@tauri-apps/plugin-dialog'
import { createPlaylist, entryOf, lib, type Track } from './library.svelte'
import { buildM3u, isPosixDir, parseM3u, type M3uEntry } from './m3u'
import { nav, toast } from './nav.svelte'
import { plural } from './format'
import { isYouTubeLink, parseVideoId } from './videolink'
import { videoTrack } from './youtube.svelte'
import { why } from './why'

export async function exportPlaylist(name: string, tracks: Track[]) {
  const path = await save({ title: tx('Export playlist'), defaultPath: `${name.replace(/[\\/:*?"<>|]/g, '_')}.m3u8`, filters: [{ name: tx('M3U8 playlist'), extensions: ['m3u8', 'm3u'] }] })
  if (!path) return
  try {
    // a server's songs have no address another player could open
    const out = tracks.filter((t) => !t.path.startsWith('server://'))
    await invoke('write_playlist', { path, text: buildM3u(out) })
    const left = tracks.length - out.length
    toast([tx('Exported {0}', plural(out.length, 'song')), left && tx('{0} from your servers can’t be exported.', plural(left, 'song'))].filter(Boolean).join('. '))
  } catch (e) {
    toast(why(e))
  }
}

/** A YouTube link in a playlist file, as a song. Its title line is "Artist - Title". */
function linked(e: M3uEntry): Track | null {
  const id = isYouTubeLink(e.path) ? parseVideoId(e.path) : null
  if (!id) return null
  const [, artist = '', title = ''] = e.title?.match(/^(?:(.+?) - )?(.+)$/) ?? []
  return videoTrack(id, { title: title || id, artist, duration: e.duration ?? 0 })
}

export async function importPlaylist() {
  const file = await open({ multiple: false, title: tx('Import playlist'), filters: [{ name: tx('Playlists'), extensions: ['m3u8', 'm3u'] }] })
  if (typeof file !== 'string') return
  try {
    const text = await invoke<string>('read_text', { path: file, playlist: true })
    const dir = file.replace(/[\\/][^\\/]*$/, '')
    // Windows paths ignore case; Linux and macOS (as Qistara's library sees them) don't
    const key = isPosixDir(dir) ? (p: string) => p : (p: string) => p.toLowerCase()
    const byPath = new Map(lib.tracks.map((t) => [key(t.path), t]))
    const entries = parseM3u(text, dir)
    const tracks = entries.map((e) => byPath.get(key(e.path)) ?? linked(e)).filter((t): t is Track => !!t)
    const name = file.split(/[\\/]/).pop()!.replace(/\.m3u8?$/i, '')
    const id = await createPlaylist(name, null, tracks.map(entryOf).filter((e) => e !== null), tracks)
    nav.root({ name: 'playlist', id })
    const missing = entries.length - tracks.length
    toast(tx('Imported {0}{1}', plural(tracks.length, 'song'), missing ? tx('; {0} not in your library', missing) : ''))
  } catch (e) {
    toast(why(e))
  }
}
