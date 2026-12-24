<script lang="ts" module>
  import Icon from './Icon.svelte'
  import { server } from '../lib/subsonic.svelte'
  import { apple, tidal } from '../lib/services.svelte'
  import Artwork from './Artwork.svelte'
  import { spotify } from '../lib/spotify.svelte'
  import { vocab } from '../lib/learn.svelte'
  import { lib } from '../lib/library.svelte'
  import { nav, ui, type Route } from '../lib/nav.svelte'
  import { folderMenu, newPlaylist, openMenu, playlistMenu, trackMenu } from '../lib/menu.svelte'
  import { arrangePlaylists, type Playlist } from '../lib/library.svelte'
  import { addTo } from '../lib/entries.svelte'
  import { dnd, dropzone, grab, type Drag } from '../lib/dnd.svelte'
  import { shown as shownKeys } from '../lib/keys.svelte'
  import { importPlaylist } from '../lib/playlistio'
  import { openFiles } from '../lib/open'
  import { pins, togglePin } from '../lib/pins.svelte'
  import { settings } from '../lib/settings.svelte'

  type Item = { id: string; label: string; route: Route; icon: string; when?: () => boolean }
  /** Every destination that Settings › Appearance can hide (by id). */
  export const NAV: { group: string; items: Item[] }[] = [
    { group: '', items: [
      { id: 'home', label: 'Home', route: { name: 'home' }, icon: 'House' },
      { id: 'search', label: 'Search', route: { name: 'search' }, icon: 'MagnifyingGlass' },
    ] },
    { group: 'Library', items: [
      { id: 'loved', label: 'Favorites', route: { name: 'loved' }, icon: 'Heart' },
      { id: 'albums', label: 'Albums', route: { name: 'albums' }, icon: 'SquaresFour' },
      { id: 'artists', label: 'Artists', route: { name: 'artists' }, icon: 'MicrophoneStage' },
      { id: 'songs', label: 'Songs', route: { name: 'songs' }, icon: 'MusicNote' },
      { id: 'recent', label: 'Recently Added', route: { name: 'recent' }, icon: 'Clock' },
      { id: 'genres', label: 'Genres', route: { name: 'genres' }, icon: 'Guitar' },
      { id: 'composers', label: 'Composers', route: { name: 'composers' }, icon: 'MusicNotesSimple' },
      { id: 'videos', label: 'Videos', route: { name: 'videos' }, icon: 'FilmStrip' },
    ] },
    { group: 'Sources', items: [
      { id: 'youtube', label: 'YT Music', route: { name: 'ytm' }, icon: 'YoutubeLogo' },
      { id: 'server', label: 'Server', route: { name: 'server' }, icon: 'HardDrives', when: () => !!server.account },
      { id: 'spotify', label: 'Spotify', route: { name: 'spotify' }, icon: 'SpotifyLogo', when: () => !!spotify.user },
      { id: 'apple', label: 'Apple Music', route: { name: 'apple' }, icon: 'AppleLogo', when: () => !!apple.s.user },
      { id: 'tidal', label: 'Tidal', route: { name: 'tidal' }, icon: 'Waves', when: () => !!tidal.s.user },
      { id: 'radio', label: 'Radio & Streams', route: { name: 'radio' }, icon: 'Radio' },
      { id: 'downloads', label: 'Downloads', route: { name: 'downloads' }, icon: 'DownloadSimple' },
      { id: 'providers', label: 'Providers', route: { name: 'providers' }, icon: 'PlugsConnected' },
    ] },
    { group: 'You', items: [
      { id: 'history', label: 'History', route: { name: 'recentPlayed' }, icon: 'ClockCounterClockwise' },
      { id: 'top', label: 'Your Stats', route: { name: 'top' }, icon: 'ChartBar' },
      // appears once a word is saved from Learn mode
      { id: 'vocabulary', label: 'Vocabulary', route: { name: 'vocabulary' }, icon: 'Cards', when: () => vocab.items.length > 0 },
    ] },
  ]
</script>

