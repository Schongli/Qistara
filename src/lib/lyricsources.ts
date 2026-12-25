// Where lyrics come from, in the order you set in Settings › Lyrics. Local files always stay on this PC; the
// online sources get only the title, artist, album and length (lyrics_online.rs); YT Music only a YouTube
// song's video id.
import type { Lyrics } from './lyrics'

export type LyricsSource = 'local' | 'server' | 'lrclib' | 'ytmusic' | 'netease' | 'kugou'
export interface SourceSetting { id: LyricsSource; on: boolean }

export const SOURCES: Record<LyricsSource, { label: string; hint: string }> = {
  local: { label: 'Local files', hint: '.ttml or .lrc next to the song, or lyrics in its tags' },
  server: { label: 'Your servers', hint: 'Navidrome’s, Subsonic’s or Jellyfin’s own lyrics, for songs played from there' },
  lrclib: { label: 'LRCLIB', hint: 'Open, community-made synced lyrics' },
  ytmusic: { label: 'YT Music', hint: 'YouTube Music’s own lyrics, for YouTube and YT Music songs (not synced)' },
  netease: { label: 'NetEase Cloud Music', hint: 'Line-synced; strong for Chinese and Japanese music' },
  kugou: { label: 'Kugou', hint: 'Word-synced karaoke lyrics; strong for Asian music' },
}

export const DEFAULT_SOURCES: readonly SourceSetting[] = [
  { id: 'local', on: true }, { id: 'server', on: true }, { id: 'lrclib', on: true }, { id: 'ytmusic', on: true }, { id: 'netease', on: false },
  { id: 'kugou', on: false },
]

/** The stored list made whole: your order and switches kept, unknown entries dropped, new sources appended.
 *  `onlineLyrics: false` (the old single switch) turns the online sources off the first time. */
export function normalizeSources(stored: unknown, onlineLyrics?: boolean): SourceSetting[] {
  const known = new Set(DEFAULT_SOURCES.map((s) => s.id))
  const offline = !Array.isArray(stored) && onlineLyrics === false
  const out: SourceSetting[] = []
  for (const s of Array.isArray(stored) ? stored : []) {
    const id = s?.id === 'subsonic' ? 'server' : s?.id // its name before there were others
    if (known.has(id) && !out.some((o) => o.id === id)) out.push({ id, on: !!s.on })
  }
  for (const d of DEFAULT_SOURCES) {
    if (!out.some((o) => o.id === d.id)) out.push({ ...d, on: d.on && (!offline || d.id === 'local') })
  }
  return out
}

export const wordSynced = (l: Lyrics) => l.lines.some((x) => x.words)

/** Asks each switched-on source in order and takes the first with lyrics. With `preferWords`, a line-synced
 *  find is kept as the fallback while the rest are asked for word timing. */
export async function firstLyrics(
  sources: SourceSetting[], get: (id: LyricsSource) => Promise<Lyrics | null>, preferWords: boolean,
): Promise<{ lyrics: Lyrics; source: LyricsSource } | null> {
  let fallback: { lyrics: Lyrics; source: LyricsSource } | null = null
  for (const s of sources) {
    if (!s.on) continue
    const lyrics = await get(s.id).catch(() => null)
    if (!lyrics?.lines.length) continue
    if (!preferWords || wordSynced(lyrics)) return { lyrics, source: s.id }
    fallback ??= { lyrics, source: s.id }
  }
  return fallback
}

/** A song on one of your servers, from its path (servers.rs): which server, and its id there. */
export function serverSong(path: string): { server: string; id: string } | null {
  const m = path.match(/^server:\/\/([0-9a-f]{8})\/([\w.-]{1,128})$/)
  return m && { server: m[1], id: m[2] }
}

/** A YouTube or YT Music song's video id, from its ytdl:// path (youtube.svelte.ts). */
export const youtubeSongId = (path: string) => path.match(/^ytdl:\/\/https:\/\/www\.youtube\.com\/watch\?v=([\w-]{11})$/)?.[1] ?? null

/** Words in brackets that dress up a video's title, not the song's: "(Official Video)", "【MV】", "[Lyrics]". */
const DRESSING = /^(official|video|audio|lyrics?|lyric video|mv|pv|music video|visualizer|visualiser|hd|hq|4k|full|full ver\.?|official (music |lyric )?(video|audio|mv)|with lyrics|color coded( lyrics)?)$/i

/**
 * What online lyrics sources are asked about a YouTube song: the song's title without video dressing
 * ("Artist - Song (Official Video)", "Artist『Song』MV"), the channel without " - Topic", and no placeholder
 * album ("YouTube", "YT Music"), which would never match.
 */
export function lookupSong(t: { title: string; artist: string; album: string; duration: number }) {
  const artist = t.artist.replace(/\s+-\s+Topic$/i, '').replace(/VEVO$/, '').trim()
  let title = t.title.match(/[『「](.+?)[』」]/)?.[1] ?? t.title
  title = title.replace(/\s*[([【（]([^)\]】）]*)[)\]】）]/g, (all, inner: string) => (DRESSING.test(inner.trim()) ? '' : all))
  title = title.split(/\s+[|｜]\s+/)[0]
  const dash = title.match(/^(.+?)\s+[-–—]\s+(.+)$/)
  if (dash && artist && dash[1].trim().toLowerCase() === artist.toLowerCase()) title = dash[2]
  title = title.replace(/\s{2,}/g, ' ').trim() || t.title
  const album = /^(youtube|yt music)$/i.test(t.album.trim()) ? '' : t.album
  return { title, artist: artist || t.artist, album, duration: t.duration }
}
