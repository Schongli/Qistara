<script lang="ts">
  import { tx } from '../lib/i18n.svelte'
  // Song list for playlists, Favorites, History, Your Top, YouTube and server songs. Manual playlists can reorder and remove.
  import Icon from './Icon.svelte'
  import Artwork from './Artwork.svelte'
  import Playing from './Playing.svelte'
  import Stars from './Stars.svelte'
  import { rate, type Track } from '../lib/library.svelte'
  import { queue } from '../lib/queue.svelte'
  import { mpv, SHOWS_VIDEO, warmOnHover } from '../lib/player.svelte'
  import { videoId, watchTrack } from '../lib/youtube.svelte'
  import { loveAny, lovedAny } from '../lib/ytsaved.svelte'
  import { dropzone, type Drag } from '../lib/dnd.svelte'
  import { Selection, songGrid, songRow } from '../lib/rows.svelte'
  import { plural, time } from '../lib/format'
  import { settings } from '../lib/settings.svelte'
  import VirtualList from './VirtualList.svelte'

  let { tracks, counts, numbered = false, list, ondropped, onremove }: {
    tracks: Track[]
    numbered?: boolean // an album: its own track numbers
    counts?: Map<number, number> // play counts for "Your Top"
    list?: string // a playlist's rows: names the list, so rows dropped in it move rather than being added
    ondropped?: (d: Drag, at: number, after: boolean) => void
    onremove?: (rows: number[]) => void
  } = $props()

  const sel = new Selection()
  // rows are 50 px × --density (app.css): only the ones on screen are made, so a 20,000-song playlist opens at once
  const rowHeight = $derived(50 * (settings.density === 'compact' ? 0.7778 : 1))
</script>