<script lang="ts">
  import { tx } from '../lib/i18n.svelte'
  import Logo from './Logo.svelte'
  const shown = (it: Item) => !settings.hiddenNav.includes(it.id) && (!it.when || it.when())

  const newMenu = (e: MouseEvent) =>
    openMenu(e, [
      { label: tx('New Playlist'), action: newPlaylist, keys: 'Ctrl+N' },
      { label: tx('New Smart Playlist…'), action: () => (ui.editor = { name: tx('New Smart Playlist') }) },
      'sep',
      { label: tx('Import Playlist (M3U)…'), action: importPlaylist },
    ])
  // album pages belong to the Albums destination, YT Music's pages and its Links & Videos view to YT Music
  const section = $derived(nav.route.name === 'album' ? 'albums' : /^(ytm|youtube)/.test(nav.route.name) ? 'ytm' : nav.route.name)
  const selected = (r: Route) => section === r.name
  let closed = $state<Record<string, boolean>>({})

  // playlists in the order they were arranged: loose ones and folders where their first playlist is
  const tree = $derived.by(() => {
    const out: { folder: string; lists: Playlist[] }[] = []
    for (const p of lib.playlists) {
      const f = p.folder && out.find((x) => x.folder === p.folder)
      if (f) f.lists.push(p)
      else out.push({ folder: p.folder, lists: [p] })
    }
    return out
  })
  const LIST = 'playlists'
  const moving = (d: Drag) => (d.list === LIST ? lib.playlists.find((p) => p.id === d.rows[0]) : undefined)
  /** Puts a dragged playlist beside another one, in the folder that one is in. */
  function beside(d: Drag, p: Playlist, after: boolean) {
    const m = moving(d)
    if (!m || m === p) return
    const rest = lib.playlists.filter((x) => x !== m)
    const at = rest.indexOf(p) + (after ? 1 : 0)
    return arrangePlaylists(rest.toSpliced(at, 0, { ...m, folder: p.folder }))
  }
  /** Into a folder, last. */
  function into(d: Drag, folder: string) {
    const m = moving(d)
    if (m) return arrangePlaylists([...lib.playlists.filter((x) => x !== m), { ...m, folder }])
  }
</script>

