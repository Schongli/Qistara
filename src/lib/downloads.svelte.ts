// Downloads with yt-dlp (ytdlp.rs): the tools, the jobs with their progress, and what was saved before.
import { tx } from './i18n.svelte'
import { isUnder } from './paths'
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { audioDir, join } from '@tauri-apps/api/path'
import { addFolder, lib, type Track } from './library.svelte'
import { toast } from './nav.svelte'
import { kvLoad, kvSet } from './persist'
import { settings } from './settings.svelte'
import { why } from './why'

// What a download keeps (ytdlp.rs Choice): video up to a height, or audio as published or as MP3.
export type VideoQ = 'best' | '2160' | '1440' | '1080' | '720' | '480' | '360' | '240'
export type AudioQ = 'original' | 'm4a' | 'mp3-320' | 'mp3-192' | 'mp3-128'
export type Choice = { kind: 'video'; quality: VideoQ } | { kind: 'audio'; quality: AudioQ }
export const VIDEO_Q: VideoQ[] = ['best', '2160', '1440', '1080', '720', '480', '360', '240']
export const AUDIO_Q: { id: AudioQ; label: string; hint: string }[] = [
  { id: 'original', label: 'Original', hint: 'The best audio as published (Opus or AAC), not re-encoded.' },
  { id: 'm4a', label: 'M4A', hint: 'AAC as published, not re-encoded: plays on every device.' },
  { id: 'mp3-320', label: 'MP3 320', hint: 'Converted to MP3 at 320 kbps.' },
  { id: 'mp3-192', label: 'MP3 192', hint: 'Converted to MP3 at 192 kbps.' },
  { id: 'mp3-128', label: 'MP3 128', hint: 'Converted to MP3 at 128 kbps: small files.' },
]
export const videoLabel = (q: VideoQ) => (q === 'best' ? tx('Best') : `${q}p`)
export const needsFfmpeg = (c: Choice) => c.kind === 'audio' && c.quality.startsWith('mp3')
/** The choice saved in Settings, which quick downloads use too. */
export const savedChoice = (): Choice =>
  settings.downloadKind === 'video' ? { kind: 'video', quality: settings.downloadVideo } : { kind: 'audio', quality: settings.downloadAudio }
/** "1080p MKV", "MP3 320 kbps", "Original audio": the Download button's summary. */
export function choiceLabel(c: Choice, ffmpeg: boolean): string {
  if (c.kind === 'video') return `${videoLabel(c.quality)} ${ffmpeg ? 'MKV' : 'video'}`
  if (c.quality === 'original') return tx('Original audio')
  if (c.quality === 'm4a') return tx('M4A audio')
  return `MP3 ${c.quality.slice(4)} kbps`
}

/** What one link offers (ytdlp.rs Probe): the sizes under the quality chips. */
export interface Probe {
  title: string
  uploader: string
  duration: number | null
  top: number | null
  thumbnail: string | null
  video: [VideoQ, number | null][]
  audio: [AudioQ, number | null][]
}
export const probe = (url: string) => invoke<Probe>('download_probe', { url, cookies: ytCookies() })

/** A server's song to keep as a file (server_files.rs). */
interface Wanted { path: string; artist: string; album: string; title: string; disc: number | null; track: number | null }

export interface Job {
  id: number
  urls: string[]
  /** songs from your server instead of links */
  songs?: Wanted[]
  choice: Choice
  /** a link to a song in a playlist takes the whole playlist */
  whole: boolean
  dest: string
  status: 'queued' | 'running' | 'failed' | 'cancelled'
  percent: number | null
  /** a playlist: which of how many */
  nth: [number, number] | null
  eta: string
  title: string
  files: string[]
  error: string
}
type Progress = { id: number; status: Job['status'] | 'done'; percent?: number; eta?: string; title?: string; nth?: [number, number]; file?: string; error?: string }

