// YT Music (ytmusic.rs), as a guest or signed in (account.svelte.ts): what the Home shelves, your Library, search,
// album, artist and playlist pages show, and turning songs into tracks. Songs play from the streaming engine (ytstream.rs, player.svelte.ts loadTrack).
// Everything fetched stays in memory for the session (never in the database), like a browser tab would.
import { invoke } from '@tauri-apps/api/core'
import { queue } from './queue.svelte'
import { warm } from './player.svelte'
import { account } from './account.svelte'
import { kvLoad, kvSet } from './persist'
import { nav, toast } from './nav.svelte'
import { videoId, videoTrack } from './youtube.svelte'
import type { Track } from './library.svelte'

export interface Ref { name: string; id: string | null }
export interface Item {
  kind: 'song' | 'album' | 'artist' | 'playlist'
  id: string
  title: string
  subtitle: string
  artists: Ref[]
  album: Ref | null
  duration: number | null
  thumb: string | null
}
export interface Shelf { title: string; items: Item[] }
/** `more`: what brings the rest (morePage, moreHome); a long playlist comes a hundred songs at a time. */
export interface Page { title: string; subtitle: string; artists: Ref[]; thumb: string | null; tracks: Item[]; shelves: Shelf[]; more: string | null }
type More = Pick<Page, 'tracks' | 'shelves' | 'more'>
export interface Suggestions { searches: string[]; items: Item[] }
export type Filter = '' | 'songs' | 'albums' | 'artists' | 'playlists'

/** YT Music answers in Indonesian for Indonesian systems, in English otherwise. */
export const hl = () => (navigator.language.toLowerCase().startsWith('id') ? 'id' : 'en')

export const artistNames = (i: { artists: Ref[] }) => i.artists.map((a) => a.name).join(', ')

/** A song as a track the queue can play; the same video is always the same track. */
export const songTrack = (i: Item): Track =>
  videoTrack(i.id, { title: i.title, artist: artistNames(i), album: i.album?.name ?? 'YT Music', duration: i.duration ?? 0, ...(i.thumb && { art: i.thumb }) })

/** The other way round: a YouTube song as a card. */
export const songCard = (t: Track): Item => ({
  kind: 'song', id: videoId(t)!, title: t.title, subtitle: t.artist, artists: [{ name: t.artist, id: null }], album: { name: t.album, id: null }, duration: t.duration, thumb: t.art,
})

export const ytm = $state({
  home: null as Shelf[] | null, more: null as string | null, loading: false, error: '',
  // what was searched for lately, newest first
  recent: [] as string[],
  library: null as Shelf[] | null, libraryError: '',
})

/** The YT Music page as it was left, so Back and Forward find it again. */
export const view = $state({ q: '', filter: '' as Filter, found: null as Shelf[] | null, tab: 'home' as 'home' | 'saved' | 'library' })

/** Opens YT Music on a search (from the main search page). */
export function openSearch(q: string) {
  Object.assign(view, { q, filter: '', found: null })
  nav.go({ name: 'ytm' })
}

let recentLoaded = false
kvLoad<string[]>('ytmRecent').then((r) => {
  ytm.recent = [...new Set([...ytm.recent, ...(r ?? [])])]
  recentLoaded = true
}, () => {})
/** Puts a search first among the recent ones, or takes it out. */
export function remember(q: string, keep = true) {
  ytm.recent = [...(keep ? [q] : []), ...ytm.recent.filter((x) => x.toLowerCase() !== q.toLowerCase())].slice(0, 8)
  if (recentLoaded) kvSet('ytmRecent', $state.snapshot(ytm.recent))
}

/** Opens a card: a song plays, the rest have a page. */
export function openItem(i: Item) {
  if (i.kind === 'song') return playItem(i)
  nav.go(i.kind === 'album' ? { name: 'ytmAlbum', id: i.id } : i.kind === 'artist' ? { name: 'ytmArtist', id: i.id } : { name: 'ytmPlaylist', id: i.id })
}

const pages = new Map<string, Promise<Page>>()
const searches = new Map<string, Promise<Shelf[]>>()
const mores = new Map<string, Promise<More>>()
const suggested = new Map<string, Promise<Suggestions>>()
const once = <T>(cache: Map<string, Promise<T>>, key: string, load: () => Promise<T>) => {
  if (!cache.has(key)) cache.set(key, load().catch((e) => (cache.delete(key), Promise.reject(e))))
  return cache.get(key)!
}

export async function loadHome(again = false) {
  if (ytm.home && !again) return
  ytm.loading = true
  ytm.error = ''
  try {
    const r = await invoke<More>('ytm_home', { hl: hl() })
    ytm.home = r.shelves
    ytm.more = r.more
  } catch (e) {
    ytm.error = String(e)
  } finally {
    ytm.loading = false
  }
}

