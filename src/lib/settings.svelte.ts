// Audio settings, saved in the library database. Bit-perfect is the default.
import { untrack } from 'svelte'
import { invoke } from '@tauri-apps/api/core'
import { mpv, onMpvEvent, set } from './player.svelte'
import { queue } from './queue.svelte'
import { kvLoad, kvSet } from './persist'
import type { AudioQ, VideoQ } from './downloads.svelte'
import { normalizeSources } from './lyricsources'
import { RENAMED, type ThemeId } from './themes'
import { lang, systemLanguage, type Language } from './i18n.svelte'

// lyricsLanguage '' = the Windows display language
// quranTranslations: ids from quran.svelte.ts TRANSLATIONS, shown under each ayah
const defaults = {
  bitPerfect: true, soundCheck: false, passthrough: false, hwdec: true, translateLyrics: false, lyricsLanguage: '', learnLyrics: false,
  // quranLang: what Qur'an mode speaks and the language of word meanings ('auto' = the interface's)
  quranTranslations: ['kemenag'] as string[], quranTranslit: true, quranLang: 'auto' as 'auto' | 'en' | 'id',
  // Settings › Lyrics: where lyrics come from, in order; preferWordSync keeps asking for word timing
  lyricsSources: normalizeSources(undefined), preferWordSync: false,
  // Appearance (appearance.svelte.ts): accent '' = the default brass; zoom scales the whole UI
  // adaptiveTheme: the whole palette follows the cover of what's playing (matchArtwork: the accent only)
  theme: 'auto' as ThemeId, accent: '', matchArtwork: false, adaptiveTheme: false, zoom: 1,
  corners: 'rounded' as 'square' | 'subtle' | 'rounded' | 'round', blurUi: true,
  iconPack: 'phosphor' as 'phosphor' | 'lucide' | 'iconoir' | 'remix' | 'solar',
  density: 'comfortable' as 'comfortable' | 'compact', solidChrome: false, font: 'inter' as 'inter' | 'system',
  // playerBar 'card': set apart from the window's edges. backdrop: the playing cover, or a picture of yours (its name in
  // the art cache), behind the app; backdropDim: how much of the theme lies over it
  playerBar: 'bar' as 'bar' | 'card', backdrop: '' as '' | 'cover' | 'picture', backdropArt: '', backdropDim: 0.8,
  // the sidebar: places left out, folded to icons (Ctrl+B), and the library's pages listed under it
  hiddenNav: [] as string[], rail: false, libraryOpen: false,
  // the interface's language (i18n.svelte.ts); 'auto' = the system's
  language: 'auto' as 'auto' | Language,
  // your own keys for shortcuts (shortcuts.ts): its keys there → yours, '' = none
  keys: {} as Record<string, string>,
  // Discord Rich Presence (discord.svelte.ts): off until turned on; local covers looked up on MusicBrainz
  discord: false, discordLocalArt: false,
  // YouTube sign-in: '' guest, 'account' (signed in in Qistara's window, account.svelte.ts), 'firefox' (its
  // cookies), or the path of a cookies.txt file. ytQuality 'premium': signed-in songs through yt-dlp, for
  // Premium's 256 kbps audio (they start a little later). ytVideo: the tallest picture YouTube videos play in
  ytCookies: '', ytQuality: 'standard' as 'standard' | 'premium', ytVideo: 1080 as 480 | 720 | 1080 | 1440 | 2160,
  // Downloads: the folder ('' = Music/Qistara Downloads), video or audio and the quality of each, and whether
  // new downloads join the library
  downloadFolder: '', downloadKind: 'audio' as 'audio' | 'video', downloadVideo: '1080' as VideoQ, downloadAudio: 'original' as AudioQ,
  downloadToLibrary: true,
  // skip what isn't the song in YouTube's music videos, as SponsorBlock marks it (skip.svelte.ts); it asks that service
  skipTalk: false,
  // Settings › General: closing the window leaves Qistara playing in the tray (desktop.svelte.ts)
  closeToTray: false,
  // Settings › General › Updates: look for a new version once a day (update.svelte.ts)
  autoUpdate: true,
  // lyrics translation (translate.svelte.ts): Google, this PC (mt.svelte.ts), or Google then this PC when it's busy;
  // translateFrom: the lyrics' language for translating on this PC ('' = recognise it)
  translateEngine: 'auto' as 'google' | 'local' | 'auto', translateFrom: '',
}
type Settings = typeof defaults

