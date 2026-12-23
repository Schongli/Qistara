/** Whether a text is a YouTube or YT Music link (a video, a playlist, an album, a channel). */
export function isYouTubeLink(s: string): boolean {
  if (!/^https?:\/\/\S+$/i.test(s.trim())) return false
  try {
    return /^((www|m|music)\.)?youtube\.com$|^youtu\.be$/.test(new URL(s.trim()).hostname)
  } catch {
    return false
  }
}

/** A YouTube video id from a link or a bare id: watch?v=, youtu.be/, /shorts/, /embed/, /live/. */
export function parseVideoId(s: string): string | null {
  const t = s.trim()
  if (/^[\w-]{11}$/.test(t)) return t
  const m = t.match(/(?:[?&]v=|youtu\.be\/|\/shorts\/|\/embed\/|\/live\/)([\w-]{11})(?![\w-])/)
  return m?.[1] ?? null
}
