import type { Rules } from './smart'
import type { Track } from './library.svelte'
import type { Restore, Snap } from './scrollmemo'

export type Route =
  | { name: 'home' }
  | { name: 'recent' }
  | { name: 'albums' }
  | { name: 'songs' }
  | { name: 'artists'; artist?: string }
  | { name: 'genres'; genre?: string }
  | { name: 'videos' }
  | { name: 'album'; key: string }
  | { name: 'search' }
  | { name: 'settings'; tab?: string }
  | { name: 'playlist'; id: number }
  | { name: 'loved' }
  | { name: 'recentPlayed' }
  | { name: 'top' }
  | { name: 'eq' }
  | { name: 'radio' }
  | { name: 'composers'; composer?: string }
  | { name: 'duplicates' }
  | { name: 'spotify' }
  | { name: 'vocabulary' }
  | { name: 'downloads' }
  | { name: 'youtube' }
  | { name: 'ytm' }
  | { name: 'ytmAlbum'; id: string }
  | { name: 'ytmArtist'; id: string }
  | { name: 'ytmPlaylist'; id: string }
  | { name: 'providers' }
  | { name: 'server'; id: string; tab?: string }
  | { name: 'serverPage'; server: string; kind: 'album' | 'artist' | 'playlist'; id: string }
  | { name: 'apple' }
  | { name: 'tidal' }

interface Entry { route: Route; snap?: Snap }

class Nav {
  route = $state<Route>({ name: 'home' })
  query = $state('')
  #back: Entry[] = []
  #forward: Entry[] = []
  canBack = $state(false)
  canForward = $state(false)
  /** Set by App: the scroll positions of the page about to be left, so Back can return to them. */
  capture: () => Snap | undefined = () => undefined
  /** What the page now showing should do with its scroll position (read by App after each change). */
  restore: Restore = 'top'

  #set(r: Route, restore: Restore) {
    this.restore = restore
    this.route = r
    this.canBack = this.#back.length > 0
    this.canForward = this.#forward.length > 0
  }
  go(r: Route) {
    this.#back.push({ route: this.route, snap: this.capture() })
    this.#forward = []
    this.#set(r, 'top')
  }
  /** Sidebar destinations reset history. */
  root(r: Route) {
    this.#back = []
    this.#forward = []
    this.#set(r, 'top')
  }
  /** The same page with a different selection (the artist picked in Artists): no history, no scrolling. */
  replace(r: Route) {
    this.#set(r, 'keep')
  }
  back() {
    const e = this.#back.pop()
    if (!e) return
    this.#forward.push({ route: this.route, snap: this.capture() })
    this.#set(e.route, e.snap ?? 'top')
  }
  forward() {
    const e = this.#forward.pop()
    if (!e) return
    this.#back.push({ route: this.route, snap: this.capture() })
    this.#set(e.route, e.snap ?? 'top')
  }
}

export const nav = new Nav()


/** The button on a toast: "Undo", "Start Over". */
export interface ToastAction { label: string; run: () => unknown }

export const ui = $state({
  nowPlaying: false,
  mini: false, // MiniPlayer: the same window, shrunk and kept on top
  // Now Playing's side pane
  queue: false,
  lyrics: false,
  mixer: false,
  // the docked pane beside the library
  panel: '' as '' | 'lyrics' | 'queue' | 'session' | 'mixer',
  drawer: false, // the sidebar slid in over a phone-width window
  // bumped to focus the search field (Ctrl+F, the sidebar's Search); Ctrl+F in Settings searches settings
  search: 0,
  settingsSearch: 0,
  // smart playlist editor: id undefined = creating a new one
  editor: null as null | { id?: number; name: string; rules?: Rules },
  tagEditor: null as null | Track[],
  // "Add to Playlist…" for these songs; name: what a new playlist of them would be called
  addTo: null as null | { tracks: Track[]; name: string },
  // "Move to Folder…" for this playlist
  toFolder: null as null | number,
  // "Import from a Link…" (ImportLink), with the link it starts with
  importLink: null as null | string,
  // "Rename…" for this one: its page shows a field for the name
  rename: null as null | number,
  // what the page is about, for the bar once its header has scrolled away (PageHead)
  headline: null as null | { title: string; play: null | (() => unknown) },
  // the page has scrolled: a little (the bar needs a ground of its own), past its header
  scrolled: false,
  past: false,
  // a cover seen full size (CoverView)
  cover: null as null | { art: string | null; path: string; title: string },
  // "Qur'an: Choose Surah…" for this track
  quranPick: null as null | Track,
  // Quick Search (Ctrl+K)
  quick: false,
  // the Keyboard Shortcuts sheet (Ctrl+/)
  shortcuts: false,
  // "Music Video…" for this song (MusicVideoSheet)
  musicVideo: null as null | Track,
  toast: null as null | { text: string; action?: ToastAction },
})

let toastTimer: ReturnType<typeof setTimeout>
/** A short message at the bottom of the window (import results and the like), with a button when it can be undone. */
export function toast(text: string, action?: ToastAction) {
  ui.toast = { text, action }
  clearTimeout(toastTimer)
  toastTimer = setTimeout(() => (ui.toast = null), action ? 7000 : 4000)
}
