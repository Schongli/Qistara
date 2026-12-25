// Your own music servers (servers.rs): Navidrome and whatever else speaks Subsonic, and Jellyfin. You sign in with a name
// and password, or on Jellyfin with a Quick Connect code; what signs you in stays in Rust. A song is a track whose path is
// server://<server>/<song>, the same one every time it turns up, so playlists, history and the queue keep it.
import { tx } from './i18n.svelte'
import { invoke } from '@tauri-apps/api/core'
import { SvelteMap } from 'svelte/reactivity'
import { plural } from './format'
import { serverSong } from './lyricsources'
import { albumKey, type Track } from './library.svelte'
import { nav, toast, type Route } from './nav.svelte'
import { queue, type Kept } from './queue.svelte'
import { remoteTrack } from './radio.svelte'
import { whenPlayed } from './stats.svelte'
import type { Item } from './ytmusic.svelte'
import { why } from './why'

/** ready: signed in. kept: its sign-in will still be there next time (a Linux desktop without a keyring can't keep it) */
export interface Server { id: string; kind: 'subsonic' | 'jellyfin'; address: string; user: string; name: string; ready: boolean; kept?: boolean }
interface Song {
  id: string; title: string; artist: string; artistId: string | null; album: string; albumId: string | null; track: number | null; disc: number | null
  duration: number; year: number | null; genre: string; codec: string; lossless: boolean; bitrate: number | null; sampleRate: number | null
  bitDepth: number | null; channels: number | null; cover: string | null; loved: boolean
}
interface Card { kind: 'album' | 'artist' | 'playlist'; id: string; title: string; by: string; byId: string | null; year: number | null; count: number | null; cover: string | null; loved: boolean }
interface Reply { about: Card | null; songs: Song[]; cards: Card[]; more: boolean }
/** A page of a server's: what it's about, its songs, and cards of albums, artists or playlists. */
export interface Page { about: Item | null; tracks: Track[]; items: Item[]; more: boolean }
export type Sort = 'newest' | 'name' | 'played' | 'recent' | 'loved'
export type Ask =
  | { call: 'albums'; sort: Sort; offset: number }
  | { call: 'artists' | 'playlists' | 'loved' | 'random' }
  | { call: 'album' | 'artist' | 'playlist' | 'like'; id: string }
  | { call: 'search'; query: string }

export const servers = $state({ list: [] as Server[], loaded: false })
export async function reload() {
  try {
    const list = await invoke<Server[]>('server_list')
    servers.list = list
  } catch (e) {
    console.warn('servers:', e)
  }
  servers.loaded = true
}
void reload()

