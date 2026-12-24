<script lang="ts">
  import { tx } from '../lib/i18n.svelte'
  import { tick } from 'svelte'
  import Icon from '../components/Icon.svelte'
  import { exportPlaylist } from '../lib/playlistio'
  import Artwork from '../components/Artwork.svelte'
  import TrackTable from '../components/TrackTable.svelte'
  import { lib, setPlaylistItems, updatePlaylist, type Track } from '../lib/library.svelte'
  import { addTo, playlistTracks } from '../lib/entries.svelte'
  import type { Drag } from '../lib/dnd.svelte'
  import { removePlaylist } from '../lib/menu.svelte'
  import { describe, type Rules } from '../lib/smart'
  import { ui } from '../lib/nav.svelte'
  import { queue } from '../lib/queue.svelte'
  import { moveRows } from '../lib/select'
  import { plural, totalTime } from '../lib/format'

  // songs: a list Qistara keeps itself (Favorites, History) instead of playlist `id`
  let { id = null, title = '', songs = null, subtitle = '' }: { id?: number | null; title?: string; songs?: Track[] | null; subtitle?: string } = $props()

  const p = $derived(id === null ? null : lib.playlists.find((x) => x.id === id))
  const rules = $derived<Rules | null>(p?.rules ? JSON.parse(p.rules) : null)
  const tracks = $derived<Track[]>(songs ?? (p ? playlistTracks(p) : []))
  const list = $derived(p && !rules ? `playlist ${p.id}` : undefined)
  function dropped(d: Drag, at: number, after: boolean) {
    if (!p) return
    if (d.list === list) void setPlaylistItems(p.id, moveRows(p.items, d.rows, at, after))
    else void addTo(p, d.tracks, after ? at + 1 : at)
  }
  // a 2x2 mosaic of different albums, like Apple Music playlist art
  const covers = $derived([...new Set(tracks.map((t) => t.art).filter(Boolean))].slice(0, 4) as string[])
  const duration = $derived(tracks.reduce((s, t) => s + t.duration, 0))

  const renaming = $derived(!!p && ui.rename === p.id)
  let draft = $state('')
  function startRename() {
    if (p) ui.rename = p.id
  }
  function rename(save = true) {
    if (!renaming) return
    ui.rename = null
    if (save && p && draft.trim() && draft.trim() !== p.name) updatePlaylist(p.id, draft.trim(), p.rules)
  }
  const field = (el: HTMLInputElement) => {
    draft = p?.name ?? ''
    void tick().then(() => (el.focus(), el.select()))
  }
</script>

<header class="head">
  <div class="art">
    {#if covers.length >= 4}
      <div class="mosaic">{#each covers as c (c)}<Artwork art={c} radius="0" shadow={false} />{/each}</div>
    {:else}
      <Artwork art={covers[0] ?? null} />
    {/if}
  </div>
  <div class="info">
    {#if rules || songs}<div class="kind"><Icon name="Sparkle" size={12} weight="fill" /> {tx('Smart Playlist')}</div>{:else}<div class="kind">{tx('Playlist')}</div>{/if}
    {#if renaming}
      <input class="t-title rename" {@attach field} bind:value={draft} onblur={() => rename()} onkeydown={(e) => (e.key === 'Enter' ? rename() : e.key === 'Escape' && (e.stopPropagation(), rename(false)))} aria-label={tx('Playlist name')} spellcheck="false" />
    {:else}
      <h1 class="t-title" ondblclick={startRename}>{p?.name ?? title}</h1>
    {/if}
    <p class="t-sub">{subtitle || (rules ? describe(rules) : '')}</p>
    <p class="t-sub">{plural(tracks.length, 'song')}{tracks.length ? `, ${totalTime(duration)}` : ''}</p>
    <div class="actions">
      <button class="btn primary press" onclick={() => queue.play(tracks)} disabled={!tracks.length}><Icon name="Play" size={14} weight="fill" />{tx('Play')}</button>
      <button class="btn press" onclick={() => queue.play(tracks, Math.floor(Math.random() * tracks.length), true)} disabled={!tracks.length}><Icon name="Shuffle" size={14} weight="bold" />{tx('Shuffle')}</button>
      {#if p && rules}
        <button class="btn press" onclick={() => (ui.editor = { id: p.id, name: p.name, rules })}><Icon name="Gear" size={14} />{tx('Edit Rules')}</button>
      {/if}
      <button class="icon-btn press" aria-label={tx('Export playlist as M3U8')} title={tx('Export as M3U8')} onclick={() => exportPlaylist(p?.name ?? title, tracks)} disabled={!tracks.length}><Icon name="Export" size={16} /></button>
      {#if p}
        <button class="icon-btn press" aria-label={tx('Rename playlist')} title={tx('Rename playlist')} onclick={startRename}><Icon name="PencilSimple" size={16} /></button>
        <button class="icon-btn press" aria-label={tx('Delete playlist')} title={tx('Delete playlist')} onclick={() => p && removePlaylist(p)}><Icon name="Trash" size={16} /></button>
      {/if}
    </div>
  </div>
</header>

<TrackTable
  {tracks}
  {list}
  ondropped={list ? dropped : undefined}
  onremove={p && list ? (rows) => setPlaylistItems(p.id, p.items.filter((_, i) => !rows.includes(i))) : undefined}
/>

<style>
  .head { display: flex; flex-wrap: wrap; gap: 28px; align-items: flex-end; margin-bottom: 26px; }
  @media (max-width: 600px) { .head { gap: 16px; } .head > :first-child { width: min(200px, 60vw); } }
  .art { width: 236px; flex: none; }
  .mosaic { display: grid; grid-template-columns: 1fr 1fr; border-radius: var(--r-art); overflow: hidden; box-shadow: var(--shadow-art); }
  .info { min-width: 0; padding-bottom: 4px; }
  .kind { display: flex; align-items: center; gap: 5px; font-size: 11px; font-weight: 650; text-transform: uppercase; letter-spacing: 0.04em; color: var(--accent); margin-bottom: 4px; }
  h1 { margin: 0; }
  .rename { border: 0; outline: none; background: var(--fill); border-radius: var(--r-sm); padding: 0 6px; width: 100%; }
  p { margin: 4px 0 0; }
  .actions { display: flex; gap: 10px; align-items: center; margin-top: 16px; }
  .btn:disabled { opacity: 0.5; }
</style>
