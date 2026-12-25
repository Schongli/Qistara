<script lang="ts">
  import { tx } from '../lib/i18n.svelte'
  import { OS } from '../lib/os'
  import { Spring } from 'svelte/motion'
  import { untrack } from 'svelte'
  import Icon from './Icon.svelte'
  import { openMenu } from '../lib/menu.svelte'
  import { setSleep, sleep, sleepLabel } from '../lib/sleep.svelte'
  import Artwork from './Artwork.svelte'
  import Slider from './Slider.svelte'
  import PanelContent from './PanelContent.svelte'
  import { mpv, playing, seek, togglePause } from '../lib/player.svelte'
  import { setVolume, volume } from '../lib/settings.svelte'
  import { queue } from '../lib/queue.svelte'
  import { ui } from '../lib/nav.svelte'
  import { artUrl, largeCover } from '../lib/library.svelte'
  import { quality, time } from '../lib/format'
  import { project, rubberband, velocity } from '../lib/gesture'

  let h = $state(900)
  const reduced = matchMedia('(prefers-reduced-motion: reduce)')
  // critically damped: the sheet settles without bounce unless a flick carried momentum
  const y = new Spring(2000, { stiffness: 0.12, damping: 0.95 })
  const art = new Spring(1, { stiffness: 0.14, damping: 0.62 }) // a touch of bounce, like Apple's pause shrink
  const shown = $derived(ui.nowPlaying || y.current < h - 1)

  // only opening and closing animate; a closed sheet follows window resizes instantly
  $effect(() => {
    const open = ui.nowPlaying
    untrack(() => {
      const target = open ? 0 : h
      if (reduced.matches) y.set(target, { instant: true })
      else y.target = target
    })
  })
  $effect(() => {
    const height = h
    untrack(() => {
      if (!ui.nowPlaying) y.set(height, { instant: true })
    })
  })
  $effect(() => {
    art.target = playing() ? 1 : 0.84
  })

  /** Shows one thing beside the cover, or none. */
  const side = (p: 'lyrics' | 'queue' | 'mixer') => Object.assign(ui, { lyrics: false, queue: false, mixer: false, [p]: !ui[p] })

  const t = $derived(queue.current)
  const q = $derived(t ? quality(t) : null)
  const duration = $derived(mpv.duration || t?.duration || 0)
  let cover = $state<string | null>(null)
  $effect(() => {
    const now = t
    cover = null
    if (now) largeCover(now).then((c) => now === queue.current && (cover = c), () => {})
  })
  // the cover lists use stands in until the large one is here, and for a song that has no other (YouTube's, a stream's)
  const back = $derived(cover ?? artUrl(t?.art))

  // drag the sheet down to dismiss: 1:1 tracking, rubber-band upwards, momentum decides
  let drag: { start: number; samples: { t: number; y: number }[] } | null = null
  function down(e: PointerEvent) {
    if ((e.target as HTMLElement).closest('button, [role="slider"], .side-pane')) return
    ;(e.currentTarget as HTMLElement).setPointerCapture(e.pointerId)
    drag = { start: e.clientY - y.current, samples: [{ t: e.timeStamp, y: e.clientY }] }
  }
  function moveSheet(e: PointerEvent) {
    if (!drag) return
    const dy = e.clientY - drag.start
    y.set(dy < 0 ? rubberband(dy, h) : dy, { instant: true })
    drag.samples.push({ t: e.timeStamp, y: e.clientY })
    if (drag.samples.length > 12) drag.samples.shift()
  }
  function up() {
    if (!drag) return
    const v = velocity(drag.samples)
    drag = null
    const dismiss = y.current + project(v) > h * 0.35
    if (dismiss) ui.nowPlaying = false
    else y.target = 0
  }
</script>

<svelte:window bind:innerHeight={h} />

