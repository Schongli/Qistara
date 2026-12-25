// Last.fm and ListenBrainz: "now playing" when a song starts, a scrobble once it counts as played (stats.svelte.ts).
import { tx } from './i18n.svelte'
import { invoke } from '@tauri-apps/api/core'
import { untrack } from 'svelte'
import { queue } from './queue.svelte'
import { whenPlayed } from './stats.svelte'
import { lock } from './player.svelte'
import type { Track } from './library.svelte'
import { lookupSong, youtubeSongId } from './lyricsources'
import { why } from './why'

export const lastfm = $state({ configured: false, user: null as string | null, waiting: false, error: '', pending: 0 })

export async function refresh() {
  const s = await invoke<{ configured: boolean; user: string | null }>('lastfm_status').catch(() => null)
  if (s) Object.assign(lastfm, s)
}
refresh()

export const listenbrainz = $state({ user: null as string | null, error: '', pending: 0, busy: false })
invoke<string | null>('listenbrainz_status').then((u) => (listenbrainz.user = u), () => {})

export async function connectListenBrainz(token: string) {
  listenbrainz.busy = true
  listenbrainz.error = ''
  try {
    listenbrainz.user = await invoke<string>('listenbrainz_connect', { token })
  } catch (e) {
    listenbrainz.error = why(e)
  } finally {
    listenbrainz.busy = false
  }
}
export async function leaveListenBrainz() {
  await invoke('listenbrainz_logout').catch((e) => (listenbrainz.error = why(e)))
  Object.assign(listenbrainz, { user: null, pending: 0 })
}

// Last.fm only accepts tracks over 30 s with an artist and title; listening along to someone else's session isn't
// your listening (their Last.fm scrobbles it)
const eligible = (t: Track) => !lock.following && t.kind === 'audio' && !!t.artist && !!t.title && (t.duration === 0 || t.duration > 30)
const payload = (t: Track, timestamp = 0) => {
  // a YouTube title without its "(Official Video)", or the listen would be of a song nobody else has heard
  const { artist, title, album } = youtubeSongId(t.path) ? lookupSong(t) : t
  return { s: { artist, track: title, album, duration: Math.round(t.duration), timestamp } }
}

$effect.root(() => {
  $effect(() => {
    const t = queue.current
    untrack(() => {
      if (!t || !eligible(t)) return
      if (lastfm.user) invoke('lastfm_now_playing', payload(t)).catch(() => {})
      if (listenbrainz.user) invoke('listenbrainz_now', payload(t)).catch(() => {})
    })
  })
})

whenPlayed((t, startedAt) => {
  if (!eligible(t)) return
  const listen = payload(t, Math.floor(startedAt))
  if (lastfm.user) invoke<number>('lastfm_scrobble', listen).then((n) => (lastfm.pending = n), (e) => (lastfm.error = why(e)))
  if (listenbrainz.user) invoke<number>('listenbrainz_listen', listen).then((n) => (listenbrainz.pending = n), (e) => (listenbrainz.error = why(e)))
})

export async function connect() {
  lastfm.error = ''
  try {
    await invoke('lastfm_begin')
    lastfm.waiting = true
  } catch (e) {
    lastfm.error = why(e)
  }
}

export async function finish() {
  try {
    lastfm.user = await invoke<string>('lastfm_finish')
    lastfm.waiting = false
    lastfm.error = ''
  } catch (e) {
    lastfm.error = tx('{0}. Approve Qistara on the Last.fm page first, then try again.', e)
  }
}
