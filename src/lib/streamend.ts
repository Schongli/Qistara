// A streamed song that stops before its end (its stream dropped and couldn't be picked up again) mustn't count as
// finished: youtube.svelte.ts opens it again where it stopped instead of moving on to the next song.

/** mpv ended a file early: an error, or the end of the stream well before the song's end. */
export function endedEarly(reason: string, time: number, duration: number): boolean {
  if (reason === 'error') return true
  return reason === 'eof' && duration > 0 && time < duration - 5
}

/** What the engine answers for a live stream: it has no fixed length, so only mpv's hook plays it (ytstream.rs LIVE). */
export const LIVE = 'a live stream'

/** The part of the engine's account worth showing, which is what was said last ("VISIONOS: HTTP 403; yt-dlp: Video
 *  unavailable"), without the video id yt-dlp starts with. */
export const lastReason = (why: string) => (why.split('; ').at(-1) ?? '').replace(/^[\w-]+: /, '').replace(/^\[\w+\] [\w-]{11}: /, '')

/** The video id in the streaming engine's address for a song or a video's picture (ytstream.rs:
 *  http://127.0.0.1:<port>/<token>/yt/<id>, or ytv for the picture). */
export const streamedId = (path: string) => path.match(/^http:\/\/127\.0\.0\.1:\d+\/[0-9a-f]+\/ytv?\/([\w-]{11})$/)?.[1] ?? null
