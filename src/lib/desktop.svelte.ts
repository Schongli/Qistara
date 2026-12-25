// Qistara beyond its window (desktop.rs): files and invites opened from outside, and the tray icon that keeps the music
// playing once the window is closed.
import { tx } from './i18n.svelte'
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { exitMini } from './mini'
import { toast, ui } from './nav.svelte'
import { playPaths } from './open'
import { OS } from './os'
import { session } from './session.svelte'
import { settings, settingsLoaded } from './settings.svelte'

/** Whether closing the window can leave Qistara in the tray. */
export const TRAY = OS === 'windows' || OS === 'macos'

/** Plays the files, and shows the invite, that Qistara was opened with. An invite is only filled in: joining is yours
 *  to choose, since any web page can hold a link like it. Called once the last queue is back, then as more come. */
export async function takeOpened() {
  const all = await invoke<string[]>('opened').catch(() => [] as string[])
  const invite = all.findLast((a) => a.startsWith('qistara://'))
  const files = all.filter((a) => !a.startsWith('qistara://'))
  if (invite) {
    if (ui.mini) await exitMini()
    ui.nowPlaying = false
    session.invited = invite
    ui.panel = 'session'
    if (session.role) toast(tx('Leave this session first to join another one.'))
  }
  if (files.length) await playPaths(files)
}
listen('opened', takeOpened)

if (TRAY) {
  settingsLoaded.then(() =>
    $effect.root(() => {
      $effect(() => {
        const labels = settings.closeToTray ? { play: tx('Play / Pause'), next: tx('Next'), previous: tx('Previous'), show: tx('Show Qistara'), quit: tx('Quit Qistara') } : null
        invoke('tray_set', { labels }).catch((e) => toast(tx('Couldn’t add the tray icon: {0}', e)))
      })
    }),
  )
}
