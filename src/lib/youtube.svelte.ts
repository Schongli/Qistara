// YouTube: search results, pasted links and Liked Music (ytweb.rs, or yt-dlp for what it can't read) become tracks
// whose path is ytdl://<watch url>. The streaming engine plays them (player.svelte.ts loadTrack); mpv's ytdl hook
// with our yt-dlp plays what the engine can't.
import { tx } from './i18n.svelte'
import { invoke } from '@tauri-apps/api/core'
import { remoteTrack } from './radio.svelte'
import { ytCookies } from './downloads.svelte'
import './account.svelte'
import { cmd, engine, mpv, onMpvEvent, SHOWS_VIDEO } from './player.svelte'
import { queue, type Kept } from './queue.svelte'
import { nav, toast } from './nav.svelte'
import { settings } from './settings.svelte'
import type { Track } from './library.svelte'
import { endedEarly, lastReason, LIVE, streamedId } from './streamend'
import { youtubeSongId } from './lyricsources'
import { serverTrack } from './servers.svelte'
import { why } from './why'

type Video = { id: string; title: string; channel: string; duration: number | null }

export const yt = $state({ tracks: [] as Track[], title: '', loading: false, error: '' })

// one track per video for the whole session: the same song found twice keeps its id, so the now-playing mark,
// play-next checks and the queue all recognise it
const byVideo = new Map<string, Track>()

/** The track for a YouTube video id; what's known about it (a YT Music album and square art) fills in what isn't. */
export function videoTrack(id: string, info: Partial<Track> & { title: string }): Track {
  const known = byVideo.get(id)
  if (known) {
    if (info.album && known.album === 'YouTube') Object.assign(known, { album: info.album, art: info.art ?? known.art })
    return known
  }
  const t = remoteTrack({
    path: `ytdl://https://www.youtube.com/watch?v=${id}`, album: 'YouTube', codec: 'YouTube', art: `https://i.ytimg.com/vi/${id}/mqdefault.jpg`, ...info,
  })
  byVideo.set(id, t)
  return t
}

const watching = new Map<string, Track>()

/** The video version of a YouTube song: the same page played with its picture (player.svelte.ts loadTrack). */
export function watchTrack(t: Track): Track | null {
  const id = videoId(t)
  if (!id) return null
  if (t.kind === 'video') return t
  let w = watching.get(id)
  if (!w) {
    const { id: _, ...song } = t
    watching.set(id, (w = remoteTrack({ ...song, kind: 'video' })))
  }
  return w
}

/** Back to the song, sound only. */
export function listenTrack(t: Track): Track | null {
  const id = videoId(t)
  return id ? videoTrack(id, { title: t.title, artist: t.artist, duration: t.duration }) : null
}

export const ytTrack = (v: Video) => videoTrack(v.id, { title: v.title, artist: v.channel, duration: v.duration ?? 0 })
/** The video id of a YouTube track, if it is one. */
export const videoId = (t: Track) => youtubeSongId(t.path)

async function run(title: string, cmd: string, args: Record<string, string>) {
  yt.loading = true
  yt.error = ''
  try {
    yt.tracks = (await invoke<Video[]>(cmd, { ...args, cookies: ytCookies() })).map(ytTrack)
    yt.title = title
  } catch (e) {
    yt.error = why(e)
  } finally {
    yt.loading = false
  }
}

/** Searches, or opens the text as a link when it is one. */
export const lookUp = (text: string) =>
  /^https?:\/\//i.test(text.trim()) ? run(tx('From your link'), 'youtube_list', { url: text.trim() }) : run(tx('Results for “{0}”', text.trim()), 'youtube_search', { query: text })
export const likedMusic = () => run(tx('Liked Music'), 'youtube_list', { url: 'liked' })

// the same sign-in for playback as for search and downloads: the streaming engine's yt-dlp fallback, and mpv.rs
// sets the hook's yt-dlp options
$effect.root(() => {
  $effect(() => {
    const c = settings.ytCookies
    engine.want = { cookies: ytCookies(), premium: settings.ytQuality === 'premium', height: settings.ytVideo }
    if (!mpv.ready) return
    invoke('mpv_ytdl_sign_in', { cookies: c }).catch((e) => console.warn('YouTube playback sign-in:', e))
  })
})