/** Something that was downloaded: its files, to play them or find their folder. */
export interface Saved { id: number; title: string; files: string[] }
/** How many of them are remembered. */
const KEPT = 200

export const dl = $state({
  jobs: [] as Job[],
  // newest first, kept between runs
  saved: [] as Saved[],
  // js: the JavaScript runtime YouTube uses; ffmpegDownload: false on macOS (Homebrew instead)
  tools: null as null | { ytdlp: string | null; ffmpeg: string | null; js: string | null; ffmpeg_download: boolean },
  installing: '' as '' | Tool,
  updating: false,
  toolDone: 0,
  toolTotal: 0,
  error: '',
})

// a job that fails at once can report before download_add's own answer is here
const early = new Map<number, Progress>()
listen<Progress>('download-progress', ({ payload }) => progress(payload))
function progress(p: Progress) {
  const j = dl.jobs.find((x) => x.id === p.id)
  if (!j) return void early.set(p.id, p)
  if (p.percent !== undefined) j.percent = p.percent
  if (p.eta !== undefined) j.eta = p.eta
  if (p.title) j.title = p.title
  if (p.nth) j.nth = p.nth
  if (p.file) j.files.push(p.file)
  if (p.error) j.error = why(p.error)
  if (p.status !== 'running' && p.status !== 'queued') keep(j)
  // what failed or was stopped stays in the list, to try again
  if (p.status === 'done') dl.jobs = dl.jobs.filter((x) => x !== j)
  else j.status = p.status
}
/** Whether anything is being downloaded or waits its turn. */
export const waiting = () => dl.jobs.filter((j) => j.status === 'queued' || j.status === 'running').length

let savedLoaded = false
kvLoad<Saved[]>('downloads').then((v) => {
  dl.saved = [...dl.saved, ...(v ?? [])]
  savedLoaded = true
}, () => {})
const saveSaved = () => savedLoaded && kvSet('downloads', $state.snapshot(dl.saved))

const parts = (path: string) => path.split(/[\\/]/)
/** A song by its title; the songs of a playlist by their folder, which has its name (ytdlp.rs args). */
export const savedName = (files: string[], title: string) =>
  (files.length > 1 ? parts(files[0]).at(-2) : '') || title || parts(files[0]).at(-1)!.replace(/\.[^.]+$/, '')

const keep = (j: Job) => j.files.length && remember($state.snapshot(j.files), j.title)
/** Puts files at the top of what was saved. */
export function remember(files: string[], title: string) {
  dl.saved = [{ id: Date.now(), title: savedName(files, title), files }, ...dl.saved.filter((s) => s.files.join() !== files.join())].slice(0, KEPT)
  saveSaved()
}
/** Takes one out of the list of what was downloaded, or all: the files stay. */
export function forget(s?: Saved) {
  dl.saved = s ? dl.saved.filter((x) => x.id !== s.id) : []
  saveSaved()
}
listen<{ tool: string; done: number; total: number }>('tool-progress', ({ payload }) => {
  dl.toolDone = payload.done
  dl.toolTotal = payload.total
})

export async function refreshTools() {
  dl.tools = await invoke('tools_status')
}

export type Tool = 'ytdlp' | 'ffmpeg' | 'deno'

export async function install(tool: Tool) {
  dl.error = ''
  dl.installing = tool
  dl.toolDone = dl.toolTotal = 0
  try {
    await invoke('tool_install', { tool })
    // YouTube playback picks up the new runtime (mpv.rs builds the hook's options)
    if (tool === 'deno') await invoke('mpv_ytdl_sign_in', { cookies: settings.ytCookies }).catch(() => {})
    await refreshTools()
  } catch (e) {
    dl.error = why(e)
  } finally {
    dl.installing = ''
  }
}

export async function updateYtdlp() {
  dl.error = ''
  dl.updating = true
  try {
    toast(await invoke<string>('ytdlp_update'))
    await refreshTools()
  } catch (e) {
    dl.error = why(e)
  } finally {
    dl.updating = false
  }
}

