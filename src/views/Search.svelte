<script lang="ts">
  import { tx } from '../lib/i18n.svelte'
  import { why } from '../lib/why'
  import { activate } from '../lib/touch'
  import Artwork from '../components/Artwork.svelte'
  import AlbumGrid from './AlbumGrid.svelte'
  import Videos from './Videos.svelte'
  import { search } from '../lib/library.svelte'
  import { nav, toast } from '../lib/nav.svelte'
  import RemoteGrid from '../components/RemoteGrid.svelte'
  import TrackTable from '../components/TrackTable.svelte'
  import { ask, cardTracks, openPage, serverName, servers, type Page, type Server } from '../lib/servers.svelte'
  import { queue } from '../lib/queue.svelte'
  import { openMenu, serverMenu, trackMenu } from '../lib/menu.svelte'
  import { time } from '../lib/format'
  import Icon from '../components/Icon.svelte'
  import { isYouTubeLink } from '../lib/videolink'
  import { followLink, knowsLink } from '../lib/open'
  import { openSearch } from '../lib/ytmusic.svelte'

  const r = $derived(search(nav.query))
  const q = $derived(nav.query.trim())
  const empty = $derived(!r.songs.length && !r.albums.length && !r.artists.length && !r.videos.length)

  // your servers' answers, a moment after you stop typing
  let there = $state.raw<{ s: Server; p: Page }[]>([])
  $effect(() => {
    const [now, list] = [q, servers.list.filter((s) => s.ready)]
    if (now.length < 2 || !list.length || knowsLink(now)) return void (there = [])
    const t = setTimeout(async () => {
      const found = await Promise.all(list.map((s) => ask(s.id, { call: 'search', query: now }).then((p) => ({ s, p }), () => null)))
      if (now === q) there = found.filter((f): f is { s: Server; p: Page } => !!f && f.p.tracks.length + f.p.items.length > 0)
    }, 350)
    return () => clearTimeout(t)
  })
</script>

{#if !q}
  <p class="t-sub">{tx('Search your songs, albums, artists and videos, or paste a YouTube link.')}</p>
{:else if knowsLink(q)}
  {@const yt = isYouTubeLink(q)}
  <h1 class="t-title">{yt ? tx('YouTube link') : tx('Playlist link')}</h1>
  <p class="t-sub">{yt ? tx('Press Enter to open it.') : tx('Press Enter to import it as a playlist of yours.')}</p>
  <button class="btn primary press" onclick={() => followLink(q)}><Icon name={yt ? 'YoutubeLogo' : 'Playlist'} size={15} />{yt ? tx('Open Link') : tx('Import')}</button>
{:else if empty && !there.length}
  <h1 class="t-title">{tx('No results')}</h1>
  <p class="t-sub">{tx('Nothing in your library matches “{0}”.', nav.query)}</p>
{:else}
  {#if r.artists.length}
    <h2 class="t-h2">{tx('Artists')}</h2>
    <div class="artists" data-scroll>
      {#each r.artists as a (a.name)}
        <button class="artist press" onclick={() => nav.go({ name: 'artists', artist: a.name })}>
          <Artwork art={a.art} size="96px" radius="50%" />
          <span class="ellipsis">{a.name}</span>
        </button>
      {/each}
    </div>
  {/if}
  {#if r.songs.length}
    <h2 class="t-h2">{tx('Songs')}</h2>
    <div class="songs">
      {#each r.songs.slice(0, 12) as t, i (t.id)}
        <button class="song" {...activate(() => queue.play(r.songs, i))} oncontextmenu={(e) => openMenu(e, trackMenu([t], { from: { list: r.songs, index: i } }))}>
          <Artwork art={t.art} size="40px" radius="4px" shadow={false} />
          <span class="txt"><span class="ellipsis">{t.title}</span><span class="t-sub ellipsis">{t.artist} — {t.album}</span></span>
          <span class="t-sub">{time(t.duration)}</span>
        </button>
      {/each}
    </div>
  {/if}
  {#if r.albums.length}
    <h2 class="t-h2">{tx('Albums')}</h2>
    <AlbumGrid albums={r.albums} />
  {/if}
  {#if r.videos.length}
    <div class="vids"><Videos videos={r.videos} title={tx('Videos')} /></div>
  {/if}
{/if}
{#each there as { s, p } (s.id)}
  <h2 class="t-h2 on">{tx('On {0}', serverName(s))}</h2>
  {#if p.items.length}<RemoteGrid items={p.items} row onopen={(i) => openPage(s.id, i.kind as 'album', i.id)} onplay={(i) => void cardTracks(s.id, i).then((t) => queue.play(t), (e) => toast(why(e)))} menu={(i) => serverMenu(s.id, i)} />{/if}
  {#if p.tracks.length}<TrackTable tracks={p.tracks.slice(0, 12)} />{/if}
{/each}
{#if q && !knowsLink(q)}
  <!-- asked only when pressed: searching your library stays on this computer -->
  <button class="btn press online" onclick={() => openSearch(q)}><Icon name="MusicNotes" size={15} />{tx('Search YT Music for “{0}”', q)}</button>
{/if}

<style>
  h2 { margin: 28px 0 14px; }
  h2:first-child { margin-top: 0; }
  .artists { display: flex; gap: 20px; overflow-x: auto; padding-bottom: 6px; }
  .artist { display: grid; justify-items: center; gap: 8px; width: 110px; flex: none; }
  .artist span { max-width: 100%; }
  .songs { display: grid; grid-template-columns: repeat(auto-fill, minmax(320px, 1fr)); gap: 2px 20px; }
  .song { display: flex; align-items: center; gap: 12px; padding: 6px 8px; border-radius: var(--r); text-align: left; min-width: 0; }
  .song:hover { background: var(--fill); }
  .txt { flex: 1; min-width: 0; display: grid; }
  .vids { margin-top: 28px; }
  .online { margin-top: 28px; max-width: 100%; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
</style>
