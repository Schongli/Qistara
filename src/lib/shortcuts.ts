// Keyboard shortcuts: one table for App's key handler, the Keyboard Shortcuts sheet (Ctrl+/) and the user guide.
// Keys are written the Windows way ("Ctrl+Shift+L"); on macOS Ctrl shows, and is pressed, as ⌘.

export type Group = 'Playback' | 'Library' | 'Window' | 'Video'
/** video: only where video shows in the window (os.ts SHOWS_VIDEO), like the whole Video group. fixed: its keys can't
 *  be changed (nor can the Video group's, which VideoView handles). */
export interface Shortcut { keys: string; label: string; group: Group; video?: true; fixed?: true }

export const SHORTCUTS: Shortcut[] = [
  { keys: 'Space', label: 'Play / pause', group: 'Playback' },
  { keys: 'Ctrl+Right', label: 'Next song', group: 'Playback' },
  { keys: 'Ctrl+Left', label: 'Previous song', group: 'Playback' },
  { keys: 'Shift+Right', label: 'Forward 5 seconds', group: 'Playback' },
  { keys: 'Shift+Left', label: 'Back 5 seconds', group: 'Playback' },
  { keys: 'Ctrl+Up', label: 'Volume up', group: 'Playback' },
  { keys: 'Ctrl+Down', label: 'Volume down', group: 'Playback' },
  { keys: 'Ctrl+S', label: 'Shuffle on / off', group: 'Playback' },
  { keys: 'Ctrl+R', label: 'Repeat: off, all, one', group: 'Playback' },
  { keys: 'Ctrl+L', label: 'Love the playing song (YouTube: save it)', group: 'Playback' },
  { keys: 'Ctrl+Shift+V', label: 'Show the playing song’s video', group: 'Playback', video: true },
  { keys: 'Ctrl+Shift+K', label: 'Karaoke: the vocals off / on', group: 'Playback' },
  { keys: 'Ctrl+K', label: 'Quick Search: songs, pages and actions', group: 'Library' },
  { keys: 'Ctrl+F', label: 'Search (in Settings: search settings)', group: 'Library' },
  { keys: 'Ctrl+N', label: 'New playlist', group: 'Library' },
  { keys: 'Ctrl+O', label: 'Open files', group: 'Library' },
  { keys: 'Ctrl+V', label: 'Open a copied link (YouTube, or a playlist elsewhere)', group: 'Library', fixed: true },
  { keys: 'Ctrl+I', label: 'Get Info for the playing song', group: 'Library' },
  { keys: 'Alt+Left', label: 'Back', group: 'Window' },
  { keys: 'Alt+Right', label: 'Forward', group: 'Window' },
  { keys: 'Ctrl+Shift+L', label: 'Lyrics pane', group: 'Window' },
  { keys: 'Ctrl+Shift+Q', label: 'Up Next pane', group: 'Window' },
  { keys: 'Ctrl+Shift+X', label: 'Mixer pane', group: 'Window' },
  { keys: 'Ctrl+B', label: 'Fold the sidebar to icons', group: 'Window' },
  { keys: 'Ctrl+Shift+M', label: 'MiniPlayer', group: 'Window' },
  { keys: 'Ctrl+,', label: 'Settings', group: 'Window' },
  { keys: 'Ctrl+/', label: 'Keyboard shortcuts', group: 'Window' },
  { keys: 'Esc', label: 'Close Now Playing, a sheet or the side pane', group: 'Window', fixed: true },
  // handled by VideoView while a video plays
  { keys: 'Left', label: 'Back 5 s (Shift: 30 s)', group: 'Video' },
  { keys: 'Right', label: 'Forward 5 s (Shift: 30 s)', group: 'Video' },
  { keys: 'Up', label: 'Volume up', group: 'Video' },
  { keys: 'Down', label: 'Volume down', group: 'Video' },
  { keys: 'F', label: 'Full screen (F11 too)', group: 'Video' },
  { keys: 'M', label: 'Mute', group: 'Video' },
  { keys: 'V', label: 'Next subtitle', group: 'Video' },
  { keys: 'B', label: 'Next audio track', group: 'Video' },
  { keys: '[', label: 'Slower', group: 'Video' },
  { keys: ']', label: 'Faster', group: 'Video' },
  { keys: '=', label: 'Normal speed', group: 'Video' },
  { keys: ',', label: 'One frame back', group: 'Video' },
  { keys: '.', label: 'One frame forward', group: 'Video' },
  { keys: 'L', label: 'A-B loop', group: 'Video' },
  { keys: 'I', label: 'File info', group: 'Video' },
  { keys: 'Ctrl+S', label: 'Screenshot', group: 'Video' },
]

