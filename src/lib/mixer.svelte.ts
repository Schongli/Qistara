// The Mixer: a song's vocals, drums, bass and everything else, each as loud as you like. Rust takes the song apart
// (stems.rs); mpv then plays the parts as a second sound track of the same song, added up at these levels (mix.ts), so its
// place, lyrics, queue and play counts stay the song's. With the Mixer off it plays from its own file again, bit for bit.
import { tx } from './i18n.svelte'
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { ask } from '@tauri-apps/plugin-dialog'
import { downloadFolder, remember } from './downloads.svelte'
import { before, refilter } from './eq.svelte'
import { fileTrack, keeps, lib, type Track } from './library.svelte'
import { FULL, KARAOKE, gains, mixFilter, same, weights, type Levels } from './mix'
import { toast, ui } from './nav.svelte'
import { reveal } from './open'
import { cmd, mpv, onMpvEvent, type MpvTrack } from './player.svelte'
import { queue } from './queue.svelte'
import { why } from './why'

/** A song that was taken apart. */
export interface Saved { path: string; title: string; artist: string; album: string; art: string | null; duration: number; bytes: number; name: string; file: string }
type Song = Pick<Track, 'path' | 'title' | 'artist' | 'album' | 'art'>
export interface Job { song: Song; status: 'queued' | 'running'; percent: number; left: number | null }
interface Overview { model: boolean; saved: Saved[]; line: Song[] }
interface Told { path: string; status: Job['status'] | 'done' | 'failed' | 'cancelled'; percent: number; left: number | null; error: string | null }

export const mixer = $state({
  /** what the separation learned is on this computer */
  model: false,
  /** …or on its way: how much of it, 0 to 1 */
  getting: null as number | null,
  saved: [] as Saved[],
  jobs: {} as Record<string, Job>,
  /** why the last song couldn't be taken apart, by its path */
  failed: {} as Record<string, string>,
  /** the parts play in place of a song that has them */
  on: false,
  levels: [...FULL] as Levels,
})
const byPath = $derived(new Map(mixer.saved.map((s) => [s.path, s])))
export const partsOf = (t: { path: string } | null | undefined) => (t ? byPath.get(t.path) : undefined)
/** Whether the playing song is being mixed. */
export const mixing = () => mixer.on && !!partsOf(queue.current)
/** The separation takes songs of up to 20 minutes (stems.rs LONGEST). */
export const tooLong = (t: Track) => t.duration > 20 * 60
/** Whether a song can be taken apart: a file, a YouTube song or one on your server; a station or a friend's song can't. */
export const separable = (t: Track) => (t.path.includes('://') ? keeps(t.path) : t.kind === 'audio')

export async function reload() {
  const o = await invoke<Overview>('stems_state')
  Object.assign(mixer, { model: o.model, saved: o.saved })
  for (const song of o.line) mixer.jobs[song.path] ??= { song, status: 'queued', percent: 0, left: null }
}
void reload().catch((e) => console.warn('separated songs:', e))

listen<[number, number]>('stems-model', ({ payload: [done, total] }) => mixer.getting !== null && (mixer.getting = done / total))
listen<Told>('stems', async ({ payload: p }) => {
  const job = mixer.jobs[p.path]
  if (p.status === 'queued' || p.status === 'running') return void (job && Object.assign(job, { status: p.status, percent: p.percent, left: p.left }))
  delete mixer.jobs[p.path]
  if (p.status === 'failed') {
    mixer.failed[p.path] = why(p.error)
    if (!watching(p.path)) toast(tx('A song couldn’t be taken apart: {0}', why(p.error)))
  }
  if (p.status !== 'done') return
  await reload()
  if (mixing() && queue.current?.path === p.path) later(attach)
  const s = byPath.get(p.path)
  if (s && !watching(p.path)) toast(tx('“{0}” is ready for the Mixer.', s.title), { label: tx('Open'), run: () => openParts(s) })
})
const showing = () => (ui.nowPlaying ? ui.mixer : ui.panel === 'mixer')
/** The Mixer is open on this song, and shows how it goes by itself. */
const watching = (path: string) => showing() && queue.current?.path === path

/** A song that can be taken apart and wasn't yet. */
export const canTake = (t: Track) => separable(t) && !tooLong(t) && !partsOf(t)
let fetching: Promise<void> | null = null
/** Fetches what the separation learned, once. */
const getModel = () => (fetching ??= (async () => {
  mixer.getting = 0
  try {
    await invoke('stems_model')
    mixer.model = true
  } finally {
    mixer.getting = fetching = null
  }
})())
/** What the Mixer says before it, and a question when you start from elsewhere. */
export const modelNote = () => tx('The first time, the model that does it is fetched from its author (HTDemucs, 84 MB). It’s for personal use.')

/** Takes songs apart, one after the other. */
export async function takeApart(tracks: Track[]) {
  const songs: Song[] = tracks.filter(canTake).map(({ path, title, artist, album, art }) => ({ path, title, artist, album, art }))
  if (!songs.length) return
  const [first] = songs
  if (!watching(first.path)) {
    if (!mixer.model && !fetching && !(await ask(modelNote(), { title: tx('Separate Vocals and Instruments'), okLabel: tx('Download'), cancelLabel: tx('Cancel') }))) return
    if (first.path === queue.current?.path) openMixer()
    else if (!showing()) toast(songs.length > 1 ? tx('Separating {0} songs. The Mixer shows how it goes.', songs.length) : tx('Separating “{0}”. The Mixer shows how it goes.', first.title), { label: tx('Open'), run: openMixer })
  }
  for (const song of songs) {
    delete mixer.failed[song.path]
    mixer.jobs[song.path] ??= { song, status: 'queued', percent: 0, left: null }
  }
  try {
    if (!mixer.model) await getModel()
    // (some may have been cancelled meanwhile)
    await invoke('stems_start', { songs: songs.filter((s) => mixer.jobs[s.path]) })
  } catch (e) {
    for (const s of songs) {
      delete mixer.jobs[s.path]
      mixer.failed[s.path] = why(e)
    }
    if (!watching(first.path)) toast(why(e))
  }
}
export function cancel(path: string) {
  // (Rust doesn't know the songs that wait for the model yet)
  if (fetching) delete mixer.jobs[path]
  return invoke('stems_cancel', { path })
}

