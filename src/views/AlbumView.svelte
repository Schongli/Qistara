<script lang="ts">
  import { tx } from '../lib/i18n.svelte'
  import Icon from '../components/Icon.svelte'
  import PageHead from '../components/PageHead.svelte'
  import Playing from '../components/Playing.svelte'
  import { lib } from '../lib/library.svelte'
  import { nav } from '../lib/nav.svelte'
  import { queue } from '../lib/queue.svelte'
  import { mpv } from '../lib/player.svelte'
  import { openMenu, shuffle, trackMenu } from '../lib/menu.svelte'
  import { Selection, songGrid, songRow } from '../lib/rows.svelte'
  import { plural, quality, time, totalTime } from '../lib/format'

  let { key }: { key: string } = $props()
  const sel = new Selection()
  const a = $derived(lib.albums.find((x) => x.key === key))
  const discs = $derived(new Set(a?.tracks.map((t) => t.disc ?? 1)).size > 1)
  const mixed = $derived(a ? a.tracks.some((t) => t.artist && t.artist !== a.artist) : false)
  // the album's best quality, as Apple shows it under the track list
  const q = $derived(a ? quality(a.tracks.reduce((b, t) => ((t.sampleRate ?? 0) > (b.sampleRate ?? 0) ? t : b), a.tracks[0])) : null)
</script>

{#if a}
  <PageHead
    art={a.art} title={a.title} zoom={a.tracks[0]?.path}
    meta={[a.year, a.genre, plural(a.tracks.length, 'song'), totalTime(a.duration), q?.badge && tx(q.badge)]}
    play={() => queue.play(a.tracks)} shuffle={() => shuffle(a.tracks)}
  >
    {#snippet by()}<button class="artist" onclick={() => nav.go({ name: 'artists', artist: a.artist })}>{a.artist}</button>{/snippet}
    {#snippet actions()}<button class="icon-btn press" aria-label={tx('More for {0}', a.title)} onclick={(e) => openMenu(e, trackMenu(a.tracks, { album: a }))}><Icon name="DotsThree" size={20} weight="bold" /></button>{/snippet}
  </PageHead>

  <div class="list" {...songGrid(a.tracks.length)}>
    {#each a.tracks as t, i (t.id)}
      {#if discs && (i === 0 || t.disc !== a.tracks[i - 1].disc)}<div class="disc t-sub">{tx('Disc {0}', t.disc ?? 1)}</div>{/if}
      {@const on = queue.current?.id === t.id}
      <div
        class="row"
        class:on
        class:sel={sel.has(i, a.tracks)}
        aria-current={on || undefined}
        {...songRow(sel, a.tracks, i)}
      >
        <span role="gridcell" class="num">{#if on}<Playing paused={mpv.pause} />{:else}{t.track ?? ''}{/if}</span>
        <span role="gridcell" class="ttl ellipsis">{t.title}{#if mixed && t.artist !== a.artist}<span class="t-sub">{' — '}{t.artist}</span>{/if}</span>
        <span role="gridcell" class="tm">{time(t.duration)}</span>
        <span role="gridcell"><button class="more icon-btn" aria-label={tx('More for {0}', t.title)} onclick={(e) => openMenu(e, trackMenu([t], { from: { list: a.tracks, index: i } }))}><Icon name="DotsThree" size={18} weight="bold" /></button></span>
      </div>
    {/each}
  </div>
  {#if q?.detail}<p class="t-sub foot">{q.detail}</p>{/if}
{:else}
  <p class="t-sub">{tx('This album is no longer in your library.')}</p>
{/if}

<style>
  .artist:hover { text-decoration: underline; text-underline-offset: 3px; }
  .list { border-top: 1px solid var(--sep); padding-top: 6px; }
  .disc { padding: 16px 12px 6px; font-weight: 600; }
  .row {
    display: grid; grid-template-columns: 34px 1fr auto 32px; align-items: center; height: calc(40px * var(--density));
    padding: 0 4px 0 12px; border-radius: var(--r-sm);
  }
  .row:hover { background: var(--fill); }
  .row.sel { background: var(--fill-2); }
  .row.on { color: var(--accent); }
  .num { color: var(--text-2); font-variant-numeric: tabular-nums; display: flex; }
  .ttl { min-width: 0; }
  .tm { color: var(--text-2); font-variant-numeric: tabular-nums; padding-right: 6px; }
  .more { opacity: 0; width: 28px; height: 28px; }
  .row:hover .more, .more:focus-visible { opacity: 1; }
  .foot { margin: 14px 12px; }
</style>