/** A song kept in the database (the queue of last time, saved and played songs) as a track again. */
export function revive(k: Kept): Track | null {
  const id = youtubeSongId(k.path)
  if (!id) return serverTrack(k)
  const t = videoTrack(id, { title: k.title, artist: k.artist, album: k.album, duration: k.duration, art: k.art })
  return k.kind === 'video' && SHOWS_VIDEO ? watchTrack(t) : t
}
queue.revive = revive

// where the playing file was: its path, time and length as mpv last reported them (end-file comes after them)
let last = { path: '', time: 0, duration: 0 }
$effect.root(() => {
  $effect(() => {
    const { path, time, duration } = mpv
    if (path && time > 0 && duration > 0) last = { path, time, duration }
  })
})

/** Why mpv's hook can't be used (no yt-dlp or JavaScript runtime), or '' when it can. */
const hookMissing = () => invoke('youtube_ready').then(() => '', String)

// streams opened again through the engine after stopping early: once each, then through the hook
const again = new Set<string>()

/** Carries a stream on from where it stopped, `at`. False when nothing is left to try. */
async function reopen(t: Track, at: number) {
  if (again.has(t.path)) {
    if (await hookMissing()) return false
    engine.viaHook.add(t.path)
  } else again.add(t.path)
  void queue.resume(t, at)
  return true
}

/** Why a file, a station or a server's song wouldn't open, in words. */
const reason = async (t: Track) =>
  t.path.includes('://') ? tx('It isn’t answering.')
  : (await invoke('file_track', { path: t.path }).catch(() => null)) ? tx('The file can’t be read.')
  : tx('The file isn’t there any more.')

/** A song or video that couldn't be opened: it says why, and mpv has already moved on to what's next. For YouTube the
 *  hook is tried first when it can help: for a live stream, and for what the engine found but mpv couldn't play. */
async function failed(t: Track, fileError: unknown) {
  const id = videoId(t)
  let why = id ? String(fileError ?? '') : await reason(t)
  if (id && !engine.viaHook.has(t.path)) {
    const said = await invoke<string | null>('ytstream_why', { id }).catch(() => null)
    if (said && said !== LIVE) why = lastReason(said)
    else {
      const missing = await hookMissing()
      if (!missing) {
        engine.viaHook.add(t.path)
        return void queue.resume(t, 0)
      }
      why = missing
    }
  }
  const last = ++failures >= 3
  if (last) {
    // no network, most likely: don't run through the whole queue
    failures = 0
    await cmd('stop')
  }
  toast(tx(last ? 'Stopped: couldn’t play “{0}”. {1}' : 'Couldn’t play “{0}”. {1}', t.title, why))
}
let failures = 0 // in a row

/** A YouTube video's captions join its subtitle menu; each is fetched when it's chosen (mpv.rs with_parts). */
async function addCaptions(path: string) {
  const id = path.includes('/ytv/') && streamedId(path)
  if (!id) return
  const found = await invoke<[string, { name: string; lang: string }][]>('ytstream_captions', { id })
  for (const [url, c] of found) {
    if (mpv.path !== path) return
    await cmd('sub-add', url, 'auto', c.name, c.lang)
  }
}

onMpvEvent(async (e) => {
  if (e.event === 'start-file') return void (last = { path: '', time: 0, duration: 0 })
  if (e.event === 'playback-restart') return void (failures = 0)
  if (e.event === 'file-loaded') return void addCaptions(mpv.path ?? '').catch((e) => console.warn('YouTube captions:', e))
  if (e.event !== 'end-file') return
  const how = String(e.reason)
  const ended = last
  const t = queue.current
  // a song whose stream stopped before its end isn't finished: it carries on from there (mpv may already have
  // moved on to the next song)
  const vid = streamedId(ended.path)
  if (vid && endedEarly(how, ended.time, ended.duration)) {
    const is = (x: Track) => youtubeSongId(x.path) === vid
    const stopped = t && is(t) ? t : queue.items.find(is)
    if (stopped) {
      console.warn(`YouTube stream stopped at ${Math.round(ended.time)} s of ${Math.round(ended.duration)} s (${how}): opening it again there`)
      if (await reopen(stopped, ended.time)) return
    }
  }
  if (how === 'error' && t) await failed(t, e.file_error)
})

/** Opens a YouTube link (pasted, or typed in the search): a video plays, a playlist or album is listed. */
export async function openLink(url: string) {
  if (nav.route.name !== 'youtube') nav.go({ name: 'youtube' })
  await lookUp(url)
  if (!yt.error && yt.tracks.length === 1) await queue.play(yt.tracks)
}
