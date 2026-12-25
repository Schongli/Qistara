<script lang="ts">
  import { tx } from '../lib/i18n.svelte'
  import { tick } from 'svelte'
  import Icon from '../components/Icon.svelte'
  import { exportPlaylist } from '../lib/playlistio'
  import PageHead from '../components/PageHead.svelte'
  import TrackTable from '../components/TrackTable.svelte'
  import { lib, setPlaylistItems, updatePlaylist, type Track } from '../lib/library.svelte'
  import { addTo, playlistTracks } from '../lib/entries.svelte'
  import type { Drag } from '../lib/dnd.svelte'
  import { removePlaylist, shuffle } from '../lib/menu.svelte'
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

<PageHead
  art={covers[0] ?? null} {covers} title={p?.name ?? title}
  meta={[plural(tracks.length, 'song'), tracks.length && totalTime(duration)]} note={subtitle || (rules ? describe(rules) : '')}
  play={tracks.length ? () => queue.play(tracks) : null} shuffle={tracks.length ? () => shuffle(tracks) : null}
>
  {#snippet name()}
    {#if renaming}
      <input class="rename" {@attach field} bind:value={draft} onblur={() => rename()} onkeydown={(e) => (e.key === 'Enter' ? rename() : e.key === 'Escape' && (e.stopPropagation(), rename(false)))} aria-label={tx('Playlist name')} spellcheck="false" />
    {:else}
      <!-- svelte-ignore a11y_no_noninteractive_element_interactions (the pencil does the same) -->
      <h1 ondblclick={startRename}>{p?.name ?? title}</h1>
    {/if}
  {/snippet}
  {#snippet actions()}
    {#if p && rules}
      <button class="btn press" onclick={() => (ui.editor = { id: p.id, name: p.name, rules })}><Icon name="Gear" size={14} />{tx('Edit Rules')}</button>
    {/if}
    {#if p}<button class="icon-btn press" aria-label={tx('Rename playlist')} title={tx('Rename playlist')} onclick={startRename}><Icon name="PencilSimple" size={17} /></button>{/if}
    <button class="icon-btn press" aria-label={tx('Export playlist as M3U8')} title={tx('Export as M3U8')} onclick={() => exportPlaylist(p?.name ?? title, tracks)} disabled={!tracks.length}><Icon name="Export" size={17} /></button>
    {#if p}<button class="icon-btn press" aria-label={tx('Delete playlist')} title={tx('Delete playlist')} onclick={() => p && removePlaylist(p)}><Icon name="Trash" size={17} /></button>{/if}
  {/snippet}
</PageHead>

<TrackTable
  {tracks}
  {list}
  ondropped={list ? dropped : undefined}
  onremove={p && list ? (rows) => setPlaylistItems(p.id, p.items.filter((_, i) => !rows.includes(i))) : undefined}
/>

<style>
  h1, .rename { margin: 0; font-size: clamp(30px, 4.4vw, 56px); font-weight: 750; line-height: 1.04; letter-spacing: -0.033em; }
  h1 { text-wrap: balance; overflow-wrap: anywhere; unicode-bidi: plaintext; }
  .rename { width: 100%; border: 0; outline: none; background: var(--fill-2); border-radius: var(--r-sm); padding: 0 8px; }
</style>