export const settings = $state<Settings>({ ...defaults })
// nothing is saved or applied until the stored values are in, so they are never overwritten by defaults
const state = $state({ loaded: false })
/** Settles once the stored settings are in. */
export const settingsLoaded = kvLoad<Partial<Settings> & { onlineLyrics?: boolean; downloadPreset?: string }>('settings').then((v) => {
  if (v) Object.assign(settings, v)
  // the one "Find lyrics online" switch became the source list
  settings.lyricsSources = normalizeSources(v?.lyricsSources, v?.onlineLyrics)
  delete (settings as { onlineLyrics?: boolean }).onlineLyrics
  // 0.3's four download presets became video/audio with a quality each
  const presets: Record<string, readonly ['audio' | 'video', string]> = {
    audioOriginal: ['audio', 'original'], audioMp3: ['audio', 'mp3-320'], video1080: ['video', '1080'], videoBest: ['video', 'best'],
  }
  const old = presets[v?.downloadPreset ?? '']
  if (old) {
    settings.downloadKind = old[0]
    if (old[0] === 'video') settings.downloadVideo = old[1] as VideoQ
    else settings.downloadAudio = old[1] as AudioQ
  }
  delete (settings as { downloadPreset?: string }).downloadPreset
  // 0.4 gave the themes Qistara's own names
  settings.theme = RENAMED[settings.theme] ?? settings.theme
  state.loaded = true
})

const PASSTHROUGH = 'ac3,eac3,dts,dts-hd,truehd'

let lastExclusive: boolean | null = null

/** Pushes the settings into mpv. Bit-perfect: exclusive output, unity gain, no Sound Check. */
export async function applyAudio() {
  const s = settings
  await set('audio-exclusive', s.bitPerfect ? 'yes' : 'no')
  // mpv drops the output device on this change and doesn't always reopen it (seen with EQ
  // filters active), so reopen the current file in place: a short blip, never silence
  if (lastExclusive !== null && lastExclusive !== s.bitPerfect) await queue.reload()
  lastExclusive = s.bitPerfect
  await set('replaygain', levelled() ? 'album' : 'no')
  await level()
  await set('audio-spdif', s.passthrough ? PASSTHROUGH : '')
  await set('hwdec', s.hwdec ? 'auto-safe' : 'no')
  if (s.bitPerfect) await set('volume', 100)
}

const levelled = () => !settings.bitPerfect && settings.soundCheck
/** Sound Check for a YouTube song, which has no tags that say its level (mpv.rs mpv_level). */
const level = () => invoke('mpv_level', { path: levelled() ? (mpv.path ?? '') : '' }).catch((e) => console.warn('Sound Check:', e))
onMpvEvent((e) => e.event === 'file-loaded' && levelled() && level())

/** Volume lives on the device in bit-perfect mode, so the samples are never scaled. */
export const volume = () => (settings.bitPerfect ? (mpv.aoVolume ?? 100) : mpv.volume)
export const setVolume = (v: number) => set(settings.bitPerfect ? 'ao-volume' : 'volume', Math.round(v))

let target: number | null = null
let settle: ReturnType<typeof setTimeout>
/** Steps the volume; quick repeats (wheel, held key) build on the last request, since mpv reports it back later. */
export function nudgeVolume(by: number) {
  target = Math.min(100, Math.max(0, (target ?? volume()) + by))
  setVolume(target)
  clearTimeout(settle)
  settle = setTimeout(() => (target = null), 400)
}

$effect.root(() => {
  $effect(() => {
    lang.now = settings.language === 'auto' ? systemLanguage() : settings.language
    document.documentElement.lang = lang.now
  })
  $effect(() => {
    const snapshot = $state.snapshot(settings)
    if (state.loaded) save(snapshot)
  })
  // only what mpv is told: an accent or a zoom has nothing to do with the sound
  $effect(() => {
    void [settings.bitPerfect, settings.soundCheck, settings.passthrough, settings.hwdec]
    if (mpv.ready && state.loaded) untrack(applyAudio)
  })
})

/** Saves at once, then at most every 0.4 s while a slider is dragged; the last value always. */
let saved = 0
let later: ReturnType<typeof setTimeout>
function save(snapshot: Settings) {
  clearTimeout(later)
  const wait = saved + 400 - Date.now()
  if (wait > 0) return void (later = setTimeout(() => save(snapshot), wait))
  saved = Date.now()
  void kvSet('settings', snapshot)
}
