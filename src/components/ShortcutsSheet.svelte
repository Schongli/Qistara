<script lang="ts">
  import { tx } from '../lib/i18n.svelte'
  // Keyboard Shortcuts (Ctrl+/ or ?): everything in shortcuts.ts, grouped, with the keys as this OS writes them. Click
  // the keys of one to give it others.
  import { bindable, combo, display, keysOf, rebind, shortcutsFor, type Group, type Shortcut } from '../lib/shortcuts'
  import { settings } from '../lib/settings.svelte'
  import { OS, SHOWS_VIDEO } from '../lib/os'

  let { onclose }: { onclose: () => void } = $props()
  const GROUPS: [Group, string][] = [['Playback', 'Playback'], ['Library', 'Library'], ['Window', 'Window'], ['Video', 'While a video plays']]
  const shortcuts = shortcutsFor(SHOWS_VIDEO)
  let sheet = $state<HTMLDivElement>()
  $effect(() => sheet?.focus())

  const mac = OS === 'macos'
  let changing = $state.raw<Shortcut | null>(null)
  let note = $state('')

  function record(e: KeyboardEvent) {
    if (!changing) return
    e.preventDefault()
    e.stopPropagation()
    if (e.key === 'Escape') return void (changing = null)
    const to = e.key === 'Backspace' ? '' : combo(e)
    if (to && !bindable(to)) return // a modifier on its own: the rest is still to come
    const { own, lost } = rebind(settings.keys, changing.keys, to)
    settings.keys = own
    note = !lost ? '' : lost.fixed ? tx('{0} always means “{1}”.', display(to, mac), tx(lost.label)) : tx('“{0}” had {1} and has no keys now.', tx(lost.label), display(to, mac))
    changing = null
  }
</script>

<svelte:window onkeydowncapture={record} />

<div class="scrim" role="presentation" onclick={onclose}></div>
<div class="sheet" role="dialog" aria-modal="true" aria-labelledby="shortcuts-title" tabindex="-1" bind:this={sheet} onkeydown={(e) => e.key === 'Escape' && onclose()}>
  <header>
    <h2 class="t-h2" id="shortcuts-title">{tx('Keyboard Shortcuts')}</h2>
    {#if Object.keys(settings.keys).length}<button class="btn press" onclick={() => { settings.keys = {}; note = '' }}>{tx('Reset All')}</button>{/if}
  </header>
  <p class="t-sub" role="status">{changing ? tx('Press the new keys for “{0}”. Backspace leaves it without any, Esc cancels.', tx(changing.label)) : note || tx('Click a shortcut’s keys to change them.')}</p>
  <div class="cols">
    {#each GROUPS.filter(([g]) => shortcuts.some((s) => s.group === g)) as [g, title] (g)}
      <section>
        <h3>{tx(title)}</h3>
        <dl>
          {#each shortcuts.filter((s) => s.group === g) as s (s.keys + s.label)}
            <dt>{tx(s.label)}</dt>
            <dd>
              {#if s.fixed || s.group === 'Video'}
                <kbd>{display(s.keys, mac)}</kbd>
              {:else}
                <button class="press" class:own={s.keys in settings.keys} class:rec={changing === s} aria-label={tx('{0}: change the keys for {1}', display(keysOf(s.keys, settings.keys), mac) || tx('None'), tx(s.label))} onclick={() => { changing = changing === s ? null : s; note = '' }}>
                  <kbd>{changing === s ? tx('Press keys…') : display(keysOf(s.keys, settings.keys), mac) || tx('None')}</kbd>
                </button>
              {/if}
            </dd>
          {/each}
        </dl>
      </section>
    {/each}
  </div>
</div>

<style>
  .scrim { position: fixed; inset: 0; z-index: 80; background: var(--sheet-dim); animation: fade 200ms; }
  .sheet {
    position: fixed; z-index: 81; top: 0; left: 50%; width: min(860px, 94vw); max-height: 86vh; overflow-y: auto;
    transform: translateX(-50%); padding: 20px 24px 22px; border-radius: 0 0 var(--r-xl) var(--r-xl);
    background: var(--bg-2); border: 1px solid var(--sep); border-top: 0; box-shadow: var(--shadow-pop);
    animation: drop 280ms var(--ease-out); outline: none;
  }
  @keyframes drop { from { transform: translate(-50%, -100%); } }
  @keyframes fade { from { opacity: 0; } }
  header { display: flex; align-items: center; justify-content: space-between; min-height: 30px; }
  h2 { margin: 0; }
  p { margin: 4px 0 14px; min-height: 17px; }
  button:hover kbd { border-color: var(--text-3); }
  .own kbd { color: var(--accent); }
  .rec kbd { border-color: var(--accent); }
  .cols { columns: 2 340px; column-gap: 32px; }
  section { break-inside: avoid; margin-bottom: 16px; }
  h3 { margin: 0 0 6px; font-size: 12px; font-weight: 650; color: var(--text-2); }
  dl { display: grid; grid-template-columns: 1fr auto; gap: 5px 16px; margin: 0; align-items: center; }
  dt { font-size: 13px; }
  dd { margin: 0; text-align: right; }
  kbd {
    display: inline-block; min-width: 22px; padding: 1px 6px; border: 1px solid var(--sep); border-bottom-width: 2px;
    border-radius: var(--r-xs); background: var(--fill); font: 600 12px var(--font); color: var(--text); text-align: center;
  }
  @media (prefers-reduced-motion: reduce) { .sheet, .scrim { animation: none; } }
</style>