{#snippet playlist(p: Playlist, inside: boolean)}
  <button
    class="item press {inside ? 'inside' : ''}" class:sel={nav.route.name === 'playlist' && nav.route.id === p.id} title={p.name}
    onclick={() => nav.root({ name: 'playlist', id: p.id })}
    oncontextmenu={(e) => openMenu(e, playlistMenu(p))}
    onpointerdown={(e) => grab(e, () => ({ label: p.name, tracks: [], list: LIST, rows: [p.id] }))}
    {@attach dropzone({ takes: (d) => (d.tracks.length ? !p.rules : !!moving(d)), drop: (d, after) => (d.tracks.length ? addTo(p, d.tracks) : beside(d, p, after)) })}
    class:drop-into={dnd.drag?.tracks.length}
    class:drop-line={!dnd.drag?.tracks.length}
  >
    <span class="ic">{#if p.rules}<Icon name="Sparkle" size={16} />{:else}<Icon name="Playlist" size={17} />{/if}</span><span class="ellipsis">{p.name}</span>
  </button>
{/snippet}

<nav class="side" class:open={ui.drawer} aria-label={tx('Library')}>
  <div class="brand" data-tauri-drag-region>
    <Logo size={22} />
    <span data-tauri-drag-region>Qistara</span>
  </div>

  <div class="scroll">
    {#each NAV as g (g.group)}
      {@const items = g.items.filter(shown)}
      {#if items.length}
        {#if g.group}
          <button class="head press" aria-expanded={!closed[g.group]} onclick={() => (closed[g.group] = !closed[g.group])}>
            {tx(g.group)}<span class="caret" class:shut={closed[g.group]}><Icon name="CaretDown" size={10} weight="bold" /></span>
          </button>
        {/if}
        {#if !closed[g.group]}
          {#each items as it (it.id)}
            <button class="item press" class:sel={selected(it.route)} title={tx(it.label)} aria-label={tx(it.label)} onclick={() => (nav.root(it.route), it.id === 'search' && ui.search++)}>
              <span class="ic"><Icon name={it.icon} size={17} /></span>{tx(it.label)}
            </button>
          {/each}
        {/if}
      {/if}
    {/each}

    <div class="head row">
      <button class="press grow" aria-expanded={!closed.Playlists} onclick={() => (closed.Playlists = !closed.Playlists)}>
        {tx('Playlists')}<span class="caret" class:shut={closed.Playlists}><Icon name="CaretDown" size={10} weight="bold" /></span>
      </button>
      <button class="add" aria-label={tx('New playlist')} onclick={newMenu}><Icon name="Plus" size={12} weight="bold" /></button>
    </div>
    {#if !closed.Playlists}
      {#each tree as f (f.folder || f.lists[0].id)}
        {#if f.folder}
          {@const id = `folder ${f.folder}`}
          <button
            class="item press drop-into" aria-expanded={!closed[id]} title={f.folder}
            onclick={() => (closed[id] = !closed[id])}
            oncontextmenu={(e) => openMenu(e, folderMenu(f.folder))}
            {@attach dropzone({ takes: (d) => !!moving(d), drop: (d) => into(d, f.folder) })}
          >
            <span class="ic"><Icon name={closed[id] ? 'FolderSimple' : 'FolderOpen'} size={17} /></span><span class="ellipsis">{f.folder}</span>
          </button>
          {#if !closed[id]}{#each f.lists as p (p.id)}{@render playlist(p, true)}{/each}{/if}
        {:else}
          {@render playlist(f.lists[0], false)}
        {/if}
      {/each}
    {/if}

    {#if pins.items.length}
      <div class="head">{tx('Pinned')}</div>
      {#each pins.items as p (p.key)}
        <button
          class="pin press"
          class:sel={nav.route.name === 'album' && nav.route.key === p.key}
          onclick={() => nav.root({ name: 'album', key: p.key })}
          oncontextmenu={(e) => {
            const a = lib.albums.find((x) => x.key === p.key)
            openMenu(e, a ? trackMenu(a.tracks, { album: a }) : [{ label: tx('Unpin from Sidebar'), action: () => togglePin(p) }])
          }}
        >
          <Artwork art={p.art} size="34px" radius="5px" shadow={false} />
          <span class="pt"><span class="ellipsis">{p.title}</span><span class="t-sub">{tx('Album')}</span></span>
        </button>
      {/each}
    {/if}
  </div>

  {#if lib.scan}
    <div class="scan" aria-live="polite">
      <div class="t-sub">{tx('Scanning {0} of {1}', lib.scan.done.toLocaleString(), lib.scan.total.toLocaleString())}</div>
      <div class="bar"><div style:width="{(lib.scan.done / Math.max(1, lib.scan.total)) * 100}%"></div></div>
    </div>
  {/if}
  <div class="foot">
    <button class="item press" onclick={openFiles} title={shownKeys('Ctrl+O')}><span class="ic"><Icon name="FolderOpen" size={17} /></span>{tx('Open File…')}</button>
    <button class="item press" class:sel={section === 'settings'} onclick={() => nav.root({ name: 'settings' })}><span class="ic"><Icon name="Gear" size={17} /></span>{tx('Settings')}</button>
  </div>
</nav>

<style>
  .side {
    width: 236px; flex: none; display: flex; flex-direction: column; min-height: 0;
    padding: 0 10px 10px; background: var(--sidebar); border-right: 1px solid var(--sep);
  }
  /* room for macOS's own traffic lights above the logo */
  :global(.os-macos) .side { padding-top: 30px; }
  .brand { display: flex; align-items: center; gap: 9px; height: var(--bar-h); padding: 0 8px; flex: none; }
  .brand span { font-weight: 700; font-size: 15px; letter-spacing: -0.02em; }
  .scroll { flex: 1; min-height: 0; overflow-y: auto; display: grid; align-content: start; gap: 1px; margin: 0 -4px; padding: 0 4px; }
  .head {
    display: flex; align-items: center; gap: 4px; width: 100%; font-size: 11px; font-weight: 650; color: var(--text-3);
    padding: 14px 10px 5px; text-align: left;
  }
  .head:hover { color: var(--text-2); }
  .caret { display: grid; transition: transform 160ms var(--ease-out); }
  .caret.shut { transform: rotate(-90deg); }
  .head.row { justify-content: space-between; padding-right: 4px; }
  .grow { display: flex; align-items: center; gap: 4px; }
  .item { display: flex; align-items: center; gap: 9px; height: 30px; padding: 0 10px; border-radius: var(--r); text-align: left; min-width: 0; }
  .item:hover, .pin:hover { background: var(--fill); }
  .item.inside { padding-left: 26px; }
  .item.sel, .pin.sel { background: var(--fill-2); font-weight: 550; }
  .ic { display: grid; color: var(--accent); }
  .add { width: 20px; height: 20px; border-radius: var(--r-xs); display: grid; place-items: center; color: var(--text-2); }
  .add:hover { background: var(--fill-2); color: var(--text); }
  .pin { display: flex; align-items: center; gap: 10px; padding: 4px 8px; border-radius: var(--r); text-align: left; min-width: 0; }
  .pt { display: grid; min-width: 0; line-height: 1.3; }
  /* a narrow window keeps the icons (an icon rail); a phone-width one slides the whole sidebar in from the left */
  @media (max-width: 900px) and (min-width: 601px) {
    .side { width: 64px; padding: 0 8px 10px; }
    .brand { justify-content: center; padding: 0; }
    .brand span, .head, .add, .pt, .scan .t-sub { display: none; }
    .item, .item.inside { justify-content: center; padding: 0; height: 40px; font-size: 0; }
    .item :global(.ellipsis) { display: none; }
    .pin { justify-content: center; padding: 4px 0; }
  }
  @media (max-width: 600px) {
    .side {
      position: fixed; z-index: 60; inset: 0 auto 0 0; width: min(280px, 86vw); background: var(--bg-2);
      transform: translateX(-102%); transition: transform 260ms var(--ease-out); box-shadow: var(--shadow-pop);
    }
    .side.open { transform: none; }
  }
  @media (pointer: coarse) { .item { height: 44px; } .pin { padding: 6px 8px; } }
  @media (prefers-reduced-motion: reduce) { .side { transition: none; } }
  .foot { display: grid; gap: 1px; padding-top: 6px; border-top: 1px solid var(--sep); margin-top: 6px; }
  .scan { padding: 8px 10px 6px; }
  .bar { height: 3px; margin-top: 6px; border-radius: 2px; background: var(--fill-2); overflow: hidden; }
  .bar div { height: 100%; background: var(--accent); transition: width 200ms; }
</style>
