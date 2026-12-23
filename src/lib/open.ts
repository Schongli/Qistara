import { tx } from './i18n.svelte'
import { open } from '@tauri-apps/plugin-dialog'
import { getCurrentWebview } from '@tauri-apps/api/webview'
import { fileTrack, mediaExtensions, type Track } from './library.svelte'
import { queue } from './queue.svelte'
import { isYouTubeLink } from './videolink'
import { openLink } from './youtube.svelte'

export async function playPaths(paths: string[]) {
  const tracks = (await Promise.all(paths.map(fileTrack))).filter((t): t is Track => !!t)
  if (tracks.length) await queue.play(tracks)
}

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

/** Ctrl+V outside a text field: a copied YouTube link opens. */
export function pasteLink(e: ClipboardEvent) {
  const text = e.clipboardData?.getData('text/plain').trim() ?? ''
  if ((e.target as HTMLElement).closest?.('input, select, textarea') || !isYouTubeLink(text)) return
  e.preventDefault()
  void openLink(text)
}

// files dropped onto the window play right away (folders belong in Settings → Library)
getCurrentWebview().onDragDropEvent((e) => {
  if (e.payload.type === 'drop') playPaths(e.payload.paths)
})
