<script lang="ts">
  import { systemLanguage, tx } from '../lib/i18n.svelte'
  import { why } from '../lib/why'
  import { KEY_STORE, SHOWS_VIDEO, SYSTEM } from '../lib/os'
  import { tick } from 'svelte'
  import { ask, open, save } from '@tauri-apps/plugin-dialog'
  import { dateKey } from '../lib/recap'
  import { TRAY } from '../lib/desktop.svelte'
  import { invoke } from '@tauri-apps/api/core'
  import { openUrl } from '@tauri-apps/plugin-opener'
  import { reveal } from '../lib/open'
  import Icon from '../components/Icon.svelte'
  import { addFolder, lib, removeFolder, rescan } from '../lib/library.svelte'
  import { engine, mpv, OS, set } from '../lib/player.svelte'
  import { pickable } from '../lib/signal'
  import { settings } from '../lib/settings.svelte'
  import { nav, ui } from '../lib/nav.svelte'
  import Toggle from '../components/Toggle.svelte'
  import Slider from '../components/Slider.svelte'
  import LyricsSources from '../components/LyricsSources.svelte'
  import Providers from './Providers.svelte'
  import { NAV } from '../components/Sidebar.svelte'
  import { ACCENTS } from '../lib/appearance.svelte'
  import { FAMILIES, LIGHT, OBSIDIAN, presetOf, type Family, type Palette, type ThemeId } from '../lib/themes'
  import { connect, connectListenBrainz, finish, lastfm, leaveListenBrainz, listenbrainz, refresh } from '../lib/lastfm.svelte'
  import { defaultFolder } from '../lib/downloads.svelte'
  import { plural } from '../lib/format'
  import { LANGUAGES, languageName, targetFor } from '../lib/translate'
  import { installDictionary, learn } from '../lib/learn.svelte'
  import { forgetCovers } from '../lib/library.svelte'
  import { usePack } from '../lib/icons.svelte'
  import { discord } from '../lib/discord.svelte'
  import { queue } from '../lib/queue.svelte'
  import Artwork from '../components/Artwork.svelte'
  import { mb } from '../lib/format'
  import { forget, forgetModel, mixer } from '../lib/mixer.svelte'
  import { getVersion } from '@tauri-apps/api/app'
  import { checkUpdate, installUpdate, update } from '../lib/update.svelte'
  import { installPack, loadCatalog, mt, removePack } from '../lib/mt.svelte'
  import { mozCode, pairName } from '../lib/mt'
  import { shown as shownKeys } from '../lib/keys.svelte'

  let { tab = 'general' }: { tab?: string } = $props()

  const TABS = [
    ['general', 'General', 'Gear'], ['appearance', 'Appearance', 'PaintBrush'], ['playback', 'Playback', 'SpeakerHigh'],
    ['lyrics', 'Lyrics', 'Quotes'], ['providers', 'Accounts', 'UserCircle'], ['integrations', 'Integrations', 'LinkSimple'],
  ] as const
  const DENSITY = [['comfortable', 'Comfortable'], ['compact', 'Compact']] as const
  const PACKS = [['phosphor', 'Phosphor'], ['lucide', 'Lucide'], ['iconoir', 'Iconoir'], ['remix', 'Remix'], ['solar', 'Solar']] as const
  const SAMPLE: [string, string][] = [['House', 'regular'], ['Heart', 'fill'], ['Play', 'fill'], ['Shuffle', 'regular'], ['MagnifyingGlass', 'regular']]
  const CORNERS = [['square', 'Square', 0], ['subtle', 'Subtle', 0.5], ['rounded', 'Rounded', 1], ['round', 'Round', 1.75]] as const

  // ---- search: every tab's sections at once, with the rows that don't mention the query hidden ----
  let query = $state('')
  let page = $state<HTMLDivElement>()
  let field = $state<HTMLInputElement>()
  let empty = $state(false)
  const shown = (t: string) => !!query.trim() || tab === t
  const opened = ui.settingsSearch
  $effect(() => {
    if (ui.settingsSearch !== opened) field?.focus()
  })
  // shortcut: filters the rendered DOM by its text, which covers every row without a keyword list to maintain
  function filter(root: HTMLElement, q: string) {
    let any = false
    for (const sec of root.querySelectorAll<HTMLElement>('section')) {
      const title = sec.querySelector('h2')?.textContent?.toLowerCase() ?? ''
      const rows = [...sec.querySelectorAll<HTMLElement>('.row, .line, .src, .check, .theme, .corner, .pack, .prov')]
      const whole = !q || title.includes(q)
      let hit = whole
      for (const r of rows) {
        const on = whole || r.textContent!.toLowerCase().includes(q)
        r.hidden = !on
        hit ||= on
      }
      if (!rows.length) hit ||= sec.textContent!.toLowerCase().includes(q)
      sec.hidden = !hit
      any ||= hit
    }
    empty = !!q && !any
  }
  $effect(() => {
    const q = query.trim().toLowerCase()
    tab
    tick().then(() => page && filter(page, q))
  })
  const goTab = (t: string) => {
    query = ''
    nav.replace({ name: 'settings', tab: t })
  }

  // ---- appearance ----
  // the icon-pack previews need every pack, so they load once Appearance is open
  $effect(() => {
    if (shown('appearance')) for (const [p] of PACKS) usePack(p)
  })
  const preset = $derived(presetOf(settings.theme))
  const accent = $derived(settings.accent || preset?.accent || ACCENTS[0][1])
  let backdropError = $state('')
  async function pickBackdrop(to: string) {
    backdropError = ''
    if (to === 'new' || (to === 'picture' && !settings.backdropArt)) {
      const path = await open({ multiple: false, title: tx('Choose a background'), filters: [{ name: tx('Pictures'), extensions: ['jpg', 'jpeg', 'png', 'webp'] }] })
      if (typeof path === 'string') {
        try {
          settings.backdropArt = await invoke<string>('backdrop_set', { path })
          settings.backdrop = 'picture'
        } catch (e) {
          backdropError = why(e)
        }
      }
    } else settings.backdrop = to as typeof settings.backdrop
  }
  // live while the picker is dragged; saved (and made readable) when it closes
  const preview = (hex: string) => document.documentElement.style.setProperty('--accent', hex)
  const toggleNav = (id: string) =>
    (settings.hiddenNav = settings.hiddenNav.includes(id) ? settings.hiddenNav.filter((x) => x !== id) : [...settings.hiddenNav, id])
  const builtIn: [ThemeId, string, Palette][] = [['light', 'Light', LIGHT], ['dark', 'Obsidian', OBSIDIAN]]
  // a family's card shows its chosen variant, or its first one
  const shown_ = (f: Family) => f.variants.find((v) => v.id === settings.theme) ?? f.variants[0]

  let lbToken = $state('')

  // ---- library and downloads ----
  export async function pickFolder() {
    const dir = await open({ directory: true, multiple: false, title: tx('Add a music or video folder') })
    if (typeof dir === 'string') await addFolder(dir)
  }
  let fallback = $state('')
  defaultFolder().then((d) => (fallback = d))
  async function pickDownloads() {
    const d = await open({ directory: true, multiple: false, title: tx('Save downloads in') })
    if (typeof d === 'string') settings.downloadFolder = d
  }

  // ---- storage: the library's own data apart from what streaming leaves behind (lib.rs storage_usage) ----
  type Usage = { libraryArt: number; lyrics: number; streaming: number; tools: number; dictionary: number; languagePacks: number }
  let usage = $state<Usage | null>(null)
  const refreshUsage = () => invoke<Usage>('storage_usage').then((u) => (usage = u), () => (usage = null))
  $effect(() => {
    if (shown('general')) refreshUsage()
  })
  async function clearStreaming() {
    await invoke('clear_streaming_cache')
    forgetCovers()
    refreshUsage()
  }
  async function clearLyrics() {
    await invoke('clear_lyrics_cache')
    refreshUsage()
  }

  // ---- streaming (ytstream.rs): how fast a YouTube song starts from here ----
  const ENGINES: Record<string, string> = { VISIONOS: 'Qistara’s engine', IOS_PRODUCER: 'Qistara’s engine (second client)', 'yt-dlp': 'yt-dlp (fallback)' }
  let testing = $state(false)
  let streamTest = $state('')
  async function testStreaming() {
    testing = true
    streamTest = ''
    try {
      const r = await invoke<{ engine: string; resolveMs: number; firstByteMs: number; seekOk: boolean }>('ytstream_test', { want: engine.want })
      streamTest = tx('{0}: found in {1} ms, sound {2} ms later, {3}', tx(ENGINES[r.engine] ?? r.engine), r.resolveMs, r.firstByteMs, r.seekOk ? tx('seeking works') : tx('seeking refused (songs reopen through yt-dlp where they stop)'))
    } catch (e) {
      streamTest = tx('Couldn’t stream: {0}', e)
    } finally {
      testing = false
    }
  }

  // ---- backup (backup.rs) ----
  let backupNote = $state('')
  const BACKUP = [{ name: tx('Qistara backup'), extensions: ['qistara'] }]
  async function backUp() {
    const path = await save({ title: tx('Back up Qistara'), defaultPath: `Qistara ${dateKey(new Date())}.qistara`, filters: BACKUP })
    if (path) backupNote = await invoke('backup_save', { path }).then(() => `Saved to ${path}`, String)
  }
  async function restore() {
    const path = await open({ multiple: false, title: tx('Restore a backup'), filters: BACKUP })
    if (typeof path !== 'string') return
    try {
      const [lists, songs] = await invoke<[number, number]>('backup_check', { path })
      const text = tx('This replaces your playlists, history and settings with the backup’s: {0} and {1}. Qistara then restarts. What you have now is kept beside it, as library.db.before-restore.', plural(lists, 'playlist'), plural(songs, 'file'))
      if (await ask(text, { title: tx('Restore this backup?'), kind: 'warning', okLabel: tx('Restore'), cancelLabel: tx('Cancel') })) await invoke('backup_restore', { path })
    } catch (e) {
      backupNote = why(e)
    }
  }

  // ---- updates (update.svelte.ts) ----
  let version = $state('')
  getVersion().then((v) => (version = v), () => {})
  const ago = (t: number) => {
    const m = Math.round((Date.now() - t) / 60_000)
    return m < 1 ? tx('just now') : m < 60 ? tx('{0} min ago', m) : m < 1440 ? tx('{0} h ago', Math.round(m / 60)) : new Date(t).toLocaleDateString()
  }
  const updateStatus = $derived(
    !update.ready ? tx('This build can’t update itself: new versions are on the Releases page.')
    : update.installing ? (update.progress ? tx('Downloading… {0}', mb(update.progress[0]) + (update.progress[1] ? tx(' of {0}', mb(update.progress[1])) : '')) : tx('Starting the download…'))
    : update.error ? update.error
    : update.found ? tx('Qistara {0} is available.', update.found.version)
    : update.checking ? tx('Checking…')
    : update.checked ? tx('Up to date · checked {0}', ago(update.checked))
    : tx('Not checked yet'),
  )

  // ---- language packs for translating on this PC (mt.svelte.ts) ----
  let packPick = $state('')
  async function addPack() {
    const [from, to] = packPick.split('-')
    packPick = ''
    await installPack({ from, to }).catch(() => {})
    refreshUsage()
  }

  // ---- Japanese dictionary (optional download, japanese.rs) ----
  let dict = $state<{ installed: boolean; bytes: number } | null>(null)
  const refreshDict = () => invoke<{ installed: boolean; bytes: number }>('japanese_status').then((d) => (dict = d), () => (dict = null))
  $effect(() => {
    learn.dict
    if (shown('lyrics')) refreshDict()
  })
  async function removeDict() {
    await invoke('japanese_remove').catch((e) => (learn.error = why(e)))
    refreshDict()
  }

  // ---- Last.fm ----
  let key = $state('')
  let secret = $state('')
  async function saveKeys() {
    lastfm.error = ''
    try {
      await invoke('lastfm_set_keys', { key, secret })
      key = secret = ''
      await refresh()
    } catch (e) {
      lastfm.error = why(e)
    }
  }
  async function logout() {
    await invoke('lastfm_logout')
    lastfm.user = null
    lastfm.configured = false
  }