const fetchMore = (more: string) => once(mores, more, () => invoke<More>('ytm_more', { more, hl: hl() }))

/** Home's next shelves, as you scroll down to them. */
export async function moreHome() {
  const token = ytm.more
  if (!token) return
  const r = await fetchMore(token).catch((e) => (console.warn('YT Music:', e), null))
  if (ytm.more !== token) return
  ytm.home = [...(ytm.home ?? []), ...(r?.shelves ?? [])]
  ytm.more = r?.more ?? null
}

/** A page with its next songs added. */
export async function morePage(p: Page): Promise<Page> {
  if (!p.more) return p
  const r = await fetchMore(p.more)
  return { ...p, tracks: [...p.tracks, ...r.tracks], shelves: [...p.shelves, ...r.shelves], more: r.more }
}

// shortcut: a playlist plays up to this many songs, raise it if someone queues longer ones
const LONGEST = 2000
/** The songs of a long playlist that aren't on the page yet. */
export async function restOf(p: Page): Promise<Track[]> {
  let all = p
  while (all.more && all.tracks.length < LONGEST) all = await morePage(all)
  return all.tracks.slice(p.tracks.length).map(songTrack)
}

/** What YT Music suggests for a half-typed search. */
export const suggest = (query: string) => once(suggested, query.trim().toLowerCase(), () => invoke<Suggestions>('ytm_suggest', { query, hl: hl() }))

/** Your library (signed in): Liked Music and your playlists, then saved albums and followed artists. */
export async function loadLibrary(again = false) {
  if (ytm.library && !again) return
  ytm.libraryError = ''
  try {
    ytm.library = await invoke<Shelf[]>('ytm_library', { hl: hl() })
  } catch (e) {
    ytm.libraryError = String(e)
  }
}

// signing in or out changes what YT Music shows: Home is yours or a guest's, and pages may differ
let who: string | null | undefined
$effect.root(() => {
  $effect(() => {
    const now = account.info?.name ?? null
    if (who !== undefined && who !== now) {
      pages.clear()
      searches.clear()
      mores.clear()
      suggested.clear()
      ytm.library = null
      if (ytm.home) void loadHome(true)
    }
    who = now
  })
})

export const search = (query: string, filter: Filter) =>
  once(searches, `${filter}:${query.trim().toLowerCase()}`, () => invoke<Shelf[]>('ytm_search', { query, filter: filter || null, hl: hl() }))

/** An album, artist or playlist page; its first song is fetched ahead, as it's the one most often played. */
export const page = (kind: 'album' | 'artist' | 'playlist', id: string) =>
  once(pages, `${kind}:${id}`, () => invoke<Page>(`ytm_${kind}`, { id, hl: hl() }).then((p) => (p.tracks[0] && warm([songTrack(p.tracks[0])]), p)))

/** Plays a song, or the songs of an album, playlist or artist (their top songs). */
export async function playItem(i: Item, shuffle = false) {
  try {
    if (i.kind === 'song') return queue.play([songTrack(i)])
    const p = await page(i.kind, i.id)
    if (!p.tracks.length) return toast('Nothing to play here.')
    await playPage(p, shuffle)
  } catch (e) {
    toast(String(e))
  }
}

/** Plays a page's songs at once, and adds the rest of a long playlist as it arrives. */
export const playPage = (p: Page, shuffle = false) =>
  queue.playGrowing(p.tracks.map(songTrack), restOf(p), shuffle ? Math.floor(Math.random() * p.tracks.length) : 0, shuffle)

/** The songs behind a card, all of them, for Play Next and Play Later. */
export async function itemTracks(i: Item): Promise<Track[]> {
  if (i.kind === 'song') return [songTrack(i)]
  const p = await page(i.kind, i.id)
  return [...p.tracks.map(songTrack), ...(await restOf(p))]
}

/** A song's, album's, playlist's or artist's address on YT Music, to share. */
export function linkOf(i: Pick<Item, 'kind' | 'id'>): string {
  const at = { song: `watch?v=${i.id}`, album: `browse/${i.id}`, artist: `channel/${i.id}`, playlist: `playlist?list=${i.id.replace(/^VL/, '')}` }
  return `https://music.youtube.com/${at[i.kind]}`
}

/** YT Music's radio for a song: songs that follow on from it. */
export async function radioFor(t: Track): Promise<Track[]> {
  const id = videoId(t)
  if (!id) return []
  return (await invoke<Item[]>('ytm_radio', { id, hl: hl() })).map(songTrack)
}

export async function startRadio(t: Track) {
  try {
    const more = await radioFor(t)
    await queue.play([t, ...more.filter((m) => m.id !== t.id)])
  } catch (e) {
    toast(String(e))
  }
}

// Autoplay ∞ keeps going after a YouTube song with YT Music's radio for it
queue.remoteAutoplay = (t) => radioFor(t)