/** Opens the Mixer where you are: in Now Playing, or the pane beside the library. */
export function openMixer() {
  if (ui.nowPlaying) Object.assign(ui, { mixer: true, lyrics: false, queue: false })
  else ui.panel = 'mixer'
}
/** A separated song as a track again. */
export const trackOf = async (s: Saved): Promise<Track | null> =>
  lib.tracks.find((t) => t.path === s.path) ?? (s.path.includes('://') ? queue.revive?.({ ...s, kind: 'audio' }) ?? null : await fileTrack(s.path))
export async function openParts(s: Saved) {
  if (queue.current?.path !== s.path) {
    const t = await trackOf(s)
    if (!t) return toast(tx('The song’s file isn’t there any more.'))
    await queue.play([t])
  }
  openMixer()
}

// ---- playing the parts ----

/** The parts mpv has open beside the playing song: their file's name (mpv may write its folder another way). */
let open = ''
const isParts = (x: MpvTrack) => !!open && !!x['external-filename']?.endsWith(open)
let used = false
/** Counts the files mpv opened, so what was meant for one never lands on the next. */
let file = 0
// one change after the other, however fast they come
let last: Promise<unknown> = Promise.resolve()
function later(f: () => Promise<unknown>) {
  const at = file
  last = last.then(() => (at === file ? f() : undefined)).catch((e) => console.warn('mixer:', e))
}

async function attach() {
  const parts = partsOf(queue.current), at = file
  if (!mixer.on || !parts) return
  before.mix = mixFilter(mixer.levels)
  used = true
  await refilter()
  if (at !== file) return
  const known = mpv.tracks.find(isParts)
  try {
    await (known ? cmd('set', 'aid', String(known.id)) : cmd('audio-add', parts.file, 'select'))
    open = parts.name
  } catch (e) {
    if (at !== file) return
    mixer.on = false
    toast(tx('The separated parts can’t be played: {0}', why(e)))
    await detach()
  }
}
/** The song's own sound again. */
async function detach() {
  if (!before.mix) return
  before.mix = ''
  await cmd('set', 'aid', String(mpv.tracks.find((x) => x.type === 'audio' && !isParts(x))?.id ?? 1))
  await refilter()
}
// each song starts from its own file; one that has parts goes on in them while the Mixer is on
onMpvEvent((e) => {
  if (e.event !== 'file-loaded') return
  const had = used
  file++
  before.mix = ''
  open = ''
  used = false
  // (mpv took the last song's filters away with it, and an EQ changed meanwhile with them)
  later(() => (mixing() ? attach() : had ? refilter() : Promise.resolve()))
})

export function turn(on: boolean) {
  mixer.on = on
  later(on ? attach : detach)
}
let frame = 0
/** Moves the faders; the first move turns the Mixer on. */
export function mixAt(levels: Levels) {
  mixer.levels = levels
  if (!mixer.on) return turn(true)
  before.mix &&= mixFilter(levels)
  // (mpv calls this an error, since the last filter of its chain knows no weights; the Mixer's has taken them by then)
  frame ||= requestAnimationFrame(() => ((frame = 0), before.mix && void cmd('af-command', 'stems', 'weights', weights(mixer.levels)).catch(() => {})))
}
/** Karaoke: the vocals off, and once more: everything as it was. */
export function karaoke() {
  const t = queue.current
  if (!t || !separable(t)) return false
  if (!partsOf(t)) return openMixer()
  if (mixing() && same(mixer.levels, KARAOKE)) turn(false)
  else mixAt([...KARAOKE])
}

// ---- what was taken apart ----

/** Deletes a song's parts, or everyone's. The songs stay. */
export async function forget(path: string | null = null) {
  const now = queue.current?.path
  if (open && (!path || path === now)) {
    turn(false)
    await last
    // (Windows won't delete a file mpv still has open)
    const id = mpv.tracks.find(isParts)?.id
    if (id) await cmd('audio-remove', String(id)).catch(() => {})
    open = ''
  }
  await invoke('stems_forget', { path }).then(reload, (e) => toast(why(e)))
}
/** Deletes what the separation learned: 168 MB. */
export const forgetModel = () => invoke('stems_forget_model').then(reload, (e) => toast(why(e)))
/** Saves parts of a song as a file, at these levels, into the downloads folder. */
export async function saveMix(s: Saved, levels: Levels, kind: string) {
  toast(tx('Saving…'))
  try {
    const file = await invoke<string>('stems_save', { path: s.path, levels: gains(levels), kind, dest: await downloadFolder() })
    remember([file], `${s.title} (${kind})`)
    toast(tx('Saved “{0}”.', `${s.title} (${kind})`), { label: tx('Show'), run: () => reveal(file) })
  } catch (e) {
    toast(why(e))
  }
}