{#if shown && t}
  <div
    class="sheet"
    role="dialog"
    aria-modal="true"
    aria-label={tx('Now Playing')}
    tabindex="-1"
    style:transform="translateY({Math.max(-40, y.current)}px)"
    onpointerdown={down}
    onpointermove={moveSheet}
    onpointerup={up}
    onpointercancel={up}
  >
    <div class="backdrop" aria-hidden="true">
      {#if back}<img src={back} alt="" />{/if}
    </div>
    <button class="close icon-btn press" class:mac={OS === 'macos'} aria-label={tx('Close Now Playing')} onclick={() => (ui.nowPlaying = false)}><Icon name="CaretDown" size={20} weight="bold" /></button>

    <div class="stage" class:with-side={ui.lyrics || ui.queue || ui.mixer}>
      <div class="player">
        <div class="art" style:transform="scale({art.current})">
          <Artwork art={t.art} src={cover} size="100%" radius="12px" />
        </div>
        <div class="titles">
          <div class="title ellipsis">{t.title}</div>
          <div class="artist ellipsis">{t.artist}{t.album ? ` — ${t.album}` : ''}</div>
        </div>
        <div class="scrub">
          <Slider label={tx('Seek')} value={mpv.time} max={duration} tip={time} onchange={seek} />
          <div class="times">
            <span>{time(mpv.time)}</span>
            {#if q?.badge}<span class="badge light" title={q.detail}>{q.badge}</span>{/if}
            <span>-{time(duration - mpv.time)}</span>
          </div>
        </div>
        <div class="transport">
          <button class="icon-btn press" class:on={queue.shuffle} aria-label={tx('Shuffle')} onclick={() => queue.toggleShuffle()}><Icon name="Shuffle" size={18} weight="bold" /></button>
          <button class="icon-btn press big" aria-label={tx('Previous')} onclick={() => queue.prev()}><Icon name="SkipBack" size={30} weight="fill" /></button>
          <button class="icon-btn press big play ring" class:loading={mpv.loading} aria-busy={mpv.loading} aria-label={playing() ? tx('Pause') : tx('Play')} onclick={togglePause}>
            {#if !playing()}<Icon name="Play" size={42} weight="fill" />{:else}<Icon name="Pause" size={42} weight="fill" />{/if}
          </button>
          <button class="icon-btn press big" aria-label={tx('Next')} onclick={() => queue.next()}><Icon name="SkipForward" size={30} weight="fill" /></button>
          <button class="icon-btn press" class:on={queue.repeat !== 'off'} aria-label={queue.repeat === 'one' ? tx('Repeat: one') : queue.repeat === 'all' ? tx('Repeat: all') : tx('Repeat: off')} onclick={() => queue.cycleRepeat()}>
            {#if queue.repeat === 'one'}<Icon name="RepeatOnce" size={18} weight="bold" />{:else}<Icon name="Repeat" size={18} weight="bold" />{/if}
          </button>
        </div>
        <div class="bottom">
          <div class="vol"><Icon name="SpeakerHigh" size={16} /><Slider label={tx('Volume')} value={volume()} max={100} live wheel={5} onchange={setVolume} /></div>
          <button
            class="icon-btn press sleep"
            class:on={sleep.until || sleep.endOfSong}
            aria-label={tx('Sleep timer{0}', sleepLabel() ? `: ${sleepLabel()}` : '')}
            title={tx('Sleep timer')}
            onclick={(e) => openMenu(e, [
              { label: tx('Off'), action: () => setSleep(null), disabled: !sleep.until && !sleep.endOfSong },
              { label: tx('End of Current Song'), action: () => setSleep('song') },
              ...[15, 30, 45, 60, 90].map((m) => ({ label: tx('{0} Minutes', m), action: () => setSleep(m) })),
            ])}
          ><Icon name="Moon" size={17} weight={sleep.until || sleep.endOfSong ? 'fill' : 'regular'} />{#if sleepLabel()}<span class="sl">{sleepLabel()}</span>{/if}</button>
          <button class="icon-btn press" class:on={ui.lyrics} aria-label={tx('Lyrics')} onclick={() => side('lyrics')}><Icon name="Quotes" size={18} weight="fill" /></button>
          <button class="icon-btn press" class:on={ui.queue} aria-label={tx('Up Next')} onclick={() => side('queue')}><Icon name="ListBullets" size={19} weight="bold" /></button>
          <button class="icon-btn press" class:on={ui.mixer} aria-label={tx('Mixer')} title={tx('Mixer')} onclick={() => side('mixer')}><Icon name="MicrophoneStage" size={18} /></button>
        </div>
      </div>
      {#if ui.queue || ui.lyrics || ui.mixer}
        <div class="side-pane" class:lyrics={!ui.queue}><PanelContent mode={ui.queue ? 'queue' : ui.mixer ? 'mixer' : 'lyrics'} /></div>
      {/if}
    </div>
  </div>
{/if}

<style>
  .sheet {
    /* clip: the backdrop is larger than the window, and `hidden` could still be scrolled there by moving the focus */
    position: fixed; inset: 0; z-index: 50; overflow: hidden; overflow: clip; color: #fff; background: #111;
    touch-action: none; will-change: transform;
  }
  .backdrop { position: absolute; inset: -10%; }
  /* a quarter-size copy is blurred and scaled up, and it drifts ten times a second: blurring the whole screen anew for every
     frame kept a graphics chip busy for as long as this was open */
  .backdrop img {
    position: absolute; left: 37.5%; top: 37.5%; width: 25%; height: 25%; object-fit: cover; filter: blur(17px) saturate(1.6) brightness(0.62);
    transform: scale(5.2); animation: drift 48s steps(480) infinite alternate;
  }
  .backdrop::after { content: ''; position: absolute; inset: 0; background: linear-gradient(rgba(0, 0, 0, 0.1), rgba(0, 0, 0, 0.45)); }
  @keyframes drift { from { transform: scale(5.2) rotate(0deg) translate(0, 0); } to { transform: scale(5.8) rotate(8deg) translate(-3%, 2%); } }

  .close { position: absolute; top: 14px; left: 16px; z-index: 2; color: rgba(255, 255, 255, 0.85); }
  /* macOS draws its window buttons in this corner: sit below them */
  .close.mac { top: 46px; left: 14px; }
  .close:hover { background: rgba(255, 255, 255, 0.14); color: #fff; }

  .stage { position: relative; height: 100%; display: grid; grid-template-columns: 1fr; place-items: center; padding: 48px 6vw; gap: 5vw; }
  .stage.with-side { grid-template-columns: minmax(320px, 1fr) minmax(300px, 1fr); }
  .player { width: min(440px, 56vh, 100%); display: grid; gap: 18px; }
  .art { will-change: transform; filter: drop-shadow(0 24px 40px rgba(0, 0, 0, 0.4)); }
  .titles { display: grid; gap: 2px; }
  .title { font-size: 22px; font-weight: 700; letter-spacing: -0.018em; }
  .artist { font-size: 17px; color: rgba(255, 255, 255, 0.66); letter-spacing: -0.01em; }

  .scrub :global(.track) { background: rgba(255, 255, 255, 0.22); }
  .scrub :global(.fill) { background: rgba(255, 255, 255, 0.86); }
  .times { display: flex; justify-content: space-between; align-items: center; font-size: 11px; color: rgba(255, 255, 255, 0.6); font-variant-numeric: tabular-nums; margin-top: 2px; }
  .badge.light { color: rgba(255, 255, 255, 0.85); border-color: rgba(255, 255, 255, 0.3); }

  .transport { display: flex; justify-content: space-between; align-items: center; }
  .transport .icon-btn, .bottom .icon-btn { color: rgba(255, 255, 255, 0.72); }
  .transport .icon-btn.on, .bottom .icon-btn.on { color: #fff; background: rgba(255, 255, 255, 0.16); }
  .transport .big { color: #fff; width: 56px; height: 56px; border-radius: 50%; }
  .transport .play { width: 68px; height: 68px; --ring: #fff; }
  .icon-btn:hover { background: rgba(255, 255, 255, 0.12); }

  .bottom { display: flex; align-items: center; gap: 8px; }
  .sleep { width: auto; min-width: 32px; padding: 0 8px; gap: 5px; display: inline-flex; }
  .sl { font-size: 11px; font-weight: 600; white-space: nowrap; }
  .vol { flex: 1; display: flex; align-items: center; gap: 10px; color: rgba(255, 255, 255, 0.66); }
  .vol :global(.slider) { flex: 1; }
  .vol :global(.track) { background: rgba(255, 255, 255, 0.22); }
  .vol :global(.fill) { background: rgba(255, 255, 255, 0.86); }

  .side-pane { align-self: stretch; width: 100%; max-width: 620px; min-height: 0; border-radius: var(--r-xl); }
  .side-pane.lyrics { height: min(78vh, 720px); align-self: center; padding: 0; }

  @media (prefers-reduced-motion: reduce) { .backdrop img { animation: none; } }
</style>
