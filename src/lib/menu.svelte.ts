import { tx } from './i18n.svelte'
import { ask } from '@tauri-apps/plugin-dialog'
import { nav, toast, ui } from './nav.svelte'
import { albumKey, albumArtist, arrangePlaylists, createPlaylist, deletePlaylist, entryOf, lib, type Album, type Playlist, type Track } from './library.svelte'
import { playlistTracks } from './entries.svelte'
import { queue } from './queue.svelte'
import { isPinned, togglePin } from './pins.svelte'
import { downloadSongs, quickDownload } from './downloads.svelte'
import { canTake, openParts, partsOf, takeApart } from './mixer.svelte'
import { itemTracks, linkOf, playItem, songTrack, startRadio, type Item } from './ytmusic.svelte'
import { serverSong } from './lyricsources'
import { cardTracks, openPage, placeOf } from './servers.svelte'
import { isSaved, loveAny, lovedAny, toggleSaved } from './ytsaved.svelte'
import type { Rules } from './smart'
import { exportPlaylist } from './playlistio'
import { linkFor } from './musicvideo.svelte'
import { reveal } from './open'
import { listenTrack, watchTrack } from './youtube.svelte'
import { FILE_MANAGER, SHOWS_VIDEO } from './os'
import { plural } from './format'
import { why } from './why'

const YT = 'ytdl://' // YouTube tracks (youtube.svelte.ts)

/** keys: a shortcut that does the same, shown dimmed on the right. */
export type MenuItem = { label: string; action: () => void; disabled?: boolean; keys?: string } | 'sep'

/** x: its left edge; right: where its right edge goes when there's no room (the pointer, or the button it belongs to). */
export const menu = $state({ open: false, x: 0, right: 0, y: 0, items: [] as MenuItem[] })

/** A right-click's menu opens at the pointer, a button's under the button (also when the keyboard pressed it). */
export function openMenu(e: MouseEvent, items: MenuItem[]) {
  e.preventDefault()
  e.stopPropagation()
  const b = e.type === 'click' ? (e.currentTarget as HTMLElement | null)?.getBoundingClientRect() : null
  Object.assign(menu, { open: true, items, ...(b ? { x: b.left, right: b.right, y: b.bottom + 4 } : { x: e.clientX, right: e.clientX, y: e.clientY }) })
}

/** Ctrl+N and the sidebar's + menu. */
export const newPlaylist = async () => nav.root({ name: 'playlist', id: await createPlaylist(tx('Untitled Playlist')) })

export const shuffle = (tracks: Track[]) => queue.play(tracks, Math.floor(Math.random() * tracks.length), true)

/**
 * The top of every menu that stands for songs: Play, Shuffle, Play Next, Play Later. `from`: the list the songs were
 * picked from, so Play on one row plays on from there (as a double-click does).
 */
export function playItems(tracks: Track[], from?: { list: Track[]; index: number }): MenuItem[] {
  const none = !tracks.length
  return [
    { label: tx('Play'), action: () => (from ? queue.play(from.list, from.index) : queue.play(tracks)), disabled: none },
    ...(tracks.length > 1 ? [{ label: tx('Shuffle'), action: () => shuffle(tracks) }] : []),
    { label: tx('Play Next'), action: () => queue.playNext(tracks), disabled: none },
    { label: tx('Play Later'), action: () => queue.playLater(tracks), disabled: none },
  ]
}

/** Opens the sheet that adds songs to a playlist, or starts one named `name` (AddTo.svelte). */
const playlistItems = (tracks: Track[], name: string): MenuItem[] =>
  tracks.some((t) => entryOf(t) !== null) ? [{ label: tx('Add to Playlist…'), action: () => { ui.addTo = { tracks, name } } }] : []

/** Drops separators at either end or next to each other, so optional groups can be left out freely. */
function tidy(items: MenuItem[]): MenuItem[] {
  return items.filter((it, i, a) => it !== 'sep' || (i > 0 && i < a.length - 1 && a[i - 1] !== 'sep'))
}

/**
 * album: the menu is for a whole album, which can be pinned to the sidebar. from: the list the row is in (Play goes on
 * from it). play: other first items (Up Next rows jump instead).
 */
