// Up Next. The queue here is the truth; mpv's playlist only ever holds [current, next] so
// track changes are gapless, and every queue edit re-syncs the "next" slot.
import { tx } from './i18n.svelte'
import { untrack } from 'svelte'
import { cmd, engine, loadTrack, lock, mpv, onMpvEvent, restart, seek, set, warm } from './player.svelte'
import { autoplayPicks, insertAfter, nextIndex, shuffleRest, worthResuming, type Repeat } from './queue'
import { moveRows } from './select'
import { keeps, lib, type Track } from './library.svelte'
import { kvGet, kvLoad, kvSet } from './persist'
import { invoke } from '@tauri-apps/api/core'
import { toast } from './nav.svelte'
import { youtubeSongId } from './lyricsources'
import { streamedId } from './streamend'
import { plural, time } from './format'
import { why } from './why'

/** A song in the saved queue that isn't a file (YouTube's, your server's): enough to make its track again. */
export type Kept = Pick<Track, 'path' | 'title' | 'artist' | 'album' | 'duration' | 'art' | 'kind'>

class Queue {
  items = $state.raw<Track[]>([])
  index = $state(-1)
  shuffle = $state(false)
  repeat = $state<Repeat>('off')
  autoplay = $state(true) // ∞: keep going with similar songs when Up Next runs out
  stopAfterCurrent = $state(false) // sleep timer: "end of current song"
  #order: number[] = [] // track ids in pre-shuffle order
  #restored = false // saving before restore() would overwrite the last session with an empty queue

  /** What mpv really has lined up after the current song (repeat-one, stop-after and autoplay included). */
  appended = $state.raw<Track | null>(null)

  current = $derived(this.items[this.index] ?? null)
  upNext = $derived(this.items.slice(this.index + 1))