</script>

{#snippet mini(p: Palette)}
  <span class="mini" style:--b={p.bg} style:--b2={p.bg2} style:--t={p.text} style:--t3={p.text3} style:--a={p.accent}>
    <i class="m-side"><b></b><b></b><b></b></i>
    <i class="m-main"><b class="m-h"></b><b class="m-tile"></b><b class="m-tile"></b><b class="m-tile acc"></b></i>
    <i class="m-bar"><b></b></i>
  </span>
{/snippet}

<div class="page" bind:this={page}>
  <label class="find">
    <Icon name="MagnifyingGlass" size={14} weight="bold" />
    <input bind:this={field} bind:value={query} type="search" placeholder={tx('Search settings')} aria-label={tx('Search settings')} spellcheck="false"
      onkeydown={(e) => e.key === 'Escape' && ((query = ''), field?.blur())} />
    <kbd>{shownKeys('Ctrl+F')}</kbd>
  </label>

  <nav class="tabs" aria-label={tx('Settings sections')}>
    {#each TABS as [id, label, icon] (id)}
      <button class="press" aria-current={!query && tab === id ? 'page' : undefined} class:on={!query && tab === id} onclick={() => goTab(id)}><Icon name={icon} size={14} />{tx(label)}</button>
    {/each}
  </nav>

  {#if empty}<p class="t-sub none">{tx('No settings match “{0}”.', query.trim())}</p>{/if}

  {#if shown('general')}
    <section>
      <h2 class="t-h2">{tx('Language')}</h2>
      <div class="group">
        <label class="line"><span>{tx('Interface')}</span>
          <select bind:value={settings.language}>
            <option value="auto">{tx('Automatic ({0})', systemLanguage() === 'id' ? 'Bahasa Indonesia' : 'English')}</option>
            <option value="en">English</option>
            <option value="id">Bahasa Indonesia</option>
          </select>
        </label>
      </div>
    </section>

    <section>
      <h2 class="t-h2">{tx('Library')}</h2>
      <p class="t-sub">{tx('Qistara watches these folders and picks up new or changed files automatically. {0} in your library.', plural(lib.tracks.length, 'file'))}</p>
      <div class="group">
        {#each lib.folders as f (f)}
          <div class="line">
            <span class="ellipsis">{f}</span>
            <button class="icon-btn" aria-label={tx('Remove {0}', f)} title={tx('Remove from library (files stay on disk)')} onclick={() => removeFolder(f)}><Icon name="X" size={14} weight="bold" /></button>
          </div>
        {:else}
          <div class="line t-sub">{tx('No folders yet.')}</div>
        {/each}
      </div>
      <div class="actions">
        <button class="btn press" onclick={pickFolder}><Icon name="FolderSimplePlus" size={15} />{tx('Add Folder…')}</button>
        <button class="btn press" onclick={() => nav.root({ name: 'duplicates' })}>{tx('Find Duplicates…')}</button>
        <button class="btn press" onclick={rescan} disabled={!!lib.scan}><Icon name="ArrowsClockwise" size={15} />{lib.scan ? tx('Scanning…') : tx('Rescan')}</button>
      </div>
      {#if lib.error}<p class="err">{lib.error}</p>{/if}
    </section>

    <section>
      <h2 class="t-h2">{tx('Downloads')}</h2>
      <div class="group">
        <div class="line">
          <span class="txt"><span>{tx('Save downloads in')}</span><span class="hint ellipsis" title={settings.downloadFolder || fallback}>{settings.downloadFolder || fallback}</span></span>
          <span class="btns">
            {#if settings.downloadFolder}<button class="btn press" onclick={() => (settings.downloadFolder = '')}>{tx('Use Default')}</button>{/if}
            <button class="btn press" onclick={pickDownloads}><Icon name="FolderOpen" size={15} />{tx('Change…')}</button>
          </span>
        </div>
        <Toggle bind:checked={settings.downloadToLibrary} label={tx('Add downloads to the library')} hint={tx('New downloads appear with the rest of your music.')} />
      </div>
    </section>

    <section>
      <h2 class="t-h2">{tx('Storage')}</h2>
      <p class="t-sub">{tx('What streaming leaves behind is kept apart from your library, so it can be cleared without touching your music, playlists or settings.')}</p>
      <div class="group">
        <div class="line">
          <span class="txt"><span>{tx('Streaming cache')}</span><span class="hint">{tx('Covers and lyrics from your server and YT Music{0}', usage ? ` · ${mb(usage.streaming)}` : '')}</span></span>
          <button class="btn press" onclick={clearStreaming}>{tx('Clear')}</button>
        </div>
        <div class="line">
          <span class="txt"><span>{tx('Lyrics found online')}</span><span class="hint">{tx('For songs in your library; looked up again on the next play{0}', usage ? ` · ${mb(usage.lyrics)}` : '')}</span></span>
          <button class="btn press" onclick={clearLyrics}>{tx('Clear')}</button>
        </div>
        {#if mixer.saved.length}
          <div class="line">
            <span class="txt"><span>{tx('Separated songs')}</span><span class="hint">{tx('The parts the Mixer plays; the songs themselves stay')} · {plural(mixer.saved.length, 'song')} · {mb(mixer.saved.reduce((n, s) => n + s.bytes, 0))}</span></span>
            <button class="btn press" onclick={() => forget()}>{tx('Clear')}</button>
          </div>
        {/if}
        {#if mixer.model}
          <div class="line">
            <span class="txt"><span>{tx('Separation model')}</span><span class="hint">{tx('HTDemucs, for taking songs apart in the Mixer; fetched again when needed')} · {mb(168e6)}</span></span>
            <button class="btn press" onclick={forgetModel}>{tx('Remove')}</button>
          </div>
        {/if}
        <div class="line"><span class="txt"><span>{tx('Library artwork')}</span><span class="hint">{tx('Rebuilt from your files when needed{0}', usage ? ` · ${mb(usage.libraryArt)}` : '')}</span></span></div>
        <div class="line"><span class="txt"><span>{tx('Tools, dictionary and language packs')}</span><span class="hint">{tx('yt-dlp, ffmpeg, Deno; the Japanese dictionary; translation packs{0}', usage ? ` · ${mb(usage.tools + usage.dictionary + usage.languagePacks)}` : '')}</span></span></div>
      </div>
    </section>

    {#if TRAY}
      <section>
        <h2 class="t-h2">{tx('Closing the window')}</h2>
        <div class="group">
          <Toggle bind:checked={settings.closeToTray} label={tx('Keep playing in the {0}', OS === 'macos' ? tx('menu bar') : tx('tray'))} hint={tx('The music goes on after you close the window. Quit from the icon’s menu.')} />
        </div>
      </section>
    {/if}

    <section>
      <h2 class="t-h2">{tx('Backup')}</h2>
      <p class="t-sub">{tx('One file with your playlists, favorites, ratings, play history, saved YouTube songs and settings. It has no music and no sign-ins in it.')}</p>
      <div class="actions">
        <button class="btn press" onclick={backUp}>{tx('Back Up…')}</button>
        <button class="btn press" onclick={restore}>{tx('Restore…')}</button>
      </div>
      {#if backupNote}<p class="t-sub note" role="status">{backupNote}</p>{/if}
    </section>

    <section>
      <h2 class="t-h2">{tx('Updates')}</h2>
      <div class="group">
        <div class="line">
          <span class="txt"><span>Qistara {version}</span><span class="hint" class:bad={!!update.error} aria-live="polite">{updateStatus}</span></span>
          <span class="btns">
            {#if update.found}<button class="btn primary press" disabled={update.installing} onclick={installUpdate}>{tx('Install and Restart')}</button>{/if}
            <button class="btn press" disabled={!update.ready || update.checking || update.installing} onclick={() => checkUpdate()}>{tx('Check Now')}</button>
          </span>
        </div>
        {#if update.found?.notes}<div class="notes">{update.found.notes}</div>{/if}
        <Toggle bind:checked={settings.autoUpdate} label={tx('Check for updates automatically')} hint={tx('Once a day, from Qistara’s releases on GitHub. Nothing is downloaded until you choose Install.')} />
        <div class="line">
          <span class="txt"><span>{tx('Log')}</span><span class="hint">{tx('What went wrong, for a bug report. It stays on this computer until you send it.')}</span></span>
          <button class="btn press" onclick={() => invoke<string>('log_file').then(reveal)}>{tx('Show Log')}</button>
        </div>
      </div>
    </section>
  {/if}

  {#if shown('appearance')}
    <section>
      <h2 class="t-h2">{tx('Theme')}</h2>
      <div class="themes" role="radiogroup" aria-label={tx('Theme')}>
        <button class="theme press" role="radio" aria-checked={settings.theme === 'auto'} onclick={() => (settings.theme = 'auto')}>
          <span class="shot">{@render mini(OBSIDIAN)}<span class="half">{@render mini(LIGHT)}</span></span>
          <span class="name">{tx('Automatic')}</span>
        </button>
        {#each builtIn as [id, label, p] (id)}
          <button class="theme press" role="radio" aria-checked={settings.theme === id} onclick={() => (settings.theme = id)}>
            <span class="shot">{@render mini(p)}</span>
            <span class="name">{tx(label)}</span>
          </button>
        {/each}
        {#each FAMILIES as f (f.id)}
          {@const cur = shown_(f)}
          {@const on = f.variants.some((v) => v.id === settings.theme)}
          <div class="theme fam">
            <button class="press pick" role="radio" aria-checked={on} aria-label="{f.label} {f.variants.length > 1 ? cur.label : ''}" title={f.note} onclick={() => (settings.theme = cur.id)}>
              <span class="shot">{@render mini(cur)}</span>
            </button>
            {#if f.variants.length > 1}
              <select class="variant" value={cur.id} aria-label={tx('{0} variant', f.label)} onchange={(e) => (settings.theme = e.currentTarget.value)}>
                {#each f.variants as v (v.id)}<option value={v.id}>{f.label} · {v.label}</option>{/each}
              </select>
            {:else}
              <span class="name">{f.label}</span>
            {/if}
          </div>
        {/each}
      </div>
      <div class="group">
        <div class="line">
          <span>{tx('Accent colour')}</span>
          <div class="swatches" role="radiogroup" aria-label={tx('Accent colour')}>
            {#each ACCENTS as [name, hex], i (hex)}
              <button class="sw press" role="radio" style:--c={hex} aria-label={tx(name)} title={tx(name)} aria-checked={accent === hex} onclick={() => (settings.accent = i || preset ? hex : '')}></button>
            {/each}
            <label class="sw custom" title={tx('Custom colour')} class:on={!ACCENTS.some(([, h]) => h === accent) && accent !== preset?.accent}>
              <input type="color" value={accent} aria-label={tx('Custom accent colour')} oninput={(e) => preview(e.currentTarget.value)} onchange={(e) => (settings.accent = e.currentTarget.value)} />
            </label>
          </div>
        </div>
        {#if preset && settings.accent}<div class="line"><span>{tx('Accent')}</span><button class="btn press" onclick={() => (settings.accent = '')}>{tx("Use the Theme's Own")}</button></div>{/if}
        <Toggle bind:checked={settings.adaptiveTheme} label={tx('Adaptive theme')} hint={tx("The whole window takes on the colours of what's playing, dark or light as your theme is. With nothing playing, or a grey cover, your theme comes back.")} />
        <Toggle bind:checked={settings.matchArtwork} disabled={settings.adaptiveTheme} label={tx('Adaptive accent')} hint={settings.adaptiveTheme ? tx('Part of the adaptive theme while it is on.') : tx("Takes the accent from the cover of what's playing; grey covers keep your accent.")} />
      </div>
    </section>

    <section>
      <h2 class="t-h2">{tx('Corners')}</h2>
      <p class="t-sub">{tx("Buttons, cards and artwork inside Qistara. The window's own corners follow your system.")}</p>
      <div class="corners" role="radiogroup" aria-label={tx('Corners')}>
        {#each CORNERS as [id, label, k] (id)}
          <button class="corner press" role="radio" aria-checked={settings.corners === id} onclick={() => (settings.corners = id)}>
            <span class="c-box"><i style:border-top-left-radius="{14 * k}px"></i></span>
            <span class="name">{tx(label)}</span>
          </button>
        {/each}
      </div>
    </section>

    <section>
      <h2 class="t-h2">{tx('Icon pack')}</h2>
      <div class="packs" role="radiogroup" aria-label={tx('Icon pack')}>
        {#each PACKS as [id, label] (id)}
          <button class="pack press" role="radio" aria-checked={settings.iconPack === id} onclick={() => (settings.iconPack = id)}>
            <span class="p-box">{#each SAMPLE as [n, w] (n)}<Icon name={n} pack={id} weight={w} size={15} />{/each}</span>
            <span class="name">{tx(label)}</span>
          </button>
        {/each}
      </div>
    </section>

    <section>
      <h2 class="t-h2">{tx('Text')}</h2>
      <div class="group">
        <label class="line">
          <span>{tx('Font')}</span>
          <select bind:value={settings.font}>
            <option value="inter">Inter</option>
            <option value="system">{OS === 'windows' ? tx('Segoe UI (Windows)') : tx('System font')}</option>
          </select>
        </label>
        <label class="line">
          <span>{tx('Text size')}</span>
          <select bind:value={settings.zoom}>
            {#each [0.9, 1, 1.1, 1.25] as z (z)}<option value={z}>{Math.round(z * 100)}%</option>{/each}
          </select>
        </label>
        <div class="line">
          <span>{tx('Rows')}</span>
          <div class="seg" role="radiogroup" aria-label={tx('Row density')}>
            {#each DENSITY as [v, label] (v)}
              <button role="radio" aria-checked={settings.density === v} class:on={settings.density === v} onclick={() => (settings.density = v)}>{tx(label)}</button>
            {/each}
          </div>
        </div>
      </div>
    </section>

    <section>
      <h2 class="t-h2">{tx('Window')}</h2>
      <div class="group">
        {#if OS === 'windows'}<Toggle bind:checked={() => !settings.solidChrome, (v) => (settings.solidChrome = !v)} label={tx('Blur window')} hint={tx('Lets the Windows Mica material show through the sidebar and bars.')} />{/if}
        <Toggle bind:checked={settings.blurUi} label={tx('Blur UI')} hint={tx('Frosted bars, menus and popovers. Off makes them solid.')} />
        <Toggle bind:checked={() => settings.playerBar === 'card', (v) => (settings.playerBar = v ? 'card' : 'bar')} label={tx('Floating player bar')} hint={tx('Sets the player apart from the window’s edges, as a rounded card.')} />
      </div>
    </section>

    <section>
      <h2 class="t-h2">{tx('Background')}</h2>
      <div class="group">
        <label class="line"><span>{tx('Behind the app')}</span>
          <select value={settings.backdrop} onchange={async (e) => { const el = e.currentTarget; await pickBackdrop(el.value); el.value = settings.backdrop }}>
            <option value="">{tx('The theme only')}</option>
            <option value="cover">{tx('The playing cover, blurred')}</option>
            <option value="picture">{settings.backdropArt ? tx('Your picture') : tx('A picture of yours…')}</option>
          </select>
        </label>
        {#if settings.backdrop === 'picture'}<div class="line"><span>{tx('Picture')}</span><button class="btn press" onclick={() => pickBackdrop('new')}>{tx('Change…')}</button></div>{/if}
        {#if settings.backdrop}
          <div class="line"><span>{tx('Visible')}</span><span class="dim"><Slider label={tx('How visible the background is')} value={(1 - settings.backdropDim) * 100} max={50} live onchange={(v) => (settings.backdropDim = 1 - v / 100)} /></span></div>
        {/if}
      </div>
      {#if backdropError}<p class="err">{backdropError}</p>{/if}
    </section>

    <section>
      <h2 class="t-h2">{tx('Sidebar items')}</h2>
      <div class="group checks">
        {#each NAV.flatMap((g) => g.items).filter((i) => i.id !== 'providers') as it (it.id)}
          <label class="check"><input type="checkbox" checked={!settings.hiddenNav.includes(it.id)} onchange={() => toggleNav(it.id)} />{tx(it.label)}</label>
        {/each}
      </div>
    </section>
  {/if}

  {#if shown('playback')}
    <section>
      <h2 class="t-h2">{tx('Audio')}</h2>
      <p class="t-sub">{tx("Bit-perfect mode sends every sample to your DAC untouched: {0} at the file's own sample rate and bit depth, with nothing in between. Volume then controls your device directly.", OS === 'windows' ? tx('WASAPI exclusive output') : OS === 'macos' ? tx('CoreAudio hog mode') : tx('ALSA straight to the device (pick a “hw:” device below)'))}</p>
      <div class="group">
        <Toggle bind:checked={settings.bitPerfect} label={tx('Bit-Perfect mode')} hint={tx("Exclusive access to the output device. Other apps can't play sound while Qistara plays.")} />
        <Toggle bind:checked={settings.soundCheck} disabled={settings.bitPerfect} label={tx('Sound Check')} hint={settings.bitPerfect ? tx('Changes levels, so it is off in Bit-Perfect mode.') : tx('Plays songs at a similar loudness using ReplayGain tags.')} />
        <Toggle bind:checked={settings.passthrough} label={tx('Bitstream to AV receiver')} hint={tx('Sends Dolby TrueHD, Atmos, DTS-HD MA, AC-3 and DTS untouched over HDMI or S/PDIF. Only turn on if a receiver decodes them.')} />
        <div class="line"><span>{tx('Equalizer')}</span><button class="btn press" onclick={() => nav.root({ name: 'eq' })}>{tx('Open Equalizer')}</button></div>
      </div>
    </section>

    <section>
      <h2 class="t-h2">{tx('Output')}</h2>
      <div class="group">
        <label class="line">
          <span>{tx('Audio device')}</span>
          <select value={mpv.device} onchange={(e) => set('audio-device', e.currentTarget.value)}>
            {#each mpv.devices.filter((d) => pickable(OS, d.name)) as d (d.name)}
              <option value={d.name}>{d.name === 'auto' ? tx('System default') : d.description}</option>
            {/each}
          </select>
        </label>
      </div>
    </section>

    <section>
      <h2 class="t-h2">{tx('Video')}</h2>
      {#if !SHOWS_VIDEO}<p class="t-sub">{tx('On {0}, videos play their sound for now: the picture comes in a later version.', SYSTEM)}</p>{/if}
      <div class="group">
        <Toggle bind:checked={settings.hwdec} label={tx('Hardware decoding')} hint={tx('Decodes on your GPU. Output is identical; turn off only if a file shows glitches.')} />
      </div>
    </section>

    <section>
      <h2 class="t-h2">{tx('Streaming')}</h2>
      <p class="t-sub">{tx('YouTube and YT Music play from Qistara’s own streaming engine: it asks YouTube for a song or video directly and fetches the next songs ahead, so they start at once. What it can’t open plays through yt-dlp instead.')}</p>
      <div class="group">
        <Toggle bind:checked={settings.skipTalk} label={tx('Skip what isn’t music')} hint={tx('Jumps over talking, sketches and sponsors in music videos, using data from SponsorBlock (sponsor.ajay.app). It’s asked for a group of about 90 videos at a time, so it doesn’t learn which one you play.')} />
        <div class="line">
          <span class="txt"><span>{tx('Test streaming')}</span><span class="hint" aria-live="polite">{testing ? tx('Testing…') : streamTest || tx('Times how long a song takes to be found and to start sounding, and checks seeking in it')}</span></span>
          <button class="btn press" onclick={testStreaming} disabled={testing}>{tx('Test')}</button>
        </div>
      </div>
    </section>
  {/if}

  {#if shown('lyrics')}
    <section>
      <h2 class="t-h2">{tx('Lyrics sources')}</h2>
      <p class="t-sub">{tx('Asked from the top until one has lyrics. Online sources get only the title, artist, album and length (YT Music only a YouTube song’s video id); what they find is kept on this PC.')}</p>
      <div class="group">
        <Toggle bind:checked={settings.preferWordSync} label={tx('Prefer word-synced lyrics')} hint={tx('Keeps asking further down the list for lyrics timed word by word, and falls back to line-synced ones.')} />
      </div>
      <p class="t-sub sub2">{tx('Priority · drag a row, or focus its grip and press ↑/↓')}</p>
      <div class="group"><LyricsSources /></div>
    </section>

    <section>
      <h2 class="t-h2">{tx('Translation')}</h2>
      <div class="group">
        <Toggle bind:checked={settings.translateLyrics} label={tx('Translate lyrics')} hint={tx('Shows a translation under each line. Google gets only the lyric lines; on this PC nothing is sent. Translations are cached.')} />
        <label class="line">
          <span>{tx('Translate to')}</span>
          <select bind:value={settings.lyricsLanguage}>
            <option value="">{tx('{0} ({1} language)', languageName(targetFor(navigator.language)), SYSTEM)}</option>
            {#each LANGUAGES as [code, name] (code)}<option value={code}>{name}</option>{/each}
          </select>
        </label>
        <label class="line">
          <span class="txt"><span>{tx('Translate with')}</span><span class="hint">{tx("On this PC uses language packs from Mozilla (Firefox's translator), downloaded once.")}</span></span>
          <select bind:value={settings.translateEngine}>
            <option value="auto">{tx('Google, then this PC when Google is busy')}</option>
            <option value="google">{tx('Google Translate (online)')}</option>
            <option value="local">{tx('This PC only (offline)')}</option>
          </select>
        </label>
        {#if settings.translateEngine !== 'google'}
          <label class="line">
            <span class="txt"><span>{tx('Lyrics are in')}</span><span class="hint">{tx('For translating on this PC; Qistara recognises it by itself.')}</span></span>
            <select bind:value={settings.translateFrom}>
              <option value="">{tx('Recognise automatically')}</option>
              {#each LANGUAGES as [code, name] (code)}<option value={mozCode(code)}>{name}</option>{/each}
            </select>
          </label>
        {/if}
      </div>
      {#if settings.translateEngine !== 'google'}
        <h3 class="sub">{tx('Language packs')}</h3>
        <div class="group">
          {#each mt.installed as p (p.from + p.to)}
            <div class="line">
              <span class="txt"><span>{pairName(p)}</span><span class="hint">{mb(p.bytes)}</span></span>
              <button class="btn press" onclick={() => removePack(p)}>{tx('Remove')}</button>
            </div>
          {:else}
            <p class="line hint">{tx('None yet. Lyrics that need one offer it, or add one here.')}</p>
          {/each}
          <div class="line">
            {#if mt.installing}
              <span class="txt"><span>{tx('Downloading {0}…', mt.installing)}</span><span class="hint">{Math.round(mt.progress * 100)}%</span></span>
            {:else if mt.catalog}
              <select bind:value={packPick} aria-label={tx('Language pack to add')}>
                <option value="">{tx('Add a language pack…')}</option>
                {#each mt.catalog.filter((c) => !mt.installed.some((i) => i.from === c.from && i.to === c.to)) as c (c.from + c.to)}
                  <option value="{c.from}-{c.to}">{pairName(c)} · {mb(c.bytes)}</option>
                {/each}
              </select>
              <button class="btn primary press" disabled={!packPick} onclick={addPack}>{tx('Download')}</button>
            {:else}
              <span class="txt"><span>{tx('Add a language pack')}</span><span class="hint">{tx('Lists what Mozilla offers: about 100 pairs, each to or from English.')}</span></span>
              <button class="btn press" onclick={() => loadCatalog().catch((e) => (mt.error = why(e)))}>{tx('Show Packs')}</button>
            {/if}
          </div>
          {#if mt.error}<p class="line hint bad">{mt.error}</p>{/if}
        </div>
      {/if}
    </section>

    <section>
      <h2 class="t-h2">{tx("Qur'an")}</h2>
      <div class="group">
        <label class="line">
          <span class="txt"><span>{tx('Language')}</span><span class="hint">{tx("Qur'an mode's labels, surah names (Kemenag spelling in Indonesian) and word meanings")}</span></span>
          <select bind:value={settings.quranLang}>
            <option value="auto">{tx('Same as the interface')}</option>
            <option value="en">{tx('English')}</option>
            <option value="id">Bahasa Indonesia</option>
          </select>
        </label>
      </div>
    </section>

    <section>
      <h2 class="t-h2">{tx('Learn mode')}</h2>
      <div class="group">
        <div class="line">
          <span>{tx('Japanese dictionary')} <span class="t-sub">{learn.dict === 'installing' ? tx('installing…') : dict?.installed ? tx('installed, {0}', mb(dict.bytes)) : tx('not installed: needed for readings and word forms')}</span></span>
          {#if dict?.installed}<button class="btn press" onclick={removeDict}>{tx('Remove')}</button>
          {:else}<button class="btn press" disabled={learn.dict === 'installing'} onclick={installDictionary}>{tx('Install (12 MB)')}</button>{/if}
        </div>
      </div>
    </section>
  {/if}

  {#if shown('providers')}
    <div class="providers"><Providers embedded /></div>
  {/if}

  {#if shown('integrations')}
    <section>
      <h2 class="t-h2">Discord</h2>
      <div class="dc-wrap">
        <div class="dc" aria-label={tx('How it looks on Discord')}>
          <span class="dc-head">{tx('Listening to Qistara')}</span>
          <div class="dc-body">
            <Artwork art={discord.cover ?? queue.current?.art} size="76px" radius="8px" shadow={false} />
            <div class="dc-txt">
              <b class="ellipsis">{queue.current?.title ?? tx('Song title')}</b>
              <span class="ellipsis">{queue.current ? tx('by {0}', queue.current.artist || tx('Unknown artist')) : tx('by Artist')}</span>
              <span class="ellipsis">{queue.current?.album || tx('Album')}</span>
            </div>
          </div>
          <span class="dc-btn">{tx('Get Qistara')}</span>
        </div>
      </div>
      <div class="group">
        <Toggle bind:checked={settings.discord} disabled={!discord.ready} label={tx('Show on Discord')} hint={discord.ready ? tx('Your Discord profile says what you play, while it plays. Only the title, artist, album and times go to the Discord app on this PC.') : tx("Discord isn't set up in this build: release builds carry Qistara's Discord application.")} />
      </div>
      <p class="t-sub sub2">{tx('Local files')}</p>
      <div class="group">
        <Toggle bind:checked={settings.discordLocalArt} disabled={!settings.discord} label={tx('Artwork for local files')} hint={tx("Discord can't see your files, so this looks the album up on MusicBrainz (artist and album only) and shows its Cover Art Archive picture. Off: the Qistara logo.")} />
      </div>
    </section>

    <section>
      <h2 class="t-h2">Last.fm</h2>
      {#if lastfm.user}
        <div class="line group"><span>{tx('Scrobbling as')} <b>{lastfm.user}</b>{#if lastfm.pending} {tx('· {0} waiting to send', lastfm.pending)}{/if}</span><button class="btn press" onclick={logout}>{tx('Disconnect')}</button></div>
      {:else if lastfm.configured}
        <p class="t-sub">{tx('Approve Qistara on Last.fm in your browser, then come back and finish.')}</p>
        <div class="actions">
          <button class="btn primary press" onclick={connect}>{tx('Connect to Last.fm…')}</button>
          {#if lastfm.waiting}<button class="btn press" onclick={finish}>{tx("I've Approved It")}</button>{/if}
          <button class="btn press" onclick={logout}>{tx('Use Different Keys')}</button>
        </div>
      {:else}
        <p class="t-sub">{tx("Scrobbles each song once you've heard half of it (or 4 minutes). Uses your own free API account:")}
          <button class="link" onclick={() => openUrl('https://www.last.fm/api/account/create')}>{tx('create one at last.fm/api')}</button>{tx(", then paste the key and shared secret. They're stored in {0}.", KEY_STORE)}</p>
        <div class="keys">
          <input bind:value={key} placeholder={tx('API key')} aria-label={tx('Last.fm API key')} spellcheck="false" />
          <input bind:value={secret} type="password" placeholder={tx('Shared secret')} aria-label={tx('Last.fm shared secret')} spellcheck="false" />
          <button class="btn press" onclick={saveKeys} disabled={!key || !secret}>{tx('Save')}</button>
        </div>
      {/if}
      {#if lastfm.error}<p class="err">{lastfm.error}</p>{/if}
    </section>

    <section>
      <h2 class="t-h2">ListenBrainz</h2>
      {#if listenbrainz.user}
        <div class="line group"><span>{tx('Sending listens as')} <b>{listenbrainz.user}</b>{#if listenbrainz.pending} {tx('· {0} waiting to send', listenbrainz.pending)}{/if}</span><button class="btn press" onclick={leaveListenBrainz}>{tx('Disconnect')}</button></div>
      {:else}
        <p class="t-sub">{tx('The open, free alternative to Last.fm. Copy your user token from')}
          <button class="link" onclick={() => openUrl('https://listenbrainz.org/settings/')}>{tx('listenbrainz.org/settings')}</button> {tx("and paste it here. It's stored in {0}.", KEY_STORE)}</p>
        <div class="keys">
          <input bind:value={lbToken} type="password" placeholder={tx('User token')} aria-label={tx('ListenBrainz user token')} spellcheck="false" />
          <button class="btn press" onclick={() => connectListenBrainz(lbToken).then(() => (lbToken = ''))} disabled={!lbToken || listenbrainz.busy}>{tx('Connect')}</button>
        </div>
      {/if}
      {#if listenbrainz.error}<p class="err">{listenbrainz.error}</p>{/if}
    </section>
  {/if}
</div>

<style>
  .page { max-width: 720px; margin: 0 auto; }
  .find {
    display: flex; align-items: center; gap: 8px; height: 34px; padding: 0 10px 0 12px; margin-bottom: 12px;
    border-radius: var(--r-lg); background: var(--fill-2); color: var(--text-2);
  }
  .find:focus-within { box-shadow: 0 0 0 2px var(--accent); background: var(--bg); }
  .find input { flex: 1; min-width: 0; height: 100%; border: 0; background: none; outline: none; color: var(--text); }
  .find input::-webkit-search-cancel-button { display: none; }
  .find:focus-within kbd { display: none; }
  kbd { font: 600 10px var(--font); color: var(--text-2); border: 1px solid var(--sep); border-radius: var(--r-xs); padding: 1px 4px; }
  .tabs { display: flex; flex-wrap: wrap; justify-content: center; gap: 2px; margin-bottom: 26px; }
  .tabs button {
    display: inline-flex; align-items: center; gap: 6px; height: 28px; padding: 0 10px; border-radius: var(--r);
    font-weight: 550; color: var(--text-2); transition: background-color 120ms, color 120ms;
  }
  .tabs button:hover { color: var(--text); background: var(--fill); }
  .tabs button.on { color: var(--text); background: var(--fill-2); }
  .none { text-align: center; margin: 24px 0; }
  section { margin-bottom: 32px; }
  h2 { margin: 0 0 4px; }
  p { margin: 0 0 12px; }
  h2 + .group, h2 + .themes { margin-top: 10px; }
  .group { border-radius: var(--r-lg); background: var(--fill); overflow: hidden; }
  .line { display: flex; align-items: center; justify-content: space-between; gap: 12px; min-height: 42px; padding: 4px 8px 4px 14px; border-bottom: 1px solid var(--sep); }
  .line:last-child { border-bottom: 0; }
  .txt { display: grid; gap: 2px; min-width: 0; }
  .hint { font-size: 12px; color: var(--text-2); }
  .btns { display: flex; gap: 8px; flex: none; }
  .hint.bad { color: var(--signal-veil); }
  h3.sub { margin: 16px 0 8px; font-size: 12px; font-weight: 650; color: var(--text-2); }
  p.line { margin: 0; }
  .notes { max-height: 180px; overflow: auto; padding: 10px 14px; border-bottom: 1px solid var(--sep); font-size: 12.5px; line-height: 1.5; color: var(--text-2); white-space: pre-wrap; }
  .dim { width: 160px; }
  .actions { display: flex; gap: 10px; margin-top: 12px; }
  .btn:disabled { opacity: 0.6; }
  select { max-width: 60%; padding: 4px 8px; border-radius: var(--r-sm); border: 1px solid var(--sep); background: var(--bg-2); color: var(--text); }
  .err { color: var(--signal-veil); margin-top: 10px; }
  .keys { display: grid; grid-template-columns: 1fr 1fr auto; gap: 8px; }
  .keys input { height: 30px; padding: 0 10px; border-radius: var(--r); border: 1px solid var(--sep); background: var(--bg-2); color: var(--text); min-width: 0; }
  .link { color: var(--accent); text-decoration: underline; text-underline-offset: 2px; }
  .seg { display: flex; padding: 2px; border-radius: var(--r); background: var(--fill-2); }
  .seg button { height: 26px; padding: 0 12px; border-radius: var(--r-sm); font-size: 12px; font-weight: 550; color: var(--text-2); }
  .seg button.on { background: var(--bg); color: var(--text); box-shadow: 0 1px 2px rgba(0, 0, 0, 0.12); }
  .swatches { display: flex; flex-wrap: wrap; gap: 8px; padding: 6px 0; }
  .sw { width: 22px; height: 22px; border-radius: 50%; background: var(--c); box-shadow: inset 0 0 0 1px rgba(0, 0, 0, 0.12); }
  .sw[aria-checked='true'], .sw.custom.on { outline: 2px solid var(--c, var(--accent)); outline-offset: 2px; }
  .sw.custom { position: relative; overflow: hidden; background: conic-gradient(#ff4d4d, #ffd60a, #30d158, #0a84ff, #bf5af2, #ff4d4d); }
  .sw.custom input { position: absolute; inset: -6px; width: 34px; height: 34px; opacity: 0; cursor: default; }
  .sub2 { margin: 16px 0 6px; font-weight: 600; }
  .checks { display: grid; grid-template-columns: repeat(auto-fill, minmax(160px, 1fr)); gap: 2px 12px; padding: 10px 14px; }
  .check { display: flex; align-items: center; gap: 8px; height: 26px; }
  .check input { accent-color: var(--accent); }

  /* theme and corner cards: a little window in each theme */
  .packs { display: grid; grid-template-columns: repeat(auto-fill, minmax(118px, 1fr)); gap: 14px 12px; margin-top: 10px; }
  .pack { display: grid; gap: 7px; justify-items: center; }
  .p-box {
    display: flex; align-items: center; justify-content: center; gap: 8px; width: 100%; height: 44px; border-radius: var(--r-lg);
    background: var(--fill); color: var(--text); box-shadow: 0 0 0 1px var(--sep); transition: box-shadow 160ms var(--ease-out);
  }
  [aria-checked='true'] > .p-box { box-shadow: 0 0 0 2px var(--accent), 0 0 0 4px color-mix(in srgb, var(--accent) 25%, transparent); }
  .themes, .corners { display: grid; grid-template-columns: repeat(auto-fill, minmax(124px, 1fr)); gap: 14px 12px; margin-bottom: 14px; }
  .theme, .corner { display: grid; gap: 7px; justify-items: center; }
  .dc-wrap { display: grid; place-items: center; padding: 18px; border-radius: var(--r-lg); border: 1px solid var(--sep); margin: 10px 0 12px; }
  .dc { display: grid; gap: 8px; width: min(360px, 100%); padding: 12px; border-radius: 10px; background: #232428; color: #dbdee1; }
  .dc-head { font-size: 12px; color: #b5bac1; }
  .dc-body { display: flex; gap: 12px; align-items: center; min-width: 0; }
  .dc-txt { display: grid; gap: 2px; min-width: 0; font-size: 12.5px; color: #b5bac1; }
  .dc-txt b { color: #f2f3f5; font-size: 14px; }
  .dc-btn { display: grid; place-items: center; height: 32px; border-radius: 4px; background: #4e5058; color: #fff; font-size: 13px; font-weight: 600; }
  .pick { display: block; width: 100%; border-radius: var(--r); }
  .variant { max-width: 100%; height: 22px; padding: 0 4px; border: 0; border-radius: var(--r-sm); background: transparent; color: var(--text-2); font: inherit; font-size: 12px; text-align: center; cursor: pointer; }
  .variant:hover, .variant:focus-visible { background: var(--fill); color: var(--text); }
  .shot, .c-box {
    position: relative; display: block; width: 100%; aspect-ratio: 16 / 10; border-radius: var(--r-lg); overflow: hidden;
    box-shadow: 0 0 0 1px var(--sep); transition: box-shadow 160ms var(--ease-out);
  }
  [aria-checked='true'] > .shot, [aria-checked='true'] > .c-box { box-shadow: 0 0 0 2px var(--accent), 0 0 0 4px color-mix(in srgb, var(--accent) 25%, transparent); }
  .name { font-size: 12px; color: var(--text-2); }
  [aria-checked='true'] > .name { color: var(--text); font-weight: 600; }
  .half { position: absolute; inset: 0; clip-path: polygon(0 0, 100% 0, 0 100%); }
  .mini { position: absolute; inset: 0; display: grid; grid-template-columns: 26% 1fr; grid-template-rows: 1fr 18%; background: var(--b); }
  .mini i { display: flex; gap: 4px; padding: 6px; }
  .mini b { display: block; border-radius: 2px; background: var(--t3); opacity: 0.55; }
  .m-side { grid-row: 1 / 3; flex-direction: column; background: var(--b2); }
  .m-side b { height: 3px; width: 70%; }
  .m-main { flex-wrap: wrap; align-content: flex-start; }
  .m-h { width: 60%; height: 4px; flex: 0 0 60%; background: var(--t) !important; opacity: 0.8 !important; }
  .m-tile { width: 26%; aspect-ratio: 1; }
  .m-tile.acc { background: var(--a) !important; opacity: 1 !important; }
  .m-bar { grid-column: 2; align-items: center; background: var(--b2); }
  .m-bar b { height: 3px; width: 40%; margin: 0 auto; background: var(--a); opacity: 1; }
  .c-box { background: var(--fill); }
  .c-box i { position: absolute; left: 28%; top: 30%; right: -1px; bottom: -1px; border: 2px solid var(--text-2); border-right: 0; border-bottom: 0; }
  .providers { margin-bottom: 32px; }
</style>
