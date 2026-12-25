<script lang="ts" module>
  import Icon from './Icon.svelte'
  import { serverName, servers } from '../lib/servers.svelte'
  import { apple, tidal } from '../lib/services.svelte'
  import Artwork from './Artwork.svelte'
  import { spotify } from '../lib/spotify.svelte'
  import { vocab } from '../lib/learn.svelte'
  import { lib } from '../lib/library.svelte'
  import { nav, ui, type Route } from '../lib/nav.svelte'
  import { folderMenu, newPlaylist, openMenu, playlistMenu, trackMenu } from '../lib/menu.svelte'
  import { arrangePlaylists, type Playlist } from '../lib/library.svelte'
  import { addTo, playlistTracks } from '../lib/entries.svelte'
  import { waiting } from '../lib/downloads.svelte'
  import { dnd, dropzone, grab, type Drag } from '../lib/dnd.svelte'
  import { withKeys } from '../lib/keys.svelte'
  import { plural } from '../lib/format'
  import { importPlaylist } from '../lib/playlistio'
  import { openFiles } from '../lib/open'
  import { pins, togglePin } from '../lib/pins.svelte'
  import { settings } from '../lib/settings.svelte'

  type Item = { id: string; label: string; route: Route; icon: string; when?: () => boolean; /** a name of yours: never translated */ own?: boolean }
  /** The library's pages: one place in the sidebar, tabs over the page (TopBar), and each a row of its own when opened. */
  export const LIBRARY: Item[] = [
    { id: 'albums', label: 'Albums', route: { name: 'albums' }, icon: 'SquaresFour' },
    { id: 'artists', label: 'Artists', route: { name: 'artists' }, icon: 'MicrophoneStage' },
    { id: 'songs', label: 'Songs', route: { name: 'songs' }, icon: 'MusicNote' },
    { id: 'recent', label: 'Recently Added', route: { name: 'recent' }, icon: 'Clock' },
    { id: 'genres', label: 'Genres', route: { name: 'genres' }, icon: 'Guitar' },
    { id: 'composers', label: 'Composers', route: { name: 'composers' }, icon: 'MusicNotesSimple' },
    { id: 'videos', label: 'Videos', route: { name: 'videos' }, icon: 'FilmStrip' },
  ]
  /** Every destination that Settings › Appearance can hide (by id), and that Quick Search opens. */
  export const NAV: { group: string; items: Item[] }[] = [
    { group: '', items: [
      { id: 'home', label: 'Home', route: { name: 'home' }, icon: 'House' },
      { id: 'loved', label: 'Favorites', route: { name: 'loved' }, icon: 'Heart' },
      { id: 'history', label: 'History', route: { name: 'recentPlayed' }, icon: 'ClockCounterClockwise' },
      { id: 'top', label: 'Your Stats', route: { name: 'top' }, icon: 'ChartBar' },
      // appears once a word is saved from Learn mode
      { id: 'vocabulary', label: 'Vocabulary', route: { name: 'vocabulary' }, icon: 'Cards', when: () => vocab.items.length > 0 },
    ] },
    { group: 'Library', items: LIBRARY },
    { group: 'Sources', items: [
      { id: 'youtube', label: 'YT Music', route: { name: 'ytm' }, icon: 'YoutubeLogo' },
      { id: 'spotify', label: 'Spotify', route: { name: 'spotify' }, icon: 'SpotifyLogo', when: () => !!spotify.user },
      { id: 'apple', label: 'Apple Music', route: { name: 'apple' }, icon: 'AppleLogo', when: () => !!apple.s.user },
      { id: 'tidal', label: 'Tidal', route: { name: 'tidal' }, icon: 'Waves', when: () => !!tidal.s.user },
      { id: 'radio', label: 'Radio & Streams', route: { name: 'radio' }, icon: 'Radio' },
      { id: 'downloads', label: 'Downloads', route: { name: 'downloads' }, icon: 'DownloadSimple' },
      { id: 'providers', label: 'Accounts', route: { name: 'providers' }, icon: 'UserCircle' },
    ] },
  ]
  /** Not hidden in Settings › Appearance, and there at all. */
  export const visible = (it: Item) => !settings.hiddenNav.includes(it.id) && (!it.when || it.when())
  /** Your servers, a place each. */
  export const serverItems = (): Item[] => servers.list.map((s) => ({ id: `server-${s.id}`, label: serverName(s), route: { name: 'server', id: s.id }, icon: 'HardDrives', own: true }))
