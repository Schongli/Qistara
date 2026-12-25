<script lang="ts">
  // The Mixer, in the side pane and in Now Playing: the playing song's vocals, drums, bass and everything else, each on a
  // fader. A song that isn't separated yet is taken apart from here first (stems.rs).
  import { tx } from '../lib/i18n.svelte'
  import Artwork from './Artwork.svelte'
  import Fader from './Fader.svelte'
  import Icon from './Icon.svelte'
  import { mb, time } from '../lib/format'
  import { openMenu } from '../lib/menu.svelte'
  import { FULL, KARAOKE, VOCALS, same, type Levels } from '../lib/mix'
  import { cancel, forget, mixAt, mixer, mixing, modelNote, openParts, partsOf, saveMix, separable, takeApart, tooLong, turn, type Job } from '../lib/mixer.svelte'
  import { queue } from '../lib/queue.svelte'

  const t = $derived(queue.current)
  const parts = $derived(partsOf(t))
  const job = $derived(t ? mixer.jobs[t.path] : undefined)
  const levels = $derived(mixing() ? mixer.levels : FULL)
  const LABEL = ['Vocals', 'Drums', 'Bass', 'The rest']
  const TABS: [string, Levels | null][] = [['Original', null], ['Karaoke', KARAOKE], ['Vocals only', VOCALS]]
  const chosen = (l: Levels | null) => (l ? mixing() && same(mixer.levels, l) : !mixing())
  // a part that's silenced comes back to where it was
  const was: Levels = [...FULL]
  function part(i: number, v: number) {
    const l = [...levels] as Levels
    if (l[i] && !v) was[i] = l[i]
    l[i] = v
    mixAt(l)
  }
  const line = $derived(Object.values(mixer.jobs).filter((j) => j.song.path !== t?.path))
  const others = $derived(mixer.saved.filter((s) => s.path !== t?.path))
  const doing = (j: Job) => (mixer.getting !== null ? tx('Getting the model…') : j.status === 'queued' ? tx('Waiting for the songs before it') : j.percent ? tx('Separating…') : tx('Reading the song…'))
  const save = (kind: string, l: Levels) => ({ label: tx('Save {0}', kind), action: () => void saveMix(parts!, l, kind) })
</script>

