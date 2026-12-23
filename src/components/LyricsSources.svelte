<script lang="ts">
  import { tx } from '../lib/i18n.svelte'
  // Settings › Lyrics: the sources in the order they are asked. Drag a row, or focus its grip and press ↑/↓.
  import { tick } from 'svelte'
  import Icon from './Icon.svelte'
  import Switch from './Switch.svelte'
  import { settings } from '../lib/settings.svelte'
  import { SOURCES } from '../lib/lyricsources'
  import { moveRows } from '../lib/select'
  import { dropzone, grab } from '../lib/dnd.svelte'

  let list = $state<HTMLOListElement>()
  const LIST = 'lyrics sources'

  async function step(from: number, to: number) {
    if (to < 0 || to >= settings.lyricsSources.length) return
    settings.lyricsSources = moveRows(settings.lyricsSources, [from], to, to > from)
    // a moved row loses focus as it moves in the DOM: give it back
    await tick()
    list?.children[to]?.querySelector<HTMLElement>('.grip')?.focus()
  }
</script>

<ol class="sources" bind:this={list} aria-label={tx('Lyrics sources, asked in this order')}>
  {#each settings.lyricsSources as s, i (s.id)}
    <li
      class="src drop-line"
      class:off={!s.on}
      onpointerdown={(e) => grab(e, () => ({ label: SOURCES[s.id].label, tracks: [], list: LIST, rows: [i] }))}
      {@attach dropzone({ takes: (d) => d.list === LIST, drop: (d, after) => (settings.lyricsSources = moveRows(settings.lyricsSources, d.rows, i, after)) })}
    >
      <button
        class="grip"
        aria-label={tx('Move {0}, {1} of {2}', SOURCES[s.id].label, i + 1, settings.lyricsSources.length)}
        aria-keyshortcuts="ArrowUp ArrowDown"
        title={tx('Drag, or press ↑ or ↓')}
        onkeydown={(e) => {
          if (e.key !== 'ArrowUp' && e.key !== 'ArrowDown') return
          e.preventDefault()
          step(i, e.key === 'ArrowUp' ? i - 1 : i + 1)
        }}
      ><Icon name="DotsSixVertical" size={14} weight="bold" /></button>
      <span class="n" aria-hidden="true">{i + 1}</span>
      <span class="txt">
        <span>{tx(SOURCES[s.id].label)}</span>
        <span class="hint">{tx(SOURCES[s.id].hint)}</span>
      </span>
      <Switch bind:checked={s.on} label={tx('Use {0}', SOURCES[s.id].label)} />
    </li>
  {/each}
</ol>

<style>
  .sources { list-style: none; margin: 0; padding: 0; }
  .src {
    display: flex; align-items: center; gap: 10px; min-height: 52px; padding: 8px 14px 8px 8px;
    border-bottom: 1px solid var(--sep); cursor: grab;
  }
  .src:last-child { border-bottom: 0; }
  .src:active { cursor: grabbing; }
  .grip { color: var(--text-3); display: grid; place-items: center; width: 22px; height: 28px; border-radius: var(--r-sm); cursor: grab; }
  .grip:hover, .grip:focus-visible { color: var(--text); background: var(--fill); }
  .n { width: 16px; text-align: center; color: var(--text-2); font-variant-numeric: tabular-nums; font-size: 12px; }
  .txt { flex: 1; display: grid; gap: 2px; min-width: 0; }
  .hint { font-size: 12px; color: var(--text-2); line-height: 1.4; }
  .off .txt > span:first-child { color: var(--text-2); }
</style>
