<script lang="ts">
  import { tx } from '../lib/i18n.svelte'
  import { withKeys } from '../lib/keys.svelte'
  import { OS } from '../lib/os'
  import { getCurrentWindow } from '@tauri-apps/api/window'
  import { open } from '@tauri-apps/plugin-dialog'
  import Icon from './Icon.svelte'
  import Slider from './Slider.svelte'
  import Caps from './Caps.svelte'
  import { cmd, mpv, playing, seek, set, togglePause, type MpvTrack } from '../lib/player.svelte'
  import { queue } from '../lib/queue.svelte'
  import { menu, openMenu, type MenuItem } from '../lib/menu.svelte'
  import { nudgeVolume, setVolume, volume } from '../lib/settings.svelte'
  import { time } from '../lib/format'
  import { videoId } from '../lib/youtube.svelte'
  import { hasVideo, linkFor, mv, nudge, toggleVideo } from '../lib/musicvideo.svelte'

  const win = getCurrentWindow()
  let fullscreen = $state(false)
  let idle = $state(false)
  let info = $state(false)
  let toast = $state('')
  let timer: ReturnType<typeof setTimeout>

  const t = $derived(queue.current)
  // mpv would name a YouTube video, its sound and its captions after the streaming engine's addresses
  const youtube = $derived(!!t && !!videoId(t))
  const duration = $derived(mpv.duration || t?.duration || 0)
  const audio = $derived(mpv.tracks.filter((x) => x.type === 'audio'))
  const subs = $derived(mpv.tracks.filter((x) => x.type === 'sub'))
  const video = $derived(mpv.tracks.find((x) => x.type === 'video' && x.selected))
  const loopA = $derived(typeof mpv.abA === 'number' ? mpv.abA : null)
  const loopB = $derived(typeof mpv.abB === 'number' ? mpv.abB : null)
  // mpv reports the default as "-1.000000" (or "no"); any positive ratio is an override
  const aspectSet = $derived(parseFloat(mpv.aspect) > 0)

  // controls step away after 2.5 s without the pointer moving, unless paused or a menu is open
  function wake() {
    idle = false
    clearTimeout(timer)
    timer = setTimeout(() => (idle = !mpv.pause && !menu.open && !info), 2500)
  }
  $effect(() => {
    if (mpv.pause) idle = false
  })
  // subtitles move up out of the way while the controls show (int options go through `set` as text)
  $effect(() => {
    cmd('set', 'sub-margin-y', idle ? '22' : '96').catch(() => {})
  })
  wake()

  async function toggleFullscreen() {
    fullscreen = !(await win.isFullscreen())
    await win.setFullscreen(fullscreen)
  }
  function say(msg: string) {
    toast = msg
    setTimeout(() => toast === msg && (toast = ''), 1600)
  }
  const label = (x: MpvTrack, i: number) =>
    [youtube && x.type === 'audio' ? '' : x.title, x.lang?.toUpperCase(), x.codec?.toUpperCase(), x['demux-channel-count'] && `${x['demux-channel-count']}ch`]
      .filter(Boolean).join(' · ') || tx('Track {0}', i + 1)
  const check = (on: boolean, s: string) => `${on ? '✓' : ' '}  ${s}`

  const audioMenu = (e: MouseEvent) =>
    openMenu(e, audio.map((x, i) => ({ label: check(x.selected, label(x, i)), action: () => cmd('set', 'aid', String(x.id)) })))

  const subMenu = (e: MouseEvent) =>
    openMenu(e, [
      { label: check(!subs.some((x) => x.selected), tx('Off')), action: () => cmd('set', 'sid', 'no') },
      ...subs.map((x, i): MenuItem => ({ label: check(x.selected, label(x, i) + (x.external && !youtube ? ' (file)' : '')), action: () => cmd('set', 'sid', String(x.id)) })),
      'sep',
      { label: tx('Add Subtitle File…'), action: addSub },
      { label: tx('Delay −0.1 s  (now {0} s)', mpv.subDelay.toFixed(1)), action: () => set('sub-delay', +(mpv.subDelay - 0.1).toFixed(2)) },
      { label: tx('Delay +0.1 s'), action: () => set('sub-delay', +(mpv.subDelay + 0.1).toFixed(2)) },
      { label: tx('Reset Delay'), action: () => set('sub-delay', 0), disabled: !mpv.subDelay },
      'sep',
      { label: tx('Larger Text'), action: () => set('sub-scale', +(mpv.subScale + 0.1).toFixed(2)) },
      { label: tx('Smaller Text'), action: () => set('sub-scale', Math.max(0.3, +(mpv.subScale - 0.1).toFixed(2))) },
    ])

  const speeds = [0.5, 0.75, 1, 1.25, 1.5, 1.75, 2]
  const speedMenu = (e: MouseEvent) =>
    openMenu(e, speeds.map((s) => ({ label: check(Math.abs(mpv.speed - s) < 0.01, s === 1 ? tx('Normal') : `${s}×`), action: () => set('speed', s) })))

  const aspects: [string, string][] = [['-1', 'Original'], ['16:9', '16:9'], ['4:3', '4:3'], ['21:9', '21:9'], ['2.35:1', '2.35:1'], ['1:1', '1:1']]
  const aspectOf = (v: string) => { const [a, b] = v.split(':').map(Number); return (a / b).toFixed(3) }
  const aspectMenu = (e: MouseEvent) =>
    openMenu(e, [
      ...aspects.map(([v, l]): MenuItem => ({ label: check(v === '-1' ? !aspectSet : aspectSet && aspectOf(v) === parseFloat(mpv.aspect).toFixed(3), l), action: () => set('video-aspect-override', v) })),
      'sep',
      { label: check(mpv.panscan > 0, tx('Zoom to Fill')), action: () => set('panscan', mpv.panscan > 0 ? 0 : 1) },
    ])

  const chapterMenu = (e: MouseEvent) =>
    openMenu(e, mpv.chapters.map((c, i) => ({ label: check(mpv.chapter === i, `${time(c.time)}  ${c.title ?? tx('Chapter {0}', i + 1)}`), action: () => cmd('set', 'chapter', String(i)) })))

  async function addSub() {
    const f = await open({ multiple: false, filters: [{ name: tx('Subtitles'), extensions: ['srt', 'ass', 'ssa', 'vtt', 'sub', 'sup', 'idx'] }] })
    if (typeof f === 'string') await cmd('sub-add', f, 'select')
  }
  async function shot() {
    await cmd('screenshot', 'video')
    say(tx('Screenshot saved to Pictures{0}Qistara', OS === 'windows' ? '\\' : '/'))
  }
  async function abLoop() {
    await cmd('ab-loop')
    say(loopA === null ? tx('Loop start set') : loopB === null ? tx('Looping A–B') : tx('Loop cleared'))
  }
  async function close() {
    if (fullscreen) await win.setFullscreen((fullscreen = false))
    await queue.stop()
  }

  function keys(e: KeyboardEvent) {
    if ((e.target as HTMLElement).closest('input, select, textarea')) return
    wake()
    const k = e.key
    if (k === 'ArrowRight' && !e.ctrlKey) seek(mpv.time + (e.shiftKey ? 30 : 5))
    else if (k === 'ArrowLeft' && !e.ctrlKey) seek(Math.max(0, mpv.time - (e.shiftKey ? 30 : 5)))
    else if (k === 'ArrowUp') nudgeVolume(5)
    else if (k === 'ArrowDown') nudgeVolume(-5)
    else if (k === 'f' || k === 'F11') toggleFullscreen()
    else if (k === 'Escape' && fullscreen) toggleFullscreen()
    else if (k === 'm') set('mute', !mpv.mute)
    else if (k === 'v') cmd('cycle', 'sub')
    else if (k === 'b') cmd('cycle', 'audio')
    else if (k === '[') set('speed', Math.max(0.25, +(mpv.speed - 0.25).toFixed(2)))
    else if (k === ']') set('speed', Math.min(4, +(mpv.speed + 0.25).toFixed(2)))
    else if (k === '=') set('speed', 1)
    else if (k === '.') cmd('frame-step')
    else if (k === ',') cmd('frame-back-step')
    else if (k === 'l') abLoop()
    else if (k === 'i') info = !info
    else if (k === 's' && e.ctrlKey) shot()
    else return
    e.preventDefault()
    e.stopPropagation()
  }