export function trackMenu(tracks: Track[], { album, from, play }: { album?: Album; from?: { list: Track[]; index: number }; play?: MenuItem[] } = {}): MenuItem[] {
  const t = tracks[0]
  const one = tracks.length === 1
  const local = one && t.id > 0 && t.kind === 'audio'
  const video = one && SHOWS_VIDEO // os.ts: no video in the window on macOS and Linux yet
  const yt = tracks.filter((x) => x.path.startsWith(YT))
  const editable = tracks.filter((x) => x.id > 0 && x.kind === 'audio')
  const theirs = tracks.filter((x) => serverSong(x.path))
  const on = one ? serverSong(t.path)?.server : undefined
  const place = on ? placeOf(t) : undefined
  const whole = tracks.filter(canTake)
  const parts = one ? partsOf(t) : undefined
  return tidy([
    ...(play ?? playItems(tracks, from)),
    'sep',
    ...(one && yt.length ? [{ label: tx('Start Radio'), action: () => startRadio(t) }] : []),
    // a YouTube song with or without its picture; a local song with a music video of its own
    ...(video && yt.length ? [t.kind === 'video'
      ? { label: tx('Listen Without Video'), action: () => playVersion(t, listenTrack(t)) }
      : { label: tx('Watch Video'), action: () => playVersion(t, watchTrack(t)), keys: queue.current === t ? 'Ctrl+Shift+V' : undefined }] : []),
    ...(local && video ? [{ label: linkFor(t) ? tx('Music Video…') : tx('Add Music Video…'), action: () => (ui.musicVideo = t) }] : []),
    ...(parts ? [{ label: tx('Open in the Mixer'), action: () => openParts(parts) }] : []),
    ...(whole.length ? [{ label: whole.length > 1 ? tx('Separate {0} Songs', whole.length) : tx('Separate Vocals and Instruments'), action: () => void takeApart(whole) }] : []),
    ...(album ? [{ label: isPinned(album.key) ? tx('Unpin from Sidebar') : tx('Pin to Sidebar'), action: () => togglePin({ key: album.key, title: album.title, art: album.art }) }] : []),
    ...(album ? [{ label: tx('Go to Artist'), action: () => nav.go({ name: 'artists', artist: album.artist }) }] : []),
    ...(on && place?.album ? [{ label: tx('Go to Album'), action: () => openPage(on, 'album', place.album!) }] : []),
    ...(on && place?.artist ? [{ label: tx('Go to Artist'), action: () => openPage(on, 'artist', place.artist!) }] : []),
    ...(local ? [{ label: tx('Go to Album'), action: () => nav.go({ name: 'album', key: albumKey(t) }) }, { label: tx('Go to Artist'), action: () => nav.go({ name: 'artists', artist: albumArtist(t) }) }] : []),
    'sep',
    ...playlistItems(tracks, album?.title ?? (one ? t.album || t.title : tracks.every((x) => x.album && x.album === t.album) ? t.album : tx('New Playlist'))),
    'sep',
    ...(one && (t.id > 0 || on) ? [{ label: lovedAny(t) ? tx('Unlove') : tx('Love'), action: () => loveAny(t) }] : []),
    ...(editable.length ? [{ label: editable.length > 1 ? (album ? tx('Get Info for Album…') : tx('Get Info for {0}…', plural(editable.length, 'Song'))) : tx('Get Info…'), action: () => (ui.tagEditor = editable) }] : []),
    ...(local ? [{ label: tx("Qur'an: Choose Surah…"), action: () => (ui.quranPick = t) }] : []),
    ...(one && !t.path.includes('://') ? [{ label: tx('Show in {0}', FILE_MANAGER), action: () => reveal(t.path) }] : []),
    'sep',
    ...(one && yt.length ? [
      { label: isSaved(t) ? tx('Remove from Saved Songs') : tx('Save'), action: () => toggleSaved(t) },
      { label: tx('Copy Link'), action: () => copyLink(t.path.slice(YT.length)) },
    ] : []),
    ...(theirs.length ? [{ label: theirs.length > 1 ? tx('Download {0} Songs', theirs.length) : tx('Download'), action: () => downloadSongs(theirs) }] : []),
    ...(yt.length ? [{ label: yt.length > 1 ? tx('Download {0} Songs', yt.length) : tx('Download'), action: () => quickDownload(yt.map((x) => x.path.slice(YT.length))) }] : []),
  ])
}

const copyLink = (url: string) => navigator.clipboard.writeText(url).then(() => toast(tx('Link copied.')), () => toast(tx('Couldn’t copy the link.')))