export const defaultFolder = async () => join(await audioDir(), 'Qistara Downloads')
/** Where downloads go: the folder picked in Downloads, kept in settings, or the default. */
export const downloadFolder = async () => settings.downloadFolder || defaultFolder()

const inLibrary = (dir: string) => lib.folders.some((f) => isUnder(dir, f))

/** A link to a song that also names the playlist it was opened from (a mix is hundreds of songs): it takes the song,
 *  unless you ask for them all. */
export const songInList = (url: string) => /[?&]list=/.test(url) && (/[?&]v=/.test(url) || /\/\/youtu\.be\/[\w-]/.test(url))

/** Queues one job for all the links. The folder joins the library once the job is in (download_add
 *  creates it); its rescan picks up whatever is already saved, the watcher the rest. */
export async function add(urls: string[], choice: Choice, dest: string, addToLibrary: boolean, whole = !urls.some(songInList)) {
  await enter({ urls, choice, whole, dest }, addToLibrary, () => invoke<number>('download_add', { urls, choice, whole, dest, cookies: ytCookies() }))
}

async function enter(job: Pick<Job, 'urls' | 'songs' | 'choice' | 'whole' | 'dest'>, addToLibrary: boolean, start: () => Promise<number>) {
  const { dest } = job
  dl.error = ''
  try {
    const id = await start()
    dl.jobs = [{ id, ...job, status: 'queued', percent: null, nth: null, eta: '', title: '', files: [], error: '' }, ...dl.jobs]
    const said = early.get(id)
    early.clear()
    if (said) progress(said)
    if (addToLibrary && !inLibrary(dest)) await addFolder(dest)
  } catch (e) {
    dl.error = why(e)
  }
}

/** Downloads a failed or cancelled job's links again, as they were chosen. */
export async function retry(j: Job) {
  dl.jobs = dl.jobs.filter((x) => x.id !== j.id)
  if (j.songs) return keepSongs($state.snapshot(j.songs), j.dest, false)
  await add($state.snapshot(j.urls), $state.snapshot(j.choice), j.dest, false, j.whole)
}

export const cancel = (id: number) => invoke('download_cancel', { id })
export const cancelAll = () => dl.jobs.forEach((j) => (j.status === 'queued' || j.status === 'running') && cancel(j.id))
export const clearFinished = () => (dl.jobs = dl.jobs.filter((j) => j.status === 'queued' || j.status === 'running'))

/** "Download" from a track's menu: the format and quality last chosen in Downloads, into its folder. */
export async function quickDownload(urls: string[]) {
  await add(urls, savedChoice(), await downloadFolder(), settings.downloadToLibrary)
  toast(dl.error || (urls.length > 1 ? tx('Downloading {0} songs…', urls.length) : tx('Downloading…')))
}

const keepSongs = (songs: Wanted[], dest: string, addToLibrary: boolean) =>
  enter({ urls: [], songs, choice: savedChoice(), whole: false, dest }, addToLibrary, () => invoke<number>('server_download', { songs, dest }))

/** "Download" for songs of your server: their files as the server has them, into the downloads folder. */
export async function downloadSongs(tracks: Track[]) {
  const songs = tracks.map(({ path, albumArtist, artist, album, title, disc, track }) => ({ path, artist: albumArtist || artist, album, title, disc, track }))
  await keepSongs(songs, await downloadFolder(), settings.downloadToLibrary)
  toast(dl.error || (songs.length > 1 ? tx('Downloading {0} songs…', songs.length) : tx('Downloading…')))
}

/** Settings › YouTube sign-in, as ytdlp.rs takes it. */
export const ytCookies = () =>
  settings.ytCookies === 'firefox' || settings.ytCookies === 'account'
    ? { kind: settings.ytCookies }
    : settings.ytCookies
      ? { kind: 'file', path: settings.ytCookies }
      : null