</script>

<svelte:window onkeydown={keys} />

<div class="video" class:idle role="application" aria-label={tx('Video player')} onpointermove={wake}>
  <!-- click pauses, double-click toggles full screen (two pauses cancel out) -->
  <!-- scrolling over the picture changes the volume, like VLC -->
  <div
    class="surface"
    role="presentation"
    onclick={togglePause}
    ondblclick={toggleFullscreen}
    onwheel={(e) => { e.preventDefault(); wake(); nudgeVolume((-e.deltaY / 100) * 5) }}
  ></div>

  <header class="top" data-tauri-drag-region>
    <button class="icon-btn press" aria-label={tx('Close video')} onclick={close}><Icon name="CaretLeft" size={20} weight="bold" /></button>
    <div class="title ellipsis" data-tauri-drag-region>{youtube ? t?.title : (mpv.title ?? t?.title)}</div>
    {#if !fullscreen}<Caps light />{/if}
  </header>

  {#if toast}<div class="toast" role="status">{toast}</div>{/if}

  {#if info}
    <div class="info" role="dialog" aria-label={tx('Media info')}>
      <h3>{tx('Media Info')}</h3>
      <dl>
        <dt>{youtube ? tx('From') : tx('File')}</dt><dd class="ellipsis">{t?.path.replace('ytdl://', '')}</dd>
        <dt>{tx('Container')}</dt><dd>{mpv.container ?? '—'}</dd>
        {#if mpv.video}
          <dt>{tx('Video')}</dt><dd>{mpv.videoCodec ?? video?.codec} · {mpv.video.w}×{mpv.video.h}{mpv.fps ? tx(' · {0} fps', mpv.fps.toFixed(3).replace(/\.?0+$/, '')) : ''}</dd>
          <dt>{tx('Pixels')}</dt><dd>{mpv.video.pixelformat}{mpv.video.gamma ? ` · ${mpv.video.gamma}` : ''}{mpv.video.primaries ? ` · ${mpv.video.primaries}` : ''}</dd>
          <dt>{tx('Decoder')}</dt><dd>{mpv.hwdec && mpv.hwdec !== 'no' ? tx('Hardware ({0})', mpv.hwdec) : tx('Software')}</dd>
          {#if mpv.videoBitrate}<dt>{tx('Bitrate')}</dt><dd>{tx('{0} Mb/s', (mpv.videoBitrate / 1e6).toFixed(1))}</dd>{/if}
        {/if}
        <dt>{tx('Subtitles')}</dt><dd>{subs.find((x) => x.selected) ? label(subs.find((x) => x.selected)!, 0) : tx('Off ({0} available)', subs.length)}{mpv.subDelay ? ` · ${mpv.subDelay.toFixed(1)} s` : ''}</dd>
        <dt>{tx('Audio')}</dt><dd>{mpv.codec?.toUpperCase() ?? '—'}{mpv.audioIn ? tx(' · {0} kHz · {1} ch', mpv.audioIn.samplerate / 1000, mpv.audioIn['channel-count']) : ''}{mpv.audioOut?.format.startsWith('spdif') ? tx(' · bitstream') : ''}</dd>
      </dl>
    </div>
  {/if}

  <footer class="bottom">
    <div class="scrub">
      <span class="tm">{time(mpv.time)}</span>
      <div class="bar">
        <!-- a file on this computer follows the pointer; each of a stream's seeks is fetched, so it waits for the release -->
        <Slider label={tx('Seek')} value={mpv.time} max={duration} live={!t || t.id > 0} tip={time} onchange={seek} />
        {#each mpv.chapters as c, i (i)}
          {#if i > 0 && duration}<span class="tick" style:left="{(c.time / duration) * 100}%"></span>{/if}
        {/each}
        {#if loopA !== null && duration}
          <span class="loop" style:left="{(loopA / duration) * 100}%" style:width="{(((loopB ?? mpv.time) - loopA) / duration) * 100}%"></span>
        {/if}
      </div>
      <span class="tm">-{time(duration - mpv.time)}</span>
    </div>
    <div class="row">
      <div class="group">
        <button class="icon-btn press" aria-label={tx('Previous')} onclick={() => queue.prev()}><Icon name="SkipBack" size={18} weight="fill" /></button>
        <button class="icon-btn press" aria-label={tx('Back 10 seconds')} onclick={() => seek(Math.max(0, mpv.time - 10))}><Icon name="ClockCounterClockwise" size={20} /></button>
        <button class="icon-btn press play ring" class:loading={mpv.loading} aria-busy={mpv.loading} aria-label={playing() ? tx('Pause') : tx('Play')} onclick={togglePause}>
          {#if !playing()}<Icon name="Play" size={26} weight="fill" />{:else}<Icon name="Pause" size={26} weight="fill" />{/if}
        </button>
        <button class="icon-btn press" aria-label={tx('Forward 10 seconds')} onclick={() => seek(mpv.time + 10)}><Icon name="ClockClockwise" size={20} /></button>
        <button class="icon-btn press" aria-label={tx('Next')} onclick={() => queue.next()}><Icon name="SkipForward" size={18} weight="fill" /></button>
        <div class="vol"><Icon name="SpeakerHigh" size={16} /><Slider label={tx('Volume')} value={volume()} max={100} live wheel={5} onchange={setVolume} /></div>
      </div>
      <div class="group">
        {#if queue.current && queue.current.id > 0 && linkFor(queue.current) && mv.showing}
          {@const off = linkFor(queue.current)!.offset}
          <div class="sync" role="group" aria-label={tx('Music video sync')} title={tx('When the video has an intro, the song starts later')}>
            <button class="icon-btn press" aria-label={tx('Song earlier')} onclick={() => nudge(-0.1)}>−</button>
            <button class="val" aria-label={tx('Reset the sync')} onclick={() => nudge(null)}>{tx('Sync {0}{1} s', off > 0 ? '+' : '', off.toFixed(1))}</button>
            <button class="icon-btn press" aria-label={tx('Song later')} onclick={() => nudge(0.1)}>+</button>
          </div>
        {/if}
        {#if hasVideo(queue.current)}<button class="icon-btn press" aria-label={tx('Hide video')} title={withKeys('Hide video', 'Ctrl+Shift+V')} onclick={() => toggleVideo()}><Icon name="FilmStrip" size={19} /></button>{/if}
        {#if mpv.chapters.length}<button class="icon-btn press" aria-label={tx('Chapters')} onclick={chapterMenu}><Icon name="ListNumbers" size={19} /></button>{/if}
        <button class="icon-btn press" aria-label={tx('Audio track')} onclick={audioMenu} disabled={audio.length < 2}><Icon name="Waveform" size={19} /></button>
        <button class="icon-btn press" class:on={subs.some((x) => x.selected)} aria-label={tx('Subtitles')} onclick={subMenu}><Icon name="Subtitles" size={19} /></button>
        <button class="icon-btn press" class:on={mpv.speed !== 1} aria-label={tx('Playback speed')} onclick={speedMenu}><Icon name="Gauge" size={19} />{#if mpv.speed !== 1}<span class="spd">{mpv.speed}×</span>{/if}</button>
        <button class="icon-btn press" class:on={loopA !== null} aria-label={tx('A-B loop')} onclick={abLoop}><Icon name="Repeat" size={18} /></button>
        <button class="icon-btn press" class:on={aspectSet || mpv.panscan > 0} aria-label={tx('Aspect ratio')} onclick={aspectMenu}><Icon name="Crop" size={19} /></button>
        <button class="icon-btn press" aria-label={tx('Screenshot')} onclick={shot}><Icon name="Camera" size={19} /></button>
        <button class="icon-btn press" class:on={info} aria-label={tx('Media info')} onclick={() => (info = !info)}><Icon name="Info" size={19} /></button>
        <button class="icon-btn press" aria-label={fullscreen ? tx('Exit full screen') : tx('Full screen')} onclick={toggleFullscreen}>
          {#if fullscreen}<Icon name="CornersIn" size={19} />{:else}<Icon name="CornersOut" size={19} />{/if}
        </button>
      </div>
    </div>
  </footer>
</div>

<style>
  .video { position: fixed; inset: 0; z-index: 40; color: #fff; }
  .video.idle { cursor: none; }
  .surface { position: absolute; inset: 0; }
  .top, .bottom { position: absolute; left: 0; right: 0; transition: opacity 260ms var(--ease-out), transform 260ms var(--ease-out); }
  .idle .top, .idle .bottom { opacity: 0; pointer-events: none; }
  .idle .top { transform: translateY(-6px); }
  .idle .bottom { transform: translateY(6px); }
  /* the native video layer can't be blurred from the webview, so a scrim keeps controls legible */
  .top { top: 0; height: 64px; display: flex; align-items: center; gap: 8px; padding: 0 150px 14px 12px; background: linear-gradient(rgba(0, 0, 0, 0.62), transparent); }
  .title { font-weight: 600; font-size: 14px; text-shadow: 0 1px 2px rgba(0, 0, 0, 0.5); }
  .bottom { bottom: 0; padding: 40px 24px 16px; background: linear-gradient(transparent, rgba(0, 0, 0, 0.72)); }
  .scrub { display: flex; align-items: center; gap: 10px; }
  .tm { font-size: 11.5px; font-variant-numeric: tabular-nums; width: 52px; color: rgba(255, 255, 255, 0.8); }
  .tm:first-child { text-align: right; }
  .bar { position: relative; flex: 1; }
  .bar :global(.track) { background: rgba(255, 255, 255, 0.25); }
  .bar :global(.fill) { background: #fff; }
  .tick { position: absolute; top: 6px; width: 2px; height: 4px; margin-left: -1px; background: rgba(0, 0, 0, 0.55); pointer-events: none; }
  .loop { position: absolute; top: 3px; height: 10px; border-radius: 3px; background: color-mix(in srgb, var(--accent) 50%, transparent); pointer-events: none; }
  .row { display: flex; justify-content: space-between; align-items: center; margin-top: 8px; }
  .group { display: flex; align-items: center; gap: 4px; }
  .icon-btn { color: rgba(255, 255, 255, 0.86); width: 36px; height: 36px; }
  .icon-btn:hover { background: rgba(255, 255, 255, 0.14); color: #fff; }
  .icon-btn.on { color: #fff; background: rgba(255, 255, 255, 0.2); }
  .icon-btn:disabled { opacity: 0.35; background: none; }
  .play { width: 44px; height: 44px; border-radius: 50%; color: #fff; --ring: #fff; }
  .spd { font-size: 10px; font-weight: 650; margin-left: 2px; }
  .vol { display: flex; align-items: center; gap: 8px; width: 140px; margin-left: 12px; color: rgba(255, 255, 255, 0.8); }
  .vol :global(.slider) { flex: 1; }
  .vol :global(.track) { background: rgba(255, 255, 255, 0.25); }
  .vol :global(.fill) { background: #fff; }
  .toast {
    position: absolute; top: 72px; left: 50%; transform: translateX(-50%); padding: 7px 14px; border-radius: var(--r);
    background: rgba(20, 20, 22, 0.86); font-size: 12.5px; animation: pop 160ms var(--ease-out);
  }
  @keyframes pop { from { opacity: 0; transform: translate(-50%, -4px); } }
  .info {
    position: absolute; top: 70px; right: 20px; width: 340px; padding: 14px 16px; border-radius: var(--r-lg);
    background: rgba(20, 20, 22, 0.9); box-shadow: 0 18px 48px rgba(0, 0, 0, 0.5); font-size: 12px;
  }
  h3 { margin: 0 0 8px; font-size: 13px; }
  dl { display: grid; grid-template-columns: 74px 1fr; gap: 5px 10px; margin: 0; }
  dt { color: rgba(255, 255, 255, 0.55); }
  dd { margin: 0; min-width: 0; font-variant-numeric: tabular-nums; }
  @media (prefers-reduced-motion: reduce) { .idle .top, .idle .bottom { transform: none; } }
  .sync { display: flex; align-items: center; gap: 2px; margin-right: 6px; }
  .sync .icon-btn { font-size: 18px; font-weight: 600; }
  .val { min-width: 96px; height: 28px; padding: 0 8px; border-radius: var(--r-sm); font-size: 12.5px; font-variant-numeric: tabular-nums; color: inherit; }
  .val:hover { background: rgba(255, 255, 255, 0.12); }
</style>