/** Plays the other version of a song: in place when it's the one playing, else on its own. */
function playVersion(t: Track, other: Track | null) {
  if (!other) return
  if (queue.current === t) void queue.swap(other)
  else void queue.play([other])
}

export function playlistMenu(p: Playlist): MenuItem[] {
  const tracks = playlistTracks(p)
  return tidy([
    ...playItems(tracks),
    'sep',
    { label: tx('Open'), action: () => nav.root({ name: 'playlist', id: p.id }) },
    { label: tx('Rename…'), action: () => { nav.root({ name: 'playlist', id: p.id }); ui.rename = p.id } },
    ...(p.rules ? [{ label: tx('Edit Rules…'), action: () => (ui.editor = { id: p.id, name: p.name, rules: JSON.parse(p.rules!) as Rules }) }] : []),
    { label: tx('Move to Folder…'), action: () => (ui.toFolder = p.id) },
    { label: tx('Export as M3U8…'), action: () => exportPlaylist(p.name, tracks), disabled: !tracks.length },
    'sep',
    { label: tx('Delete Playlist…'), action: () => removePlaylist(p) },
  ])
}

/** Moves playlists to another folder ('' = out of folders). */
const refolder = (from: (p: Playlist) => boolean, folder: string) => arrangePlaylists(lib.playlists.map((p) => (from(p) ? { ...p, folder } : p)))
export const toFolder = (id: number, folder: string) => refolder((p) => p.id === id, folder)

export function folderMenu(folder: string): MenuItem[] {
  const tracks = lib.playlists.filter((p) => p.folder === folder).flatMap(playlistTracks)
  return [
    ...playItems(tracks),
    'sep',
    { label: tx('Remove Folder'), action: () => refolder((p) => p.folder === folder, '') },
  ]
}

/** Deletes a playlist once you say so. */
export async function removePlaylist(p: Playlist) {
  if (!(await ask(tx('Delete “{0}”? Its songs stay in your library.', p.name), { title: tx('Delete Playlist'), kind: 'warning', okLabel: tx('Delete'), cancelLabel: tx('Cancel') }))) return
  await deletePlaylist(p.id)
  if (nav.route.name === 'playlist' && nav.route.id === p.id) nav.root({ name: 'albums' })
}

/** For a group of songs with a page of their own: an artist, a composer, a genre. */
export const groupMenu = (tracks: Track[], open: () => void, name: string): MenuItem[] =>
  tidy([...playItems(tracks), 'sep', { label: tx('Open'), action: open }, 'sep', ...playlistItems(tracks, name)])

/** A card on one of your servers: an album, artist or playlist. */
export function serverMenu(server: string, i: Item): MenuItem[] {
  const withSongs = (then: (t: Track[]) => unknown) => () => cardTracks(server, i).then(then).catch((e) => toast(why(e)))
  return [
    { label: tx('Play'), action: withSongs((t) => queue.play(t)) },
    { label: tx('Shuffle'), action: withSongs(shuffle) },
    { label: tx('Play Next'), action: withSongs((t) => queue.playNext(t)) },
    { label: tx('Play Later'), action: withSongs((t) => queue.playLater(t)) },
    'sep',
    { label: tx('Open'), action: () => openPage(server, i.kind as 'album', i.id) },
    ...(i.artists[0]?.id ? [{ label: tx('Go to Artist'), action: () => openPage(server, 'artist', i.artists[0].id!) }] : []),
    { label: tx('Add to Playlist…'), action: withSongs((tracks) => (ui.addTo = { tracks, name: i.title })) },
    { label: tx('Download'), action: withSongs(downloadSongs) },
  ]
}

/** A YT Music card: a song, album, playlist or artist. */
export function ytmMenu(i: Item, open: (i: Item) => void): MenuItem[] {
  if (i.kind === 'song') return trackMenu([songTrack(i)])
  const withSongs = (then: (t: Track[]) => unknown) => () => itemTracks(i).then(then).catch((e) => toast(why(e)))
  return [
    { label: i.kind === 'artist' ? tx('Play Top Songs') : tx('Play'), action: () => playItem(i) },
    { label: tx('Shuffle'), action: () => playItem(i, true) },
    { label: tx('Play Next'), action: withSongs((t) => queue.playNext(t)) },
    { label: tx('Play Later'), action: withSongs((t) => queue.playLater(t)) },
    'sep',
    { label: tx('Open'), action: () => open(i) },
    { label: tx('Copy Link'), action: () => copyLink(linkOf(i)) },
  ]
}