</script>

<script lang="ts">
  import { tx } from '../lib/i18n.svelte'
  import Logo from './Logo.svelte'
  let width = $state(1280)
  // icons only: when asked for (Ctrl+B), and by itself in a narrow window (a phone-width one slides the sidebar in)
  const rail = $derived(width > 600 && (settings.rail || width <= 900))

  const newMenu = (e: MouseEvent) =>
    openMenu(e, [
      { label: tx('New Playlist'), action: newPlaylist, keys: 'Ctrl+N' },
      { label: tx('New Smart Playlist…'), action: () => (ui.editor = { name: tx('New Smart Playlist') }) },
      'sep',
      { label: tx('Import from a Link…'), action: () => (ui.importLink = '') },
      { label: tx('Import Playlist (M3U)…'), action: importPlaylist },
    ])
  // album pages belong to the library, YT Music's pages and its Links & Videos view to YT Music
  const section = $derived.by(() => {
    const r = nav.route
    if (r.name === 'server') return `server-${r.id}`
    if (r.name === 'serverPage') return `server-${r.server}`
    return r.name === 'album' ? 'albums' : /^(ytm|youtube)/.test(r.name) ? 'ytm' : r.name
  })
  const selected = (it: Item) => section === (it.route.name === 'server' ? it.id : it.route.name)
  const inLibrary = $derived(LIBRARY.some(selected))
  // the library opens on the page it was left on
  let lastLibrary = $state(LIBRARY[0])
  $effect(() => void (lastLibrary = LIBRARY.find(selected) ?? lastLibrary))
  const covers = $derived(new Map(lib.playlists.map((p) => [p.id, playlistTracks(p).find((t) => t.art)?.art ?? null])))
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

<svelte:window bind:innerWidth={width} />

