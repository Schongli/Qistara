<script lang="ts">
  import { tx } from '../lib/i18n.svelte'
  import { session } from '../lib/session.svelte'
  // The player along the bottom: what's playing, transport and progress, then the panes and volume.
  import Icon from './Icon.svelte'
  import Artwork from './Artwork.svelte'
  import Slider from './Slider.svelte'
  import SignalPath from './SignalPath.svelte'
  import { signal } from '../lib/signal.svelte'
  import { enterMini } from '../lib/mini'
  import { eq } from '../lib/eq.svelte'
  import { withKeys } from '../lib/keys.svelte'
  import { mpv, playing, seek, togglePause } from '../lib/player.svelte'
  import { queue } from '../lib/queue.svelte'
  import { nav, ui } from '../lib/nav.svelte'
  import { albumRoute } from '../lib/servers.svelte'
  import { loveAny, lovedAny } from '../lib/ytsaved.svelte'
  import { videoId } from '../lib/youtube.svelte'
  import { quality, time } from '../lib/format'
  import { setVolume, volume } from '../lib/settings.svelte'
  import { mixer, mixing } from '../lib/mixer.svelte'
  import { hasVideo, toggleVideo, videoShowing } from '../lib/musicvideo.svelte'

  const t = $derived(queue.current)
  const loved = $derived(t ? lovedAny(t) : null)
  const album = $derived(t && albumRoute(t))
  const youtube = $derived(!!t && !!videoId(t))
  const loveLabel = $derived(youtube ? (loved ? tx('Remove from saved songs') : tx('Save this song')) : loved ? tx('Unlove') : tx('Love'))
  const q = $derived(t ? quality(t) : null)
  const duration = $derived(mpv.duration || t?.duration || 0)
  const icy = $derived(mpv.metadata?.['icy-title'] ?? '')
  // radio and URL streams; mpv reports a buffer length as their "duration"
  const live = $derived(t?.codec === 'Stream')
  const vol = $derived(volume())
  // the speaker silences and brings back what it was
  let before = 60
  const mute = () => (vol > 0 ? ((before = vol), setVolume(0)) : setVolume(before))
  const toggle = (p: 'lyrics' | 'queue' | 'session' | 'mixer') => (ui.panel = ui.panel === p ? '' : p)
  let signalOpen = $state(false)
  // how far the song being taken apart is (or the model on its way), as a ring around the Mixer's button
  const jobs = $derived(Object.values(mixer.jobs))
  const apart = $derived(jobs.length ? (mixer.getting !== null ? mixer.getting * 100 : (jobs.find((j) => j.status === 'running')?.percent ?? 0)) : null)
  const badgeText = $derived(mixing() ? tx('Mixer') : q?.badge ?? (t?.codec || tx('Info')))
  let badge = $state<HTMLButtonElement | null>(null)
</script>

