import { tx } from './i18n.svelte'
import { invoke } from '@tauri-apps/api/core'
import { open } from '@tauri-apps/plugin-dialog'
import { getCurrentWebview } from '@tauri-apps/api/webview'
import { addFolder, fileTrack, lib, mediaExtensions, type Track } from './library.svelte'
import { isMusicLink } from './links.svelte'
import { toast, ui } from './nav.svelte'
import { isUnder } from './paths'
import { queue } from './queue.svelte'
import { isYouTubeLink } from './videolink'
import { openLink } from './youtube.svelte'
import { why } from './why'

const NOTHING = () => tx('There’s nothing here Qistara can play, or it isn’t there any more.')
export async function playPaths(paths: string[]) {
  const tracks = (await Promise.all(paths.map(fileTrack))).filter((t): t is Track => !!t)
  if (tracks.length) await queue.play(tracks)
  else toast(NOTHING())
}

/** Shows a file in Explorer or Finder, or opens a folder. When it was moved or deleted its nearest folder opens. */
export const reveal = (path: string) =>
  invoke<boolean>('show_in_folder', { path }).then((there) => there || toast(tx('That isn’t there any more: this is the nearest folder.')), (e) => toast(why(e)))

/** VLC-style "Open File": anything mpv can play, from anywhere on disk. */
export async function openFiles() {
  const { audio, video } = await mediaExtensions()
  const f = await open({
    multiple: true,
    title: tx('Open media'),
    filters: [{ name: tx('Audio and video'), extensions: [...audio, ...video] }, { name: tx('All files'), extensions: ['*'] }],
  })
  if (f) await playPaths(Array.isArray(f) ? f : [f])
}

/** A link Qistara can do something with: YouTube's opens, another service's playlist can be imported. */
export const knowsLink = (text: string) => isYouTubeLink(text) || isMusicLink(text)
export const followLink = (text: string) => (isYouTubeLink(text) ? openLink(text.trim()) : (ui.importLink = text.trim()))

/** Ctrl+V outside a text field: a copied link does the same. */
export function pasteLink(e: ClipboardEvent) {
  const text = e.clipboardData?.getData('text/plain').trim() ?? ''
  if ((e.target as HTMLElement).closest?.('input, select, textarea') || !knowsLink(text)) return
  e.preventDefault()
  void followLink(text)
}

// Files dropped onto the window play right away, or wait their turn when they're dropped on Up Next. A folder joins the
// library, unless it's part of it already: then it plays.
getCurrentWebview().onDragDropEvent((e) => {
  if (e.payload.type !== 'drop') return
  const { x, y } = e.payload.position
  const later = !!document.elementFromPoint(x / devicePixelRatio, y / devicePixelRatio)?.closest('[data-drop-files]')
  void dropped(e.payload.paths, later).catch((e) => toast(why(e)))
})
async function dropped(paths: string[], later: boolean) {
  const folders = await invoke<string[]>('only_folders', { paths })
  const mine = folders.flatMap((f) => lib.tracks.filter((t) => isUnder(t.path, f)))
  const fresh = folders.filter((f) => !lib.folders.some((l) => isUnder(f, l)))
  for (const f of fresh) await addFolder(f)
  if (fresh.length) toast(tx('Added {0} to your library.', fresh.map((f) => f.split(/[\\/]/).pop()).join(', ')))
  const files = paths.filter((p) => !folders.includes(p))
  if (!files.length && !mine.length) return
  const tracks = [...mine, ...(await Promise.all(files.map(fileTrack))).filter((t): t is Track => !!t)]
  if (!tracks.length) return toast(NOTHING())
  await (later ? queue.playLater(tracks) : queue.play(tracks))
}