<div class="table" class:counts class:numbered class:removable={!!onremove} {...songGrid(tracks.length)}>
  <VirtualList items={tracks} {rowHeight} page overscan={8}>
    {#snippet empty()}<p class="t-sub empty">{tx('No songs here yet.')}</p>{/snippet}
    {#snippet row(t: Track, i: number)}
    {@const on = queue.current?.id === t.id}
    <!-- a song that isn't in the library has no rating; YouTube's can be saved, a server's loved there -->
    {@const remote = t.id <= 0}
    {@const yt = remote && !!videoId(t)}
    {@const loved = lovedAny(t)}
    {@const label = yt ? (loved ? tx('Remove from saved songs') : tx('Save')) : loved ? tx('Unlove') : tx('Love')}
    {@const row = songRow(sel, tracks, i, { list, onremove })}
    {@const hover = remote ? warmOnHover(() => t) : null}
    <div
      class="row drop-line"
      class:on
      class:sel={sel.has(i, tracks)}
      aria-current={on || undefined}
      {...hover}
      {...row}
      onpointerdown={(e) => { hover?.onpointerdown(); row.onpointerdown(e) }}
      {@attach dropzone({ takes: (d) => !!ondropped && d.tracks.length > 0, drop: (d, after) => ondropped?.(d, i, after) })}
    >
      <span role="gridcell" class="num">{#if on}<Playing paused={mpv.pause} />{:else}{numbered ? (t.track ?? '') : i + 1}{/if}</span>
      {#if !numbered}<Artwork art={t.art} size="34px" radius="4px" shadow={false} />{/if}
      <span role="gridcell" class="txt"><span class="ellipsis">{t.title}</span><span class="t-sub ellipsis">{t.artist}</span></span>
      {#if !numbered}<span role="gridcell" class="album t-sub ellipsis">{t.album}</span>{/if}
      {#if counts}<span role="gridcell" class="plays t-sub">{plural(counts.get(t.id) ?? 0, "play")}</span>{/if}
      <span role="gridcell" class="rate">
        {#if !remote}<Stars value={t.rating} onchange={(v) => rate(t, v)} />
        {:else if yt && SHOWS_VIDEO}<button class="watch" aria-label={tx('Watch the video of {0}', t.title)} title={tx('Watch video')} onclick={() => queue.play([watchTrack(t)!])}><Icon name="FilmStrip" size={15} /></button>{/if}
      </span>
      <span role="gridcell" class="love">
        {#if loved !== null}<button class="heart" class:loved aria-label={label} title={label} aria-pressed={loved} onclick={() => loveAny(t)}><Icon name="Heart" size={14} weight={loved ? 'fill' : 'regular'} /></button>{/if}
      </span>
      <span role="gridcell" class="tm t-sub">{time(t.duration)}</span>
      {#if onremove}
        <span role="gridcell"><button class="rm" aria-label={tx('Remove {0} from playlist', t.title)} onclick={() => onremove([i])}><Icon name="X" size={12} weight="bold" /></button></span>
      {/if}
    </div>
    {/snippet}
  </VirtualList>
</div>

<style>
  .table { border-top: 1px solid var(--sep); container-type: inline-size; }
  .table.counts { --plays: 72px; }
  .table.removable { --rm: 22px; }
  .row {
    display: grid; grid-template-columns: 28px 34px minmax(140px, 2fr) minmax(90px, 1.4fr) var(--plays,) 78px 26px 48px var(--rm,);
    align-items: center; gap: 12px; height: 100%; padding: 0 8px; border-radius: var(--r);
  }
  /* an album's own songs: one cover and one name for all of them are above */
  .numbered .row { grid-template-columns: 28px minmax(160px, 1fr) 78px 26px 48px; }
  .row:hover { background: var(--fill); }
  .row.on .txt > :first-child { color: var(--accent); }
  .row.sel { background: var(--fill-2); }
  .num { font-size: 12px; color: var(--text-2); font-variant-numeric: tabular-nums; text-align: right; display: flex; justify-content: flex-end; }
  .txt { display: grid; min-width: 0; line-height: 17px; }
  .plays { font-variant-numeric: tabular-nums; text-align: right; }
  .rate { display: flex; justify-content: flex-end; opacity: 0; transition: opacity 120ms; }
  .row:hover .rate, .rate:focus-within { opacity: 1; }
  .watch { display: grid; place-items: center; width: 26px; height: 26px; border-radius: var(--r-sm); color: var(--text-2); }
  .watch:hover, .heart:hover { background: var(--fill-2); color: var(--text); }
  .heart:focus-visible { opacity: 1; }
  .heart { display: grid; place-items: center; width: 26px; height: 26px; border-radius: var(--r-sm); color: var(--text-3); opacity: 0; }
  .heart.loved { color: var(--accent); opacity: 1; }
  .row:hover .heart { opacity: 1; }
  .tm { text-align: right; font-variant-numeric: tabular-nums; }
  .rm { width: 22px; height: 22px; border-radius: 50%; display: grid; place-items: center; color: var(--text-2); opacity: 0; }
  .row:hover .rm { opacity: 1; }
  .rm:hover { background: var(--fill-2); }
  .empty { padding: 16px 8px; }
  @media (hover: none) { .rate, .heart, .rm { opacity: 1; } }
  /* how wide the list is, not the window: the side pane takes its share */
  @container (max-width: 620px) {
    .row { grid-template-columns: 28px 34px minmax(0, 2fr) minmax(0, 1.2fr) var(--plays,) 26px 48px var(--rm,); }
    .numbered .row { grid-template-columns: 28px minmax(0, 1fr) 26px 48px; }
    .rate { display: none; }
  }
  @container (max-width: 500px) {
    .row { grid-template-columns: 28px 34px minmax(0, 1fr) 26px 48px var(--rm,); }
    .album, .plays { display: none; }
  }
  @media (max-width: 600px) {
    .row { grid-template-columns: 22px 34px minmax(0, 1fr) auto auto; gap: 10px; padding: 0 4px; }
    .numbered .row { grid-template-columns: 22px minmax(0, 1fr) auto auto; }
    .album, .plays, .rate, .love { display: none; }
  }
</style>