<footer class="player" aria-label={tx('Player')}>
  <div class="now">
    {#if t}
      <button class="cover press" aria-label={tx('Open Now Playing')} onclick={() => (ui.nowPlaying = true)}>
        <Artwork art={t.art} size="52px" radius="6px" shadow={false} />
      </button>
      <div class="meta">
        <button class="title ellipsis" disabled={!album} onclick={() => album && nav.go(album)}>{live && icy ? icy : t.title}</button>
        <div class="sub ellipsis">{live ? (icy ? t.title : tx('Live stream')) : t.artist}</div>
      </div>
      {#if loved !== null}
        <button class="icon-btn press love" class:on={loved} aria-label={loveLabel} title={withKeys(loveLabel, 'Ctrl+L')} aria-pressed={loved} onclick={() => loveAny(t)}>
          <Icon name="Heart" size={16} weight={loved ? 'fill' : 'regular'} />
        </button>
      {/if}
    {/if}
  </div>

  <div class="center">
    <div class="transport">
      <button class="icon-btn press shuf" class:on={queue.shuffle} aria-label={tx('Shuffle')} aria-pressed={queue.shuffle} onclick={() => queue.toggleShuffle()}><Icon name="Shuffle" size={16} weight="bold" /></button>
      <button class="icon-btn press prev" aria-label={tx('Previous')} onclick={() => queue.prev()} disabled={!t}><Icon name="SkipBack" size={18} weight="fill" /></button>
      <button class="play press ring" class:loading={mpv.loading && !!t} aria-busy={mpv.loading && !!t} aria-label={playing() && t ? tx('Pause') : tx('Play')} onclick={togglePause} disabled={!t}>
        {#if !playing() || !t}<Icon name="Play" size={18} weight="fill" />{:else}<Icon name="Pause" size={18} weight="fill" />{/if}
      </button>
      <button class="icon-btn press" aria-label={tx('Next')} onclick={() => queue.next()} disabled={!t}><Icon name="SkipForward" size={18} weight="fill" /></button>
      <button class="icon-btn press rep" class:on={queue.repeat !== 'off'} aria-label={queue.repeat === 'one' ? tx('Repeat: one') : queue.repeat === 'all' ? tx('Repeat: all') : tx('Repeat: off')} onclick={() => queue.cycleRepeat()}>
        {#if queue.repeat === 'one'}<Icon name="RepeatOnce" size={16} weight="bold" />{:else}<Icon name="Repeat" size={16} weight="bold" />{/if}
      </button>
    </div>
    <div class="scrub" class:hidden={!t || live}>
      <span class="tm">{time(mpv.time)}</span>
      <Slider class="bar-slider" label={tx('Seek')} value={mpv.time} max={duration} tip={time} onchange={seek} />
      <span class="tm">{time(duration)}</span>
    </div>
  </div>

  <div class="right">
    {#if t}
      <button bind:this={badge} class="badge sig" class:pure={signal.verdict.bitPerfect} aria-label={`${badgeText}. ${signal.verdict.bitPerfect ? tx('Signal path: bit-perfect') : tx('Signal path')}`} aria-expanded={signalOpen} title={q?.detail} onclick={() => (signalOpen = !signalOpen)}>{badgeText}</button>
    {/if}
    {#if hasVideo(t)}
      <button class="icon-btn press vid" class:on={videoShowing(t)} aria-label={videoShowing(t) ? tx('Hide video') : tx('Show video')} aria-pressed={videoShowing(t)} title={withKeys('Video', 'Ctrl+Shift+V')} onclick={() => toggleVideo()}><Icon name="FilmStrip" size={18} /></button>
    {/if}
    <button class="icon-btn press" class:on={ui.panel === 'lyrics'} aria-label={tx('Lyrics')} title={withKeys('Lyrics', 'Ctrl+Shift+L')} aria-pressed={ui.panel === 'lyrics'} onclick={() => toggle('lyrics')}><Icon name="Quotes" size={17} weight="fill" /></button>
    <button class="icon-btn press" class:on={ui.panel === 'queue'} aria-label={tx('Up Next')} title={withKeys('Up Next', 'Ctrl+Shift+Q')} aria-pressed={ui.panel === 'queue'} onclick={() => toggle('queue')}><Icon name="ListBullets" size={18} weight="bold" /></button>
    <button class="icon-btn press sess" class:on={ui.panel === 'session' || !!session.role} aria-label={session.role ? tx('Listening together, {0} {1}', session.guests.length, session.guests.length === 1 ? tx('guest') : tx('guests')) : tx('Listen together')} aria-pressed={ui.panel === 'session'} title={tx('Listen together')} onclick={() => toggle('session')}>
      <Icon name="Users" size={18} weight={session.role ? 'fill' : 'regular'} />{#if session.role && session.guests.length}<span class="count">{session.guests.length}</span>{/if}
    </button>
    <button class="icon-btn press mixb" class:on={ui.panel === 'mixer' || mixing()} aria-label={tx('Mixer')} title={withKeys('Mixer: vocals and instruments apart', 'Ctrl+Shift+X')} aria-pressed={ui.panel === 'mixer'} onclick={() => toggle('mixer')}><Icon name="MicrophoneStage" size={18} />{#if apart !== null}<i class="apart" style:--p="{apart}%"></i>{/if}</button>
    <button class="icon-btn press eqb" class:on={eq.enabled} aria-label={tx('Equalizer')} title={tx('Equalizer')} onclick={() => nav.root({ name: 'eq' })}><Icon name="SlidersHorizontal" size={17} weight="bold" /></button>
    <div class="vol">
      <button class="icon-btn press" aria-label={vol === 0 ? tx('Unmute') : tx('Mute')} title={vol === 0 ? tx('Unmute') : tx('Mute')} aria-pressed={vol === 0} onclick={mute}><Icon name={vol === 0 ? 'SpeakerX' : 'SpeakerHigh'} size={16} /></button>
      <Slider label={tx('Volume')} value={vol} max={100} live wheel={5} onchange={setVolume} />
    </div>
    <button class="icon-btn press minib" aria-label={tx('MiniPlayer')} title={withKeys('MiniPlayer', 'Ctrl+Shift+M')} onclick={enterMini}><Icon name="PictureInPicture" size={17} /></button>
    <button class="icon-btn press bigb" aria-label={tx('Open Now Playing')} title={tx('Now Playing')} onclick={() => (ui.nowPlaying = true)} disabled={!t}><Icon name="ArrowsOutSimple" size={16} weight="bold" /></button>
  </div>
</footer>
<SignalPath bind:open={signalOpen} anchor={badge} />

<style>
  .mixb { position: relative; }
  .apart { position: absolute; left: 50%; top: 50%; width: 32px; height: 32px; translate: -50% -50%; border-radius: 50%; background: conic-gradient(var(--accent) var(--p), var(--fill-2) 0); mask: radial-gradient(closest-side, transparent calc(100% - 2.5px), #000 calc(100% - 2px)); }
  .player {
    flex: none; height: var(--player-h); display: grid; grid-template-columns: minmax(0, 1fr) minmax(240px, min(42%, 600px)) minmax(max-content, 1fr);
    align-items: center; gap: 16px; padding: 0 14px; background: var(--bar); backdrop-filter: var(--blur);
    border-top: 1px solid var(--sep);
  }
  .now { display: flex; align-items: center; gap: 12px; min-width: 0; }
  .cover { flex: none; border-radius: var(--r-sm); }
  .meta { min-width: 0; display: grid; }
  .title { font-weight: 600; text-align: left; }
  .title:not(:disabled):hover { text-decoration: underline; text-underline-offset: 2px; }
  .sub { font-size: 12px; color: var(--text-2); }
  .love.on { color: var(--accent); }

  .center { display: grid; gap: 2px; justify-items: center; }
  .transport { display: flex; align-items: center; gap: 6px; }
  .play { width: 36px; height: 36px; border-radius: 50%; display: grid; place-items: center; color: var(--bg); background: var(--text); }
  .play:hover { transform: scale(1.05); }
  .play:disabled, .icon-btn:disabled { opacity: 0.4; }
  .scrub { width: 100%; display: flex; align-items: center; gap: 8px; }
  .scrub.hidden { visibility: hidden; }
  .tm { width: 40px; font-size: 11px; color: var(--text-2); font-variant-numeric: tabular-nums; }
  .tm:first-child { text-align: right; }
  .scrub :global(.bar-slider) { flex: 1; }

  .right { display: flex; align-items: center; justify-content: flex-end; gap: 2px; min-width: 0; }
  .sig { margin-right: 6px; }
  .sig:hover, .sig[aria-expanded='true'] { color: var(--text); border-color: var(--text-3); }
  .sig.pure { color: var(--signal-pure); border-color: color-mix(in srgb, var(--signal-pure) 45%, transparent); }
  .vol { display: flex; align-items: center; gap: 4px; flex: 0 1 138px; min-width: 92px; margin: 0 6px 0 0; }
  .vol :global(.slider) { flex: 1; }
  /* a monitor on its side: the badge stays, as it says whether playback is bit-perfect, and that the equalizer is on */
  @media (max-width: 1100px) {
    .player { grid-template-columns: minmax(0, 1fr) minmax(240px, 38%) max-content; }
    .eqb { display: none; }
    .vol { flex-basis: 92px; }
  }
  @media (max-width: 1000px) { .sig { display: none; } }
  @media (prefers-reduced-transparency: reduce) { .player { backdrop-filter: none; } }
  .sess { position: relative; }
  /* narrower windows keep what's needed most; tap the cover for Now Playing and everything else */
  @media (max-width: 900px) {
    .player { grid-template-columns: minmax(140px, 1fr) minmax(220px, 420px) auto; gap: 10px; }
    .minib, .eqb, .mixb, .vol { display: none; }
  }
  @media (max-width: 600px) {
    .player { grid-template-columns: minmax(0, 1fr) auto auto; gap: 6px; padding: 0 8px; }
    .scrub, .shuf, .prev, .rep, .sig, .bigb, .love { display: none; }
    .center { order: 2; }
    .right { order: 3; }
  }
  @media (pointer: coarse) { .icon-btn { width: 44px; height: 44px; } .play { width: 44px; height: 44px; } }
  .count { position: absolute; top: 2px; right: 1px; min-width: 14px; height: 14px; padding: 0 3px; border-radius: 7px; background: var(--accent); color: var(--on-accent); font-size: 9.5px; font-weight: 700; line-height: 14px; }
</style>
