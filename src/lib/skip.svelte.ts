// Settings › Playback › "Skip what isn't music": jumps over the talking and the sketches in YouTube's music videos, as
// marked on SponsorBlock (sponsor.rs). Each part is skipped once: go back into it, or press Undo, and it plays.
import { tx } from './i18n.svelte'
import { invoke } from '@tauri-apps/api/core'
import { untrack } from 'svelte'
import { time } from './format'
import { toast } from './nav.svelte'
import { lock, mpv, seek } from './player.svelte'
import { queue } from './queue.svelte'
import { settings } from './settings.svelte'
import { partAt } from './skip'
import { videoId } from './youtube.svelte'

const known = new Map<string, Promise<[number, number][]>>()
let parts = $state.raw<[number, number][]>([])
let done = new Set<number>()

const partsOf = (id: string) => {
  if (!known.has(id)) known.set(id, invoke<[number, number][]>('skip_parts', { id }).catch((e) => (known.delete(id), console.warn('parts to skip:', e), [])))
  return known.get(id)!
}

$effect.root(() => {
  $effect(() => {
    const t = queue.current
    const id = settings.skipTalk && t ? videoId(t) : null
    untrack(() => {
      parts = []
      done = new Set()
      if (id) void partsOf(id).then((p) => queue.current === t && (parts = p))
    })
  })
  let last = 0
  $effect(() => {
    const now = mpv.time
    const length = untrack(() => mpv.duration || queue.current?.duration || 0)
    // the song starts over by itself (Repeat: one): its parts are skipped again
    if (now < 1 && last > length - 4 && queue.repeat === 'one') done = new Set()
    last = now
    if (!parts.length || mpv.pause || mpv.loading || lock.following) return
    const i = partAt(parts, now, done)
    if (i < 0) return
    untrack(() => {
      done.add(i)
      const [from, to] = parts[i]
      // the song is over: what's left is the end of the video
      if (length && to >= length - 2) return void (queue.repeat === 'one' ? seek(0) : queue.next())
      void seek(to)
      toast(tx('Skipped {0} that isn’t music.', time(to - from)), { label: tx('Undo'), run: () => seek(from) })
    })
  })
})
