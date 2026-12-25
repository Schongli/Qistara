// The Indonesian dictionary covers every text the app shows, and says nothing the app doesn't.
import { describe, expect, it } from 'vitest'
import { PRESETS, TYPES } from './eq'
import { PHOSPHOR } from './icon-data'
import id from './id'
import { SOURCES } from './lyricsources'
import { SHORTCUTS } from './shortcuts'
import { FIELDS, OPS } from './smart'
import { PARTS, why } from './why'

const files: Record<string, string> = import.meta.glob(['../**/*.{svelte,ts}', '!../**/*.test.ts', '!./id.ts', '!./i18n.svelte.ts', '!./icon-*'], { query: '?raw', import: 'default', eager: true })
const rust: Record<string, string> = import.meta.glob('../../src-tauri/src/*.rs', { query: '?raw', import: 'default', eager: true })
const LITERAL = String.raw`'((?:[^'\\]|\\.)*)'|"((?:[^"\\]|\\.)*)"|` + '`([^`$]*)`'
const literals = (code: string) => [...code.matchAll(new RegExp(LITERAL, 'g'))].map((m) => (m[1] ?? m[2] ?? m[3]).replace(/\\(['"\\])/g, '$1'))

function used(): Set<string> {
  const keys = new Set<string>()
  for (const [f, code] of Object.entries(files)) {
    for (const m of code.matchAll(new RegExp(String.raw`\btx\((?:[^'"\x60()]*\? )?(${LITERAL})(?: : (${LITERAL}))?`, 'g'))) literals(m[0]).forEach((k) => keys.add(k))
    for (const m of code.matchAll(/\bplural\([^\n]*?, ['"](\w+)['"]\)/g)) keys.add(`{0} ${m[1]}`).add(`{0} ${m[1]}s`)
    for (const m of code.matchAll(/withKeys\('([^']+)'/g)) keys.add(m[1])
    // lists whose labels are translated as they're shown: [id, 'Label', …]
    for (const m of code.matchAll(/(?:const (?:TABS|FILTERS|PERIODS|DENSITY|CORNERS|GROUPS|LABEL|tabs|cols|all)\b[^\n]*=|\{#each \[\[)[^\n]*(?:\n {4,}\[[^\n]*)*/g)) literals(m[0]).filter((s) => /^\p{Lu}/u.test(s) && !/^#/.test(s)).forEach((k) => keys.add(k))
    if (/Sidebar\.svelte|playbackhelp|downloads\.svelte\.ts/.test(f)) for (const m of code.matchAll(new RegExp(`(?:label|group|title|text|hint): (${LITERAL})`, 'g'))) literals(m[1]).filter(Boolean).forEach((k) => keys.add(k))
  }
  keys.add('Library Songs').add('My Tracks') // services.svelte.ts
  for (const s of PARTS) keys.add(s)
  for (const s of SHORTCUTS) keys.add(s.label)
  for (const s of Object.values(SOURCES)) keys.add(s.label).add(s.hint)
  for (const f of Object.values(FIELDS)) keys.add(f.label)
  for (const [, l] of Object.values(OPS).flat()) keys.add(l)
  for (const [, l] of TYPES) keys.add(l)
  for (const p of Object.keys(PRESETS)) keys.add(p)
  // (an icon's name stands beside some labels)
  keys.delete('')
  return keys
}

/** Names, and words that are the same in Indonesian. */
const SAME = new Set([
  '{0} Playlist', 'Instrumental', 'Volume', 'Info', 'Equalizer', 'Video', 'Online', 'Host', 'Port', 'Album',
  'YT Music', 'Server', 'Spotify', 'Apple Music', 'Tidal', 'Bit-perfect', 'Sound Check', 'Volume {0}%', 'Rating',
  'Format', 'Genre', 'MusicBrainz', 'File', 'Menu', 'Normal', ' · {0} fps', 'Bitrate', 'Audio', ' · bitstream',
  '{0} album', 'AAC', '{0} Hz', 'Equalizer APO / AutoEQ', 'Band {0}, {1}', 'Band', 'Gain', 'Preamp',
  'Playlist', 'spotify.com/account/apps', 'Spotify Developer Dashboard', 'Create app',
  'Web API', 'Client ID', 'Spotify Client ID', 'Certificates, Identifiers & Profiles › Keys',
  'Media Services (MusicKit)', 'Team ID', 'Key ID', 'Apple Team ID', 'MusicKit Key ID',
  'TIDAL Developer Dashboard', 'user.read', 'collection.read', 'playlists.read', 'Tidal Client ID', '{0} folder',
  '{0} file', 'tray', 'Log', 'Font', 'Segoe UI (Windows)', 'Streaming', 'Google Translate (online)', 'API key',
  'Last.fm API key', 'Shared secret', 'Last.fm shared secret', 'listenbrainz.org/settings', 'User token',
  'ListenBrainz user token', '{0} playlist', 'Hi-Res', '{0} video', 'Radio', 'M4A', 'MP3 320', 'MP3 192',
  'MP3 128', 'brew.sh', 'Ubuntu, Debian, Mint', 'Fedora', 'Arch, Manjaro', 'openSUSE', 'LRCLIB',
  'NetEase Cloud Music', 'Kugou', 'Sample Rate (Hz)', 'Bit Depth', 'Bitrate (kbps)', 'Lossless', 'Peak',
  'YouTube: {0}', 'Mixer', 'Karaoke', 'Bass', 'Low Shelf', 'High Shelf', 'Low Cut', 'High Cut', 'Loudness',
])

/** What Rust says, read from its string literals. */
const said = new Set(Object.values(rust).flatMap((code) => [...code.replace(/r#+"[\s\S]*?"#+/g, '').matchAll(/"((?:[^"\\]|\\.)*)"/g)].map((m) => m[1].replace(/\\"/g, '"'))))

describe('the Indonesian interface', () => {
  const keys = used()
  it('has a translation for every text', () => {
    const missing = [...keys].filter((k) => !(k in id) && !SAME.has(k) && !(k in PHOSPHOR))
    expect(missing).toEqual([])
  })
  it('has none left over', () => {
    expect([...Object.keys(id), ...SAME].filter((k) => !keys.has(k) && !said.has(k))).toEqual([])
  })
  it('knows the sentences of the Rust side as it says them', () => {
    const shape = (s: string) => s.replace(/\{[^}]*\}/g, '{}')
    const shapes = new Set([...said].map(shape))
    expect(PARTS.filter((p) => !shapes.has(shape(p)))).toEqual([])
    expect(why('The server answered 500.')).toBe('The server answered 500.')
    expect(why(new Error('made up'))).toBe('made up')
  })
  it('keeps the parts that are filled in', () => {
    const parts = (s: string) => [...new Set(s.match(/\{\d\}/g) ?? [])].sort().join()
    // "{0} star{1}": the plural s has no counterpart
    expect(Object.entries(id).filter(([en, said]) => parts(en) !== parts(said) && !/\{0\} star\{1\}/.test(en)).map(([en]) => en)).toEqual([])
  })
})
