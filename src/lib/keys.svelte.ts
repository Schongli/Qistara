// What each keyboard shortcut does, by its keys in shortcuts.ts. App.svelte dispatches them (through your own choice of
// keys, settings.keys) and Quick Search lists them as actions.
import { tx } from './i18n.svelte'
import { enterMini, exitMini } from './mini'
import { newPlaylist } from './menu.svelte'
import { karaoke } from './mixer.svelte'
import { toggleVideo } from './musicvideo.svelte'
import { nav, ui } from './nav.svelte'
import { openFiles } from './open'
import { OS } from './os'
import { mpv, seek, SHOWS_VIDEO, togglePause } from './player.svelte'
import { queue } from './queue.svelte'
import { setVolume, settings, volume } from './settings.svelte'
import { display, keysOf } from './shortcuts'
import { loveAny } from './ytsaved.svelte'

/** Whether the window shows a video now. A stream (YouTube) may list video tracks it isn't playing: only a selected
 *  one counts. */
export const showingVideo = () =>
  SHOWS_VIDEO && !mpv.idle && !!queue.current && (queue.current.kind === 'video' || mpv.tracks.some((x) => x.type === 'video' && !x.image && x.selected))

const panel = (p: 'lyrics' | 'queue' | 'mixer') => (ui.panel = ui.panel === p ? '' : p)

/** `any`: also while typing in a field. A handler returning false leaves the key alone (VideoView handles the arrows,
 *  Shift+arrows and Ctrl+S while a video plays). */
export const KEYS: Record<string, { any?: boolean; run: () => unknown }> = {
  'Ctrl+K': { any: true, run: () => (ui.mini ? false : (ui.quick = !ui.quick)) },
  'Ctrl+F': { any: true, run: () => (nav.route.name === 'settings' ? ui.settingsSearch++ : ui.search++) },
  'Ctrl+O': { any: true, run: openFiles },
  'Ctrl+N': { any: true, run: newPlaylist },
  'Ctrl+,': { any: true, run: () => nav.root({ name: 'settings' }) },
  'Ctrl+/': { any: true, run: () => (ui.shortcuts = !ui.shortcuts) },
  'Ctrl+B': { any: true, run: () => (settings.rail = !settings.rail) },
  'Ctrl+Shift+M': { any: true, run: () => (ui.mini ? exitMini() : enterMini()) },
  'Ctrl+I': { any: true, run: () => (queue.current && queue.current.id > 0 && !showingVideo() ? (ui.tagEditor = [queue.current]) : false) },
  '?': { run: () => (ui.shortcuts = true) },
  Space: { run: () => queue.current && togglePause() },
  'Ctrl+Right': { run: () => queue.next() },
  'Ctrl+Left': { run: () => queue.prev() },
  'Shift+Right': { run: () => (showingVideo() || !queue.current ? false : seek(mpv.time + 5)) },
  'Shift+Left': { run: () => (showingVideo() || !queue.current ? false : seek(Math.max(0, mpv.time - 5))) },
  'Ctrl+Up': { run: () => setVolume(Math.min(100, volume() + 5)) },
  'Ctrl+Down': { run: () => setVolume(Math.max(0, volume() - 5)) },
  'Ctrl+S': { run: () => (showingVideo() ? false : queue.toggleShuffle()) },
  'Ctrl+R': { run: () => queue.cycleRepeat() },
  'Ctrl+L': { run: () => (queue.current ? loveAny(queue.current) : false) },
  'Ctrl+Shift+L': { run: () => panel('lyrics') },
  'Ctrl+Shift+Q': { run: () => panel('queue') },
  'Ctrl+Shift+X': { run: () => panel('mixer') },
  'Ctrl+Shift+K': { run: karaoke },
  'Ctrl+Shift+V': { run: () => toggleVideo() },
  Esc: {
    run: () => {
      if (ui.addTo) ui.addTo = null
      else if (ui.musicVideo) ui.musicVideo = null
      else if (ui.shortcuts) ui.shortcuts = false
      else if (ui.nowPlaying) ui.nowPlaying = false
      else ui.panel = ''
    },
  },
  'Alt+Left': { run: () => nav.back() },
  'Alt+Right': { run: () => nav.forward() },
}

/** The keys a shortcut has now, as this OS writes them ('' = none), for menus and Quick Search. */
export const shown = (keys: string) => display(keysOf(keys, settings.keys), OS === 'macos')
/** The same after a button's name: "Lyrics (Ctrl+Shift+L)". */
export const withKeys = (label: string, keys: string) => (shown(keys) ? `${tx(label)} (${shown(keys)})` : tx(label))