<div class="mixer">
  {#if t && parts}
    <div class="presets" role="radiogroup" aria-label={tx('Mix')}>
      {#each TABS as [label, l] (label)}
        <button role="radio" aria-checked={chosen(l)} class:on={chosen(l)} onclick={() => (l ? mixAt([...l]) : turn(false))}>{tx(label)}</button>
      {/each}
    </div>
    <div class="desk">
      {#each LABEL as label, i (label)}
        <div class="strip">
          <output>{Math.round(levels[i] * 100)}</output>
          <Fader value={levels[i]} label={tx(label)} dim={!mixing()} onchange={(v) => part(i, v)} />
          <button class="mute press" aria-label={levels[i] ? tx('Silence {0}', tx(label)) : tx('Bring back {0}', tx(label))} aria-pressed={!levels[i]} onclick={() => part(i, levels[i] ? 0 : was[i])}>
            <Icon name={levels[i] ? 'SpeakerHigh' : 'SpeakerX'} size={16} />
          </button>
          <span class="name">{tx(label)}</span>
        </div>
      {/each}
    </div>
    <div class="acts">
      <button class="go press" onclick={(e) => openMenu(e, [
        save(tx('Instrumental'), KARAOKE),
        save(tx('Vocals'), VOCALS),
        ...(mixing() && ![KARAOKE, VOCALS].some((l) => same(l, mixer.levels)) ? [save(tx('This Mix'), [...mixer.levels])] : []),
        'sep' as const,
        { label: tx('Save All Four Parts'), action: () => void LABEL.reduce((p, label, i) => p.then(() => saveMix(parts!, FULL.map((_, k) => +(k === i)) as Levels, tx(label))), Promise.resolve()) },
      ])}><Icon name="DownloadSimple" size={15} weight="bold" />{tx('Save as Files…')}</button>
      <button class="quiet press" onclick={() => forget(t.path)} title={tx('The song itself stays.')}>{tx('Remove the Parts')} · {mb(parts.bytes)}</button>
    </div>
  {:else}
    <h2>{tx('Vocals and instruments, apart')}</h2>
    <p class="sub">{tx('Turn the voice down to sing along, or one instrument up to play along. It’s all worked out on this computer: the song isn’t sent anywhere.')}</p>
    {#if !t}
      <p class="sub">{tx('Play a song to begin.')}</p>
    {:else if !separable(t)}
      <p class="sub">{tx('A live stream, a video or a friend’s song can’t be separated.')}</p>
    {:else if tooLong(t)}
      <p class="sub">{tx('Only songs of up to 20 minutes can be separated.')}</p>
    {:else if job}
      {@const done = mixer.getting !== null ? mixer.getting * 100 : job.percent}
      <div class="work">
        <div class="now"><b role="status">{doing(job)}</b><span>{done ? `${Math.floor(done)}%` : ''}{job.left ? tx(' · {0} left', time(job.left)) : ''}</span></div>
        <div class="bar" role="progressbar" aria-label={doing(job)} aria-valuemin={0} aria-valuemax={100} aria-valuenow={Math.floor(done)}><div style:width="{done}%"></div></div>
        <p class="sub">{tx('You can go on listening meanwhile.')}</p>
        <button class="quiet press" onclick={() => cancel(t.path)}>{tx('Cancel')}</button>
      </div>
    {:else}
      {#if mixer.failed[t.path]}<p class="err" role="alert">{mixer.failed[t.path]}</p>{/if}
      <button class="go press" onclick={() => takeApart([t])}><Icon name="MicrophoneStage" size={16} />{mixer.failed[t.path] ? tx('Try Again') : tx('Separate This Song')}</button>
      {#if !mixer.model}<p class="sub small">{modelNote()}</p>{/if}
    {/if}
  {/if}

  {#if line.length}
    <h2 class="list">{tx('In line')}</h2>
    <ul>
      {#each line as j (j.song.path)}
        <li>
          <div class="song">
            <Artwork art={j.song.art} size="36px" radius="4px" shadow={false} />
            <span class="txt"><b class="ellipsis">{j.song.title}</b><span class="sub ellipsis">{doing(j)}{j.percent ? ` ${Math.floor(j.percent)}%` : ''}{j.left ? tx(' · {0} left', time(j.left)) : ''}</span></span>
          </div>
          <button class="x" aria-label={tx('Cancel {0}', j.song.title)} title={tx('Cancel')} onclick={() => cancel(j.song.path)}><Icon name="X" size={12} weight="bold" /></button>
        </li>
      {/each}
    </ul>
  {/if}
  {#if others.length}
    <h2 class="list">{tx('Separated songs')}</h2>
    <ul>
      {#each others as s (s.path)}
        <li>
          <button class="song press" onclick={() => openParts(s)}>
            <Artwork art={s.art} size="36px" radius="4px" shadow={false} />
            <span class="txt"><b class="ellipsis">{s.title}</b><span class="sub ellipsis">{s.artist}</span></span>
          </button>
          <button class="x" aria-label={tx('Remove the parts of {0}', s.title)} title={tx('Remove the Parts')} onclick={() => forget(s.path)}><Icon name="X" size={12} weight="bold" /></button>
        </li>
      {/each}
    </ul>
  {/if}
</div>

<style>
  .mixer { display: flex; flex-direction: column; gap: 14px; height: 100%; padding: 14px 16px 20px; color: #fff; overflow-y: auto; }
  h2 { margin: 6px 0 0; font-size: 20px; line-height: 1.2; letter-spacing: -0.015em; text-wrap: balance; }
  h2.list { margin: 14px 0 -6px; font-size: 13px; letter-spacing: 0; }
  .sub { margin: 0; font-size: 12.5px; line-height: 1.5; color: rgba(255, 255, 255, 0.72); }
  .small { font-size: 11.5px; }
  .presets { display: flex; gap: 2px; padding: 3px; border-radius: 17px; background: rgba(0, 0, 0, 0.24); }
  .presets button { flex: 1; height: 28px; padding: 0 6px; border-radius: 14px; font-size: 12.5px; font-weight: 600; color: rgba(255, 255, 255, 0.78); white-space: nowrap; }
  .presets button:hover { color: #fff; }
  .presets .on { background: rgba(255, 255, 255, 0.92); color: #111; }
  .presets .on:hover { color: #111; }
  .desk { display: flex; justify-content: space-between; padding: 10px 0 4px; }
  .strip { display: grid; justify-items: center; grid-template-rows: auto clamp(150px, 34vh, 280px) auto auto; gap: 12px; width: 25%; min-width: 0; }
  output { font-size: 17px; font-weight: 650; font-variant-numeric: tabular-nums; letter-spacing: -0.01em; }
  .mute { display: grid; place-items: center; width: 32px; height: 32px; border-radius: 50%; color: rgba(255, 255, 255, 0.78); }
  .mute:hover { background: rgba(255, 255, 255, 0.12); color: #fff; }
  .mute[aria-pressed='true'] { background: rgba(255, 255, 255, 0.92); color: #111; }
  .name { margin-top: -8px; font-size: 12.5px; font-weight: 600; text-align: center; }
  .acts { display: flex; flex-wrap: wrap; align-items: center; gap: 8px 14px; }
  .go { display: inline-flex; align-items: center; align-self: flex-start; gap: 7px; height: 36px; padding: 0 16px; border-radius: 18px; background: #fff; color: #111; font-weight: 650; }
  .quiet { justify-self: start; font-size: 12.5px; font-weight: 600; color: rgba(255, 255, 255, 0.78); }
  .quiet:hover { color: #fff; text-decoration: underline; text-underline-offset: 3px; }
  .work { display: grid; gap: 9px; }
  .now { display: flex; justify-content: space-between; gap: 10px; font-size: 13px; font-variant-numeric: tabular-nums; }
  .bar { height: 4px; border-radius: 2px; background: rgba(255, 255, 255, 0.2); overflow: hidden; }
  .bar div { height: 100%; background: #fff; transition: width 400ms linear; }
  .err { margin: 0; font-size: 12.5px; line-height: 1.45; color: #ffb4b4; }
  ul { list-style: none; margin: 0 -8px; padding: 0; display: grid; }
  li { display: flex; align-items: center; border-radius: var(--r); }
  li:hover { background: rgba(255, 255, 255, 0.08); }
  .song { flex: 1; min-width: 0; display: flex; align-items: center; gap: 10px; padding: 6px 8px; text-align: left; }
  .txt { min-width: 0; display: grid; line-height: 1.3; font-size: 13px; }
  .x { width: 26px; height: 26px; margin-right: 6px; border-radius: 50%; display: grid; place-items: center; color: rgba(255, 255, 255, 0.72); opacity: 0; }
  li:hover .x, .x:focus-visible { opacity: 1; }
  .x:hover { background: rgba(255, 255, 255, 0.14); }
  @media (hover: none) { .x { opacity: 1; } }
</style>