  constructor() {
    restart.run = () => this.#start(false, restart.at || undefined)
    $effect.root(() => {
      // mpv moved on to the appended track by itself (gapless advance)
      $effect(() => {
        if (mpv.playlistPos === 1) untrack(() => this.#advanced())
      })
      $effect(() => {
        const { items, index, shuffle, repeat, autoplay } = this
        // a guest's own queue waits, saved as it was, while it follows a listening session
        if (this.#restored && !lock.following) untrack(() => save(items, index, shuffle, repeat, autoplay))
      })
    })
  }

  /** True (and says so) while this player follows a listening session's host. */
  #following() {
    if (lock.following) toast(tx("You're listening along. Leave the session to choose what plays."))
    return lock.following
  }

  /** A listening session: play the host's song from `at`, with the host's next one lined up. */
  async follow(cur: Track, next: Track | null, at: number) {
    this.items = next ? [cur, next] : [cur]
    this.index = 0
    await loadTrack(cur, 'replace', at)
    await set('pause', false)
    await this.#syncNext()
  }

  /** A listening session changed what comes after the current song. */
  followNext(next: Track | null) {
    const cur = this.current
    if (!cur) return
    this.items = next ? [cur, next] : [cur]
    return this.#syncNext()
  }

  /** Leaving a session: back to your own queue, paused where you left it. */
  async unfollow() {
    lock.following = false
    await cmd('stop').catch(() => {})
    this.items = []
    this.index = -1
    await this.#restore(new Map(lib.tracks.map((t) => [t.id, t])))
  }

  async play(tracks: Track[], start = 0, shuffle = false) {
    if (!tracks.length || this.#following()) return
    this.#plays++
    this.#order = tracks.map((t) => t.id)
    this.shuffle = shuffle
    this.items = shuffle ? shuffleRest([tracks[start], ...tracks.filter((_, i) => i !== start)], 0) : tracks
    this.index = shuffle ? 0 : start
    await this.#start()
  }

  #plays = 0
  /** Plays a long list at once and adds the rest of it once it's here, unless something else was played meanwhile. */
  async playGrowing(tracks: Track[], rest: Promise<Track[]>, start = 0, shuffle = false) {
    await this.play(tracks, start, shuffle)
    const mine = this.#plays
    const more = await rest
    if (mine !== this.#plays || !more.length || lock.following) return
    this.#order = [...this.#order, ...more.map((t) => t.id)]
    this.items = this.shuffle ? shuffleRest([...this.items, ...more], this.index) : [...this.items, ...more]
    await this.#syncNext()
  }

  playNext(tracks: Track[]) {
    if (this.#following()) return
    if (this.index < 0) return this.play(tracks)
    this.items = insertAfter(this.items, this.index, tracks)
    return this.#syncNext()
  }

  /** Puts songs before entry `at` (dropped into Up Next). */
  insert(tracks: Track[], at: number) {
    if (this.#following()) return
    this.items = this.items.toSpliced(Math.max(at, this.index + 1), 0, ...tracks)
    return this.#syncNext()
  }

  playLater(tracks: Track[]) {
    if (this.#following()) return
    if (this.index < 0) return this.play(tracks)
    this.items = [...this.items, ...tracks]
    return this.#syncNext()
  }

  /** `paused`: load the next song without starting it (the sleep timer ends this way). */
  async next(paused = false) {
    if (this.#following()) return
    const n = nextIndex(this.items.length, this.index, this.repeat, true)
    if (n < 0) return
    this.index = n
    await this.#start(paused)
  }

  async prev() {
    if (this.#following()) return
    if (mpv.time > 3 || this.index <= 0) return seek(0)
    this.index--
    await this.#start()
  }

  async jump(i: number) {
    if (this.#following()) return
    this.index = i
    await this.#start()
  }

  /** Takes entries out of Up Next (the current song stays). */
  remove(rows: number[]) {
    if (this.#following()) return
    const gone = new Set(rows.filter((i) => i !== this.index && this.items[i]))
    if (!gone.size) return
    const songs = this.items.filter((_, i) => gone.has(i))
    this.#undoable(songs.length > 1 ? tx('Removed {0} from Up Next.', plural(songs.length, 'song')) : tx('Removed “{0}”.', songs[0].title), songs)
    const before = [...gone].filter((i) => i < this.index).length
    this.items = this.items.filter((_, i) => !gone.has(i))
    this.index -= before
    return this.#syncNext()
  }

  /** Says what is about to leave Up Next, with an Undo that brings the queue back as it was (or, once another song
   *  plays that wasn't in it, puts what was taken out next). */
  #undoable(text: string, gone: Track[]) {
    const before = this.items
    const run = () => {
      const at = before.indexOf(this.current!)
      if (at < 0) return this.playNext(gone)
      this.items = before
      this.index = at
      return this.#syncNext()
    }
    toast(text, { label: tx('Undo'), run })
  }

  /** Moves entries of Up Next before or after entry `at`. */
  reorder(rows: number[], at: number, after: boolean) {
    if (this.#following()) return
    this.items = moveRows(this.items, rows, at, after)
    return this.#syncNext()
  }

  clearUpNext() {
    if (this.#following()) return
    this.#undoable(tx('Cleared {0} from Up Next.', plural(this.upNext.length, 'song')), this.upNext)
    this.items = this.items.slice(0, this.index + 1)
    return this.#syncNext()
  }

  toggleShuffle() {
    if (this.#following()) return
    this.shuffle = !this.shuffle
    if (this.shuffle) {
      this.#order = this.items.map((t) => t.id)
      this.items = shuffleRest(this.items, this.index)
    } else {
      // upcoming tracks go back to their original order; tracks queued later stay first
      const pos = new Map(this.#order.map((id, i) => [id, i]))
      const rest = this.items.slice(this.index + 1).sort((a, b) => (pos.get(a.id) ?? -1) - (pos.get(b.id) ?? -1))
      this.items = [...this.items.slice(0, this.index + 1), ...rest]
    }
    return this.#syncNext()
  }

  toggleAutoplay() {
    this.autoplay = !this.autoplay
    return this.#syncNext()
  }

  stopAfter(on: boolean) {
    this.stopAfterCurrent = on
    return this.#syncNext()
  }

  cycleRepeat() {
    if (this.#following()) return
    this.repeat = this.repeat === 'off' ? 'all' : this.repeat === 'all' ? 'one' : 'off'
    return this.#syncNext()
  }

  /** Restores the last session paused at its position, once the library has loaded. */
  async restore(byId: Map<number, Track>) {
    try {
      await this.#restore(byId)
    } finally {
      // only now may saving start: earlier it would store the half-restored state (time 0)
      this.#restored = true
    }
  }

  async #restore(byId: Map<number, Track>) {
    const s = await kvGet<Saved>('queue')
    if (!s) return
    const at = await kvGet<{ id: number; time: number }>('queuePos')
    const made = s.ids.map((id) => byId.get(id) ?? (s.yt?.[id] ? this.revive?.(s.yt[id]) : null))
    const now = made[s.index]
    const items = made.filter((t): t is Track => !!t)
    const index = now ? items.indexOf(now) : -1
    if (!now || index < 0) return
    const from = at ? (at.id === s.ids[s.index] ? at.time : 0) : (s.time ?? 0)
    this.items = items
    this.index = index
    this.shuffle = s.shuffle
    this.repeat = s.repeat
    this.autoplay = s.autoplay ?? true
    this.#order = items.map((t) => t.id)
    // one that isn't a file waits for Play (player.svelte.ts restart): starting Qistara doesn't call YouTube
    if (now.id <= 0) {
      mpv.time = restart.at = Math.max(0, from - 2)
      return void kvSet('queuePos', { id: now.id, time: from }) // its id is new
    }
    await set('pause', true)
    await loadTrack(now, 'replace', from - 2)
    await this.#syncNext()
  }

  /** Makes a kept song's track again. Set by youtube.svelte.ts. */
  revive: ((k: Kept) => Track | null) | null = null

  /** Reopens the current file where it is (pause kept), e.g. after switching exclusive mode. */
  async reload() {
    const t = this.current
    if (!t || mpv.idle) return
    const at = mpv.time
    await loadTrack(t, 'replace', at)
    await this.#syncNext()
  }

  /** Plays another version of the current song from the same moment (a YouTube song with or without its video). */
  async swap(t: Track) {
    if (this.#following() || this.index < 0) return
    const at = mpv.time
    this.items = this.items.map((x, i) => (i === this.index ? t : x))
    await loadTrack(t, 'replace', at)
    await this.#syncNext()
  }

  /** Stops playback; a video remembers where it was so it resumes next time. */
  async stop() {
    await resumePoint()
    await cmd('stop')
    this.items = []
    this.index = -1
  }

  /** Opens the current song, from `at` or, for a YouTube video, from where it was left. */
  async #start(paused = false, at?: number) {
    const t = this.current
    if (!t) return
    restart.at = 0
    // mpv's ytdl hook (what the streaming engine couldn't open) needs yt-dlp and a JavaScript runtime: say what's
    // missing rather than fail without a sound
    if (engine.viaHook.has(t.path)) {
      const missing = await invoke('youtube_ready').then(() => '', String)
      if (missing) return toast(missing)
    }
    await resumePoint()
    const from = at ?? leftAt(t)
    if (paused) await set('pause', true)
    try {
      await loadTrack(t, 'replace', from)
    } catch (e) {
      // (a server you signed out of)
      return toast(why(e))
    }
    // keep-open pauses at the end of a file, and the pause carries over to the next load
    if (!paused) await set('pause', false)
    if (at === undefined && from) toast(tx('Carrying on from {0}.', time(from)), { label: tx('Start Over'), run: () => this.current === t && seek(0) })
    await this.#syncNext()
  }

  async #advanced() {
    // a streamed song is being opened again where it stopped (resume): mpv moving on doesn't count
    if (this.#resuming) return
    // following a session, the next item is simply the next one: the guest's own repeat mode doesn't apply
    this.index = lock.following ? Math.min(this.index + 1, this.items.length - 1) : nextIndex(this.items.length, this.index, this.repeat, false)
    await cmd('playlist-remove', 0)
    await this.#syncNext()
  }

  /** Autoplay ∞ for songs that aren't files: more that follow on from `t`, from YT Music's radio (ytmusic.svelte.ts) or
   *  the song's server (servers.svelte.ts). */
  remoteAutoplay: ((t: Track) => Promise<Track[]>) | null = null
  serverAutoplay: ((t: Track) => Promise<Track[]>) | null = null
  #extending = 0

  /** Up Next ran out on a streamed song: fetch its radio in the background, then line the next one up. */
  #extend(t: Track) {
    const more = t.path.startsWith('server://') ? this.serverAutoplay : this.remoteAutoplay
    if (!more || this.#extending === t.id) return
    this.#extending = t.id
    more(t)
      .then((picks) => {
        if (this.current?.id !== t.id || this.index !== this.items.length - 1) return
        const have = new Set(this.items.map((x) => x.id))
        const fresh = picks.filter((p) => !have.has(p.id)).slice(0, 25)
        if (fresh.length) (this.items = [...this.items, ...fresh]), this.#syncNext()
      })
      .catch((e) => console.warn('autoplay:', e))
      .finally(() => (this.#extending = 0))
  }

  async #syncNext() {
    const t = this.current
    if (!t) return
    if (lock.following) {
      // the host decides what's next: no repeat, autoplay or stop-after of our own
      await set('loop-file', 'no')
      await cmd('playlist-clear')
      this.appended = this.items[this.index + 1] ?? null
      if (this.appended) await loadTrack(this.appended, 'append')
      return
    }
    await set('loop-file', this.repeat === 'one' ? 'inf' : 'no')
    await cmd('playlist-clear') // drops everything but the playing entry
    let n = nextIndex(this.items.length, this.index, this.repeat, false)
    if (n < 0 && this.autoplay && this.repeat === 'off' && t.kind === 'audio' && t.id > 0) {
      const picks = autoplayPicks(lib.tracks, t, new Set(this.items.map((x) => x.id)))
      if (picks.length) {
        this.items = [...this.items, ...picks]
        n = this.index + 1
      }
    }
    if (n < 0 && this.autoplay && this.repeat === 'off' && t.id <= 0) this.#extend(t)
    this.appended = n >= 0 && this.repeat !== 'one' && !this.stopAfterCurrent ? this.items[n] : null
    if (this.appended) await loadTrack(this.appended, 'append', leftAt(this.appended)).catch((e) => ((this.appended = null), console.warn('next song:', e)))
    // the next two songs, fetched ahead
    if (this.appended) warmSoon([this.appended, this.items[n + 1]])
  }

  #resuming = false

  /** Plays `t` again from `at` as the current song: a YouTube song whose stream stopped early, or couldn't open,
   *  through mpv's hook (youtube.svelte.ts). mpv may already have moved on to the next song; that's undone. */
  async resume(t: Track, at: number) {
    const i = this.items.indexOf(t)
    if (i < 0) return
    this.#resuming = true
    try {
      this.index = i
      await loadTrack(t, 'replace', at > 2 ? at - 2 : undefined)
      await set('pause', false)
      await this.#syncNext()
      // the moved-on notice can still be on its way: let it pass while holding
      await new Promise((r) => setTimeout(r, 400))
    } finally {
      this.#resuming = false
    }
  }
}

let soon: (Track | undefined)[] = []
/** Fetches the next songs ahead, once the current one is heard: before that it would only hold its start up. */
function warmSoon(tracks: (Track | undefined)[]) {
  soon = tracks
  if (!mpv.loading) fetchSoon()
}
const fetchSoon = () => warm(soon.splice(0))
onMpvEvent((e) => e.event === 'playback-restart' && fetchSoon())

// Where long YouTube videos were left (seconds, by video id, the latest last): a music video starts over. mpv's own
// watch-later files go by address, and the streaming engine's addresses change every run.
const LEFT_KEPT = 300
const LONG = 10 * 60
let left: Record<string, number> | null = null
kvLoad<Record<string, number>>('ytLeft').then((v) => (left = v ?? {}), () => {})
const leftAt = (t: Track) => (t.kind === 'video' && left?.[youtubeSongId(t.path) ?? '']) || undefined

// mpv's watch-later file holds the position, audio/subtitle choice and subtitle delay.
// A video watched to (nearly) the end starts over next time, as in VLC.
async function resumePoint() {
  // (a music video over a song is an added track: the song starts from its beginning next time)
  if (!mpv.path || mpv.idle || !mpv.tracks.some((x) => x.type === 'video' && !x.image && !x.external)) return
  const keep = worthResuming(mpv.time, mpv.duration)
  const id = streamedId(mpv.path)
  if (!id) return cmd(keep ? 'write-watch-later-config' : 'delete-watch-later-config').catch(() => {})
  if (!left || mpv.duration < LONG) return
  delete left[id]
  if (keep) left[id] = Math.floor(mpv.time)
  left = Object.fromEntries(Object.entries(left).slice(-LEFT_KEPT))
  void kvSet('ytLeft', left)
}

/** `ids`: track ids; `yt`: the songs among them that aren't files (YouTube's, and since 0.7.1 a server's). `time` was kept here up to 0.6.0-beta.2, now in queuePos. */
type Saved = { ids: number[]; index: number; shuffle: boolean; repeat: Repeat; autoplay?: boolean; time?: number; yt?: Record<number, Kept> }

function save(items: Track[], index: number, shuffle: boolean, repeat: Repeat, autoplay: boolean) {
  // restore() drops ids that are gone from the library (ad-hoc opened files never come back); radio streams aren't kept
  const ids = items.map((t) => t.id)
  const yt: Record<number, Kept> = {}
  for (const { id, path, title, artist, album, duration, art, kind } of items) {
    if (id <= 0 && keeps(path)) yt[id] = { path, title, artist, album, duration, art, kind }
  }
  kvSet('queue', { ids, index, shuffle, repeat, autoplay, yt } satisfies Saved)
}

export const queue = new Queue()

// position survives a restart: save it every few seconds while playing (apart from the queue, which can be thousands
// of songs long)
setInterval(() => {
  if (mpv.pause || mpv.idle || !queue.current || queue.index < 0 || lock.following) return
  kvSet('queuePos', { id: queue.current.id, time: mpv.time })
  if (queue.current.kind === 'video') resumePoint() // survives a crash or a closed window
}, 5000)