{#snippet item(it: Item, inside = false)}
  {@const label = it.own ? it.label : tx(it.label)}
  {@const on = selected(it)}
  <button class="item press" class:inside class:sel={on} aria-current={on ? 'page' : undefined} title={label} aria-label={label} onclick={() => nav.root(it.route)}>
    <span class="ic"><Icon name={it.icon} size={18} /></span><span class="ellipsis">{label}</span>
    {#if it.id === 'downloads' && waiting()}<span class="n">{waiting()}</span>{/if}
  </button>
{/snippet}

{#snippet playlist(p: Playlist, inside: boolean)}
  {@const on = nav.route.name === 'playlist' && nav.route.id === p.id}
  <button
    class="item list press {inside ? 'inside' : ''}" class:sel={on} aria-current={on ? 'page' : undefined} title={p.name}
    onclick={() => nav.root({ name: 'playlist', id: p.id })}
    oncontextmenu={(e) => openMenu(e, playlistMenu(p))}
    onpointerdown={(e) => grab(e, () => ({ label: p.name, tracks: [], list: LIST, rows: [p.id] }))}
    {@attach dropzone({ takes: (d) => (d.tracks.length ? !p.rules : !!moving(d)), drop: (d, after) => (d.tracks.length ? addTo(p, d.tracks) : beside(d, p, after)) })}
    class:drop-into={dnd.drag?.tracks.length}
    class:drop-line={!dnd.drag?.tracks.length}
  >
    <Artwork art={covers.get(p.id) ?? null} size="34px" radius="var(--r-sm)" shadow={false} />
    <span class="two"><span class="ellipsis">{p.name}</span><span class="t-sub ellipsis">{p.rules ? tx('Smart Playlist') : plural(p.items.length, 'song')}</span></span>
  </button>
{/snippet}

<nav class="side" class:open={ui.drawer} class:rail aria-label={tx('Sidebar')}>
  <div class="brand" data-tauri-drag-region>
    <Logo size={22} />
    <span data-tauri-drag-region>Qistara</span>
    {#if width > 900}<button class="icon-btn press fold" aria-label={rail ? tx('Widen the sidebar') : tx('Fold the sidebar')} title={withKeys(rail ? 'Widen the sidebar' : 'Fold the sidebar', 'Ctrl+B')} onclick={() => (settings.rail = !settings.rail)}><Icon name="SidebarSimple" size={16} /></button>{/if}
  </div>

  <div class="scroll">
    {#each NAV[0].items.filter(visible).slice(0, 1) as it (it.id)}{@render item(it)}{/each}
    {#if LIBRARY.some(visible)}
      <div class="lib">
        <button class="item press" class:sel={inLibrary && !settings.libraryOpen} aria-current={inLibrary ? 'page' : undefined} title={tx('Library')} aria-label={tx('Library')} onclick={() => nav.root(lastLibrary.route)}>
          <span class="ic"><Icon name="SquaresFour" size={18} /></span><span class="ellipsis">{tx('Library')}</span>
        </button>
        <button class="more press" aria-expanded={settings.libraryOpen} aria-label={tx('All pages of the library')} onclick={() => (settings.libraryOpen = !settings.libraryOpen)}><span class="caret" class:shut={!settings.libraryOpen}><Icon name="CaretDown" size={11} weight="bold" /></span></button>
      </div>
      {#if settings.libraryOpen}{#each LIBRARY.filter(visible) as it (it.id)}{@render item(it, true)}{/each}{/if}
    {/if}
    {#each NAV[0].items.filter(visible).slice(1) as it (it.id)}{@render item(it)}{/each}

    <div class="head"><span>{tx('Sources')}</span></div>
    {#each [NAV[2].items[0], ...serverItems(), ...NAV[2].items.slice(1, -1)].filter(visible) as it (it.id)}{@render item(it)}{/each}

    <div class="head">
      <button class="press grow" aria-expanded={!closed.Playlists} onclick={() => (closed.Playlists = !closed.Playlists)}>
        {tx('Playlists')}<span class="caret" class:shut={closed.Playlists}><Icon name="CaretDown" size={10} weight="bold" /></span>
      </button>
      <button class="add press" aria-label={tx('New playlist')} title={tx('New playlist')} onclick={newMenu}><Icon name="Plus" size={13} weight="bold" /></button>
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
            <span class="ic"><Icon name={closed[id] ? 'FolderSimple' : 'FolderOpen'} size={18} /></span><span class="ellipsis">{f.folder}</span>
          </button>
          {#if !closed[id]}{#each f.lists as p (p.id)}{@render playlist(p, true)}{/each}{/if}
        {:else}
          {@render playlist(f.lists[0], false)}
        {/if}
      {:else}
        <p class="none t-sub">{tx('Drag songs here once you have a playlist, or start one with +.')}</p>
      {/each}
      {#each pins.items as p (p.key)}
        {@const on = nav.route.name === 'album' && nav.route.key === p.key}
        <button
          class="item list press" class:sel={on} aria-current={on ? 'page' : undefined} title={p.title}
          onclick={() => nav.root({ name: 'album', key: p.key })}
          oncontextmenu={(e) => {
            const a = lib.albums.find((x) => x.key === p.key)
            openMenu(e, a ? trackMenu(a.tracks, { album: a }) : [{ label: tx('Unpin from Sidebar'), action: () => togglePin(p) }])
          }}
        >
          <Artwork art={p.art} size="34px" radius="var(--r-sm)" shadow={false} />
          <span class="two"><span class="ellipsis">{p.title}</span><span class="t-sub">{tx('Album')}</span></span>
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
    <button class="item press" onclick={openFiles} title={withKeys('Open File…', 'Ctrl+O')} aria-label={tx('Open File…')}><span class="ic"><Icon name="FolderOpen" size={18} /></span><span class="ellipsis">{tx('Open File…')}</span></button>
    <button class="item press" class:sel={section === 'settings'} aria-current={section === 'settings' ? 'page' : undefined} title={withKeys('Settings', 'Ctrl+,')} aria-label={tx('Settings')} onclick={() => nav.root({ name: 'settings' })}><span class="ic"><Icon name="Gear" size={18} /></span><span class="ellipsis">{tx('Settings')}</span></button>
  </div>
</nav>

<style>
  .side {
    width: 248px; flex: none; display: flex; flex-direction: column; min-height: 0;
    padding: 0 10px 10px; background: var(--sidebar); border-right: 1px solid var(--sep);
  }
  /* room for macOS's own traffic lights above the logo */
  :global(.os-macos) .side { padding-top: 30px; }
  .brand { display: flex; align-items: center; gap: 9px; height: var(--top-h); padding: 0 2px 0 10px; flex: none; }
  .brand span { flex: 1; font-weight: 700; font-size: 15px; letter-spacing: -0.02em; }
  .fold { opacity: 0; transition: opacity 120ms; }
  .side:hover .fold, .fold:focus-visible { opacity: 1; }
  .scroll { flex: 1; min-height: 0; overflow-y: auto; overscroll-behavior: contain; display: grid; align-content: start; gap: 1px; margin: 0 -4px; padding: 2px 4px 8px; }
  .head { display: flex; align-items: center; justify-content: space-between; padding: 18px 4px 6px 10px; font-size: 12px; font-weight: 600; color: var(--text-2); }
  .head .grow:hover { color: var(--text); }
  .caret { display: grid; transition: transform 160ms var(--ease-out); }
  .caret.shut { transform: rotate(-90deg); }
  .grow { display: flex; align-items: center; gap: 5px; }
  .item { display: flex; align-items: center; gap: 12px; width: 100%; height: 34px; padding: 0 10px; border-radius: var(--r); text-align: left; min-width: 0; font-size: 13.5px; }
  .item:hover { background: var(--fill); }
  .item.inside { padding-left: 30px; }
  .item.sel { background: var(--fill-2); font-weight: 600; }
  /* only where you are has colour */
  .ic { display: grid; color: var(--text-2); }
  .sel .ic { color: var(--accent); }
  .item.list { height: 46px; padding: 0 8px; }
  .item.list.inside { padding-left: 28px; }
  .two { min-width: 0; display: grid; line-height: 1.32; }
  .two .t-sub { font-weight: 400; }
  .n { margin-left: auto; min-width: 18px; height: 18px; padding: 0 5px; border-radius: 9px; background: var(--accent); color: var(--on-accent); font-size: 11px; font-weight: 700; line-height: 18px; text-align: center; }
  .lib { position: relative; }
  .more { position: absolute; right: 4px; top: 4px; width: 26px; height: 26px; display: grid; place-items: center; border-radius: var(--r-sm); color: var(--text-3); }
  .more:hover { background: var(--fill-2); color: var(--text); }
  .add { width: 24px; height: 24px; border-radius: 50%; display: grid; place-items: center; color: var(--text-2); }
  .add:hover { background: var(--fill-2); color: var(--text); }
  .none { margin: 2px 10px; line-height: 1.45; }
  /* icons and covers only */
  .rail { width: 64px; padding: 0 8px 10px; }
  .rail .brand { justify-content: center; padding: 0; }
  .rail .brand span, .rail .head, .rail .more, .rail .none, .rail .two, .rail .scan .t-sub, .rail .item > .ellipsis, .rail .fold { display: none; }
  /* a bar beside them would push them off the logo's line */
  .rail .scroll::-webkit-scrollbar { width: 0; }
  .rail .item, .rail .item.inside { justify-content: center; padding: 0; height: 40px; position: relative; }
  .rail .item.list, .rail .item.list.inside { height: 44px; }
  .rail .n { position: absolute; top: 3px; right: 4px; min-width: 15px; height: 15px; padding: 0 3px; font-size: 9.5px; line-height: 15px; }
  @media (max-width: 600px) {
    .side {
      position: fixed; z-index: 60; inset: 0 auto 0 0; width: min(290px, 86vw); background: var(--bg-2);
      transform: translateX(-102%); transition: transform 260ms var(--ease-out); box-shadow: var(--shadow-pop);
    }
    .side.open { transform: none; }
  }
  @media (pointer: coarse) { .item { height: 44px; } }
  @media (prefers-reduced-motion: reduce) { .side { transition: none; } }
  .foot { display: grid; gap: 1px; padding-top: 6px; border-top: 1px solid var(--sep); margin-top: 6px; }
  .scan { padding: 8px 10px 6px; }
  .bar { height: 3px; margin-top: 6px; border-radius: 2px; background: var(--fill-2); overflow: hidden; }
  .bar div { height: 100%; background: var(--accent); transition: width 200ms; }
</style>