/** The shortcuts that do something here: without video in the window, none of the video ones. */
export const shortcutsFor = (video: boolean) => (video ? SHORTCUTS : SHORTCUTS.filter((s) => s.group !== 'Video' && !s.video))

const NAMES: Record<string, string> = { ' ': 'Space', ArrowUp: 'Up', ArrowDown: 'Down', ArrowLeft: 'Left', ArrowRight: 'Right', Escape: 'Esc' }

type Keyish = Pick<KeyboardEvent, 'key' | 'ctrlKey' | 'metaKey' | 'shiftKey' | 'altKey'>

/**
 * The combination a key press makes, in the table's spelling: "Ctrl+Shift+L", "Shift+Right", "?". ⌘ counts as Ctrl
 * (macOS). Shift is left out for keys that need it to be typed at all (?), so "?" stays "?".
 */
export function combo(e: Keyish): string {
  const key = NAMES[e.key] ?? (e.key.length === 1 ? e.key.toUpperCase() : e.key)
  const typedWithShift = e.key.length === 1 && !/[a-z]/i.test(e.key) && e.shiftKey
  return [e.ctrlKey || e.metaKey ? 'Ctrl' : '', e.altKey ? 'Alt' : '', e.shiftKey && !typedWithShift ? 'Shift' : '', key].filter(Boolean).join('+')
}

/** Your own keys: a shortcut's keys in the table → the ones you chose ('' = none). */
export type OwnKeys = Record<string, string>
export const keysOf = (keys: string, own: OwnKeys) => own[keys] ?? keys

/** The shortcut (by its keys in the table) a key press stands for, or '' when it was given other keys. */
export const shortcutFor = (pressed: string, own: OwnKeys) => Object.keys(own).find((k) => own[k] === pressed) ?? (pressed in own ? '' : pressed)

/** Gives a shortcut new keys. Another shortcut that had them loses them, and is named so you can be told. */
export function rebind(own: OwnKeys, keys: string, to: string): { own: OwnKeys; lost: Shortcut | null } {
  const next = { ...own }
  const lost = to ? (SHORTCUTS.find((s) => s.group !== 'Video' && s.keys !== keys && keysOf(s.keys, own) === to) ?? null) : null
  if (lost?.fixed) return { own, lost }
  if (lost) next[lost.keys] = ''
  if (to === keys) delete next[keys]
  else next[keys] = to
  return { own: next, lost }
}
/** Whether a key press can be a shortcut: not a modifier alone, nor a key that confirms, deletes or moves around. */
export function bindable(pressed: string): boolean {
  const key = pressed.replace(/^((Ctrl|Alt|Shift)\+)+(?=.)/, '')
  if (/^(Control|Meta|Alt|AltGraph|Shift|Esc|Tab|Enter|Backspace|Delete|CapsLock|Dead|Process|Unidentified)$/.test(key)) return false
  return key !== pressed || !/^(Left|Right|Up|Down|Home|End|PageUp|PageDown)$/.test(key)
}

const ARROWS: Record<string, string> = { Up: '↑', Down: '↓', Left: '←', Right: '→' }

/** How the keys read on this OS: arrows as ← →, and ⌘ instead of Ctrl on macOS. */
export const display = (keys: string, mac = false) =>
  keys
    .split('+')
    .map((k) => ARROWS[k] ?? (mac && k === 'Ctrl' ? '⌘' : mac && k === 'Alt' ? '⌥' : mac && k === 'Shift' ? '⇧' : k))
    .join(mac ? '' : '+')