export const serverOf = (id: string) => servers.list.find((s) => s.id === id)
export const serverName = (s: Server) => s.name || s.address.replace(/^https?:\/\//, '')

/** What's known of each server song this run; one track per path, so the playing mark and the queue recognise it. */
const tracks = new Map<string, Track>()
function trackOf(t: Partial<Track> & { path: string; title: string }): Track {
  const known = tracks.get(t.path)
  // a song brought back from the database learns the rest once its server lists it
  if (known) return t.sampleRate && !known.sampleRate ? Object.assign(known, { ...t, id: known.id }) : known
  const made = remoteTrack({ codec: tx('Server'), ...t })
  tracks.set(t.path, made)
  return made
}
/** A server song kept in the database or the saved queue, as a track again. */
export const serverTrack = (k: Kept): Track | null => (serverSong(k.path) ? trackOf({ ...k, kind: 'audio' }) : null)

const songTrack = (server: string, s: Song): Track => {
  const path = `server://${server}/${s.id}`
  if (!loves.has(path) || loves.get(path) !== s.loved) loves.set(path, s.loved)
  const { cover, id: _, artistId, albumId, ...rest } = s
  places.set(path, { album: albumId, artist: artistId })
  return trackOf({ ...rest, path, albumArtist: s.artist, art: cover && `server:${server}/${cover}` })
}
const card = (server: string, c: Card): Item => ({
  kind: c.kind, id: c.id, title: c.title, artists: c.by ? [{ name: c.by, id: c.byId }] : [], album: null, duration: null, thumb: c.cover && `server:${server}/${c.cover}`,
  subtitle: c.kind === 'album' ? [c.by, c.year].filter(Boolean).join(' · ') : c.count ? plural(c.count, c.kind === 'artist' ? 'album' : 'song') : '',
})

/** What pages showed in the last few minutes, so going back to one is instant. */
const pages = new Map<string, { at: number; page: Promise<Page> }>()
const FRESH = 5 * 60_000
export function ask(server: string, what: Ask): Promise<Page> {
  const key = `${server} ${JSON.stringify(what)}`
  const known = pages.get(key)
  if (known && Date.now() - known.at < FRESH) return known.page
  const page = invoke<Reply>('server_call', { id: server, call: what }).then((r) => ({
    about: r.about && card(server, r.about), tracks: r.songs.map((s) => songTrack(server, s)), items: r.cards.map((c) => card(server, c)), more: r.more,
  }))
  if (what.call !== 'random' && what.call !== 'like') {
    pages.set(key, { at: Date.now(), page })
    page.catch(() => pages.delete(key))
  }
  return page
}
/** Asks again for everything from now on (the reload button, a change on the server). */
export const forgetPages = () => pages.clear()

/** Where a song is on its server, as far as pages have shown it. */
const places = new Map<string, { album: string | null; artist: string | null }>()
export const placeOf = (t: Track) => places.get(t.path)
/** Where a song's album is: in the library, on its server, or nowhere Qistara knows. */
export function albumRoute(t: Track): Route | null {
  if (t.id > 0) return { name: 'album', key: albumKey(t) }
  const s = serverSong(t.path)
  if (!s || !t.album) return null
  const id = placeOf(t)?.album
  return id ? { name: 'serverPage', server: s.server, kind: 'album', id } : { name: 'server', id: s.server, tab: `?${t.album}` }
}
export const openPage = (server: string, kind: 'album' | 'artist' | 'playlist', id: string) => nav.go({ name: 'serverPage', server, kind, id })

/** The songs behind a card: an artist's are those of all their albums. */
export async function cardTracks(server: string, i: Item): Promise<Track[]> {
  const p = await ask(server, { call: i.kind as 'album', id: i.id })
  if (i.kind !== 'artist') return p.tracks
  const albums = await Promise.all(p.items.map((a) => ask(server, { call: 'album', id: a.id })))
  return albums.flatMap((a) => a.tracks)
}

// ---- love and plays, which the server keeps ----

const loves = new SvelteMap<string, boolean>()
export const isLoved = (t: Track) => loves.get(t.path) ?? false
export async function toggleLove(t: Track) {
  const on = !isLoved(t)
  loves.set(t.path, on)
  await invoke('server_love', { path: t.path, on }).then(forgetPages, (e) => {
    loves.set(t.path, !on)
    toast(why(e))
  })
}
whenPlayed((t) => {
  if (serverSong(t.path)) invoke('server_heard', { path: t.path }).catch((e) => console.warn('server play count:', e))
})

// Autoplay ∞ goes on after a server song with songs like it from the same server
queue.serverAutoplay = async (t) => {
  const s = serverSong(t.path)
  return s ? (await ask(s.server, { call: 'like', id: s.id })).tracks : []
}

// ---- signing in and out ----

export interface Found { kind: Server['kind']; address: string; name: string }
export const find = (address: string) => invoke<Found>('server_find', { address })

async function joined(made: Promise<Server>): Promise<Server> {
  const s = await made
  forgetPages()
  await reload()
  return s
}
/** `again`: the server this signs in to anew (its address or password changed). */
export const connect = (address: string, user: string, password: string, again?: string) => joined(invoke<Server>('server_connect', { address, user, password, again }))
export const quickCode = (address: string) => invoke<string>('server_quick_begin', { address })
/** Asks every few seconds whether the Quick Connect code was typed in; `on` says whether anyone still waits. */
export async function quickDone(on: () => boolean): Promise<Server | null> {
  while (on()) {
    await new Promise((r) => setTimeout(r, 2500))
    if (!on()) return null
    const s = await invoke<Server | null>('server_quick_check')
    if (s) return joined(Promise.resolve(s))
  }
  return null
}
export const rename = (id: string, name: string) => invoke('server_rename', { id, name }).then(reload)
export const forget = (id: string) => invoke('server_forget', { id }).then(reload, (e) => toast(why(e)))
