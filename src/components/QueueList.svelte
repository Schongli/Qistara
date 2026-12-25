<script lang="ts">
  import { lang, tx } from '../lib/i18n.svelte'
  import Icon from './Icon.svelte'
  import Artwork from './Artwork.svelte'
  import Playing from './Playing.svelte'
  import { queue } from '../lib/queue.svelte'
  import { mpv } from '../lib/player.svelte'
  import { dropzone } from '../lib/dnd.svelte'
  import { Selection, songGrid, songRow } from '../lib/rows.svelte'
  import VirtualList from './VirtualList.svelte'
  import { entryOf, type Track } from '../lib/library.svelte'
  import { newPlaylistOf } from '../lib/entries.svelte'
  import { ui } from '../lib/nav.svelte'

  let { dark = false }: { dark?: boolean } = $props()
  const sel = new Selection()
  const base = $derived(queue.index + 1)
  // Up Next can be the whole library (play from Songs): only the rows on screen are made
  const ROW = 52
  // rows dropped here that are already in Up Next move; songs from anywhere else are added
  const LIST = 'queue'

  /** The queue as a new playlist, opened to be named. */
  async function saveAsPlaylist() {
    const on = new Date().toLocaleDateString(lang.now, { day: 'numeric', month: 'short' })
    ui.nowPlaying = false
    await newPlaylistOf(tx('Queue, {0}', on), queue.items)
  }
</script>

<div class="q" class:dark data-drop-files {@attach dropzone({ takes: (d) => d.tracks.length > 0 && d.list !== LIST, drop: (d) => queue.playLater(d.tracks) })}>
  {#if queue.current}
    <div class="label">{tx('Now Playing')}</div>
    <div class="item cur">
      <Artwork art={queue.current.art} size="40px" radius="4px" shadow={false} />
      <span class="txt"><span class="ellipsis">{queue.current.title}</span><span class="sub ellipsis">{queue.current.artist}</span></span>
      <Playing paused={mpv.pause} />
    </div>
  {/if}

  <div class="label row">
    <span>{tx('Up Next')} {#if queue.shuffle}<span class="sub">{tx('· Shuffled')}</span>{/if}</span>
    <span class="acts">
      <button class="auto" class:on={queue.autoplay} aria-pressed={queue.autoplay} title={tx('Autoplay: keep playing similar songs when Up Next ends')} onclick={() => queue.toggleAutoplay()}>
        <Icon name="Infinity" size={14} weight="bold" /> {tx('Autoplay')}
      </button>
      {#if queue.items.filter((t) => entryOf(t) !== null).length > 1}<button class="clear" title={tx('Save the queue as a playlist')} onclick={saveAsPlaylist}>{tx('Save')}</button>{/if}
      {#if queue.upNext.length}<button class="clear" onclick={() => queue.clearUpNext()}>{tx('Clear')}</button>{/if}
    </span>
  </div>
  <div {...songGrid(queue.upNext.length, tx('Up Next'))}>
  <VirtualList items={queue.upNext} rowHeight={ROW} page overscan={6}>
    {#snippet empty()}<p class="sub empty">{queue.current ? tx('Nothing up next. Use Play Next or Play Later on any song or album.') : tx('Play something to fill Up Next.')}</p>{/snippet}
    {#snippet row(t: Track, i: number)}
    {@const at = base + i}
    <div
      class="item drop-line"
      class:sel={sel.has(i, queue.upNext)}
      {...songRow(sel, queue.upNext, i, {
        list: LIST,
        onplay: (n) => queue.jump(base + n),
        play: () => [{ label: 'Play', action: () => queue.jump(at) }],
        onremove: (rows) => queue.remove(rows.map((r) => base + r)),
      })}
      {@attach dropzone({
        takes: (d) => d.tracks.length > 0,
        drop: (d, after) => (d.list === LIST ? queue.reorder(d.rows.map((r) => base + r), at, after) : queue.insert(d.tracks, after ? at + 1 : at)),
      })}
    >
      <Artwork art={t.art} size="40px" radius="4px" shadow={false} />
      <span role="gridcell" class="txt"><span class="ellipsis">{t.title}</span><span class="sub ellipsis">{t.artist}</span></span>
      <span class="grip"><Icon name="DotsSixVertical" size={14} weight="bold" /></span>
      <span role="gridcell"><button class="rm" aria-label={tx('Remove {0}', t.title)} onclick={() => queue.remove([at])}><Icon name="X" size={12} weight="bold" /></button></span>
    </div>
    {/snippet}
  </VirtualList>
  </div>
</div>

<style>
  .q { display: grid; gap: 1px; }
  .label { font-weight: 650; font-size: 13px; padding: 14px 8px 6px; }
  .label.row { display: flex; flex-wrap: wrap; justify-content: space-between; align-items: center; gap: 6px 12px; }
  .clear { color: var(--accent); font-weight: 550; }
  .acts { display: flex; align-items: center; gap: 12px; }
  .auto { display: inline-flex; align-items: center; gap: 4px; height: 22px; padding: 0 8px; border-radius: 11px; font-size: 11.5px; font-weight: 600; color: var(--text-2); background: var(--fill); }
  .auto.on { color: var(--on-accent); background: var(--accent); }
  .item { display: flex; align-items: center; gap: 10px; height: 52px; box-sizing: border-box; padding: 6px 8px; border-radius: var(--r); min-width: 0; }
  .item:hover { background: var(--fill); }
  .item.sel { background: var(--fill-2); }
  .txt { flex: 1; min-width: 0; display: grid; line-height: 17px; }
  .sub { font-size: 12px; color: var(--text-2); }
  .grip { display: grid; color: var(--text-3); cursor: grab; opacity: 0; margin-right: -8px; }
  .item:hover .grip { opacity: 1; }
  .rm { width: 22px; height: 22px; border-radius: 50%; display: grid; place-items: center; color: var(--text-2); opacity: 0; }
  .item:hover .rm, .rm:focus-visible { opacity: 1; }
  .rm:hover { background: var(--fill-2); }
  @media (hover: none) { .grip, .rm { opacity: 1; } }
  .empty { padding: 4px 8px; margin: 0; line-height: 1.5; }
  /* (the accent is made to be read on the theme's own background) */
  .dark .clear { color: rgba(255, 255, 255, 0.85); }
  .dark .cur { --accent: #fff; }
  .dark { --fill: rgba(255, 255, 255, 0.08); --fill-2: rgba(255, 255, 255, 0.14); --text: #fff; --text-2: rgba(255, 255, 255, 0.62); --text-3: rgba(255, 255, 255, 0.4); color: #fff; }
</style>
