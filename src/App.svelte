<script lang="ts">
  import { tx } from './lib/i18n.svelte'
  import { tick, untrack } from 'svelte'
  import Sidebar, { LIBRARY } from './components/Sidebar.svelte'
  import TopBar from './components/TopBar.svelte'
  import PlayerBar from './components/PlayerBar.svelte'
  import RightPanel from './components/RightPanel.svelte'
  import Caps from './components/Caps.svelte'
  import Home from './views/Home.svelte'
  import Downloads from './views/Downloads.svelte'
  import YouTube from './views/YouTube.svelte'
  import YtMusic from './views/YtMusic.svelte'
  import YtmPage from './views/YtmPage.svelte'
  import Providers from './views/Providers.svelte'
  import Server from './views/Server.svelte'
  import ServerPage from './views/ServerPage.svelte'
  import ServiceView from './views/ServiceView.svelte'
  import ContextMenu from './components/ContextMenu.svelte'
  import NowPlaying from './components/NowPlaying.svelte'
  import VideoView from './components/VideoView.svelte'
  import MiniPlayer from './components/MiniPlayer.svelte'
  import AlbumGrid from './views/AlbumGrid.svelte'
  import AlbumView from './views/AlbumView.svelte'
  import Songs from './views/Songs.svelte'
  import Artists from './views/Artists.svelte'
  import Genres from './views/Genres.svelte'
  import Videos from './views/Videos.svelte'
  import Search from './views/Search.svelte'
  import Settings from './views/Settings.svelte'
  import Welcome from './views/Welcome.svelte'
  import PlaylistView from './views/PlaylistView.svelte'
  import Top from './views/Top.svelte'
  import EqView from './views/EqView.svelte'
  import RadioView from './views/Radio.svelte'
  import SpotifyView from './views/Spotify.svelte'
  import Vocabulary from './views/Vocabulary.svelte'
  import Composers from './views/Composers.svelte'
  import Duplicates from './views/Duplicates.svelte'
  import SmartEditor from './components/SmartEditor.svelte'
  import SurahPicker from './components/SurahPicker.svelte'
  import CoverView from './components/CoverView.svelte'
  import ImportLink from './components/ImportLink.svelte'
  import TagEditor from './components/TagEditor.svelte'
  import { createPlaylist, updatePlaylist } from './lib/library.svelte'
  import type { Rules } from './lib/smart'
  import { lib } from './lib/library.svelte'
  import { favorites, history } from './lib/entries.svelte'
  import DragGhost from './components/DragGhost.svelte'
  import AddTo from './components/AddTo.svelte'
  import ToFolder from './components/ToFolder.svelte'
  import { nav, ui } from './lib/nav.svelte'
  import { queue } from './lib/queue.svelte'
  import { mpv, startMpv } from './lib/player.svelte'
  import { combo, shortcutFor } from './lib/shortcuts'
  import { KEYS, showingVideo } from './lib/keys.svelte'
  import { settings } from './lib/settings.svelte'
  import { servers } from './lib/servers.svelte'
  import { saved } from './lib/ytsaved.svelte'
  import QuickSearch from './components/QuickSearch.svelte'
  import Backdrop from './components/Backdrop.svelte'
  import ShortcutsSheet from './components/ShortcutsSheet.svelte'
  import MusicVideoSheet from './components/MusicVideoSheet.svelte'
  import PlaybackSetup from './components/PlaybackSetup.svelte'
  import { pasteLink } from './lib/open'
  import './lib/media.svelte'
  import './lib/lyrics.svelte'
  import './lib/stats.svelte'
  import './lib/eq.svelte'
  import './lib/lastfm.svelte'
  import './lib/sleep.svelte'
  import './lib/appearance.svelte'
  import './lib/discord.svelte'
  import './lib/notch.svelte'
  import './lib/touch'
  import './lib/session.svelte'
  import './lib/skip.svelte'
  import './lib/update.svelte'
  import { takeOpened } from './lib/desktop.svelte'
  import { capture, restore } from './lib/scrollmemo'

  startMpv().then(() => lib.load()).then(() => queue.restore(lib.byId)).then(takeOpened)
  /** "Not Now" on the card that says how to get playback working (PlaybackSetup) */
  let setupClosed = $state(false)

  let content = $state<HTMLDivElement>()
  const r = $derived(nav.route)
  // full-height views manage their own scrolling (virtual lists, split panes)
  const fixed = $derived(r.name === 'songs' || r.name === 'artists' || r.name === 'composers')
  // the library's pages are tabs of one place, under the bar
  const tabs = $derived(LIBRARY.some((i) => i.route.name === r.name))

  // the bar gets a ground of its own once the page (or a list in it) has scrolled under it
  function scrolled(e: Event) {
    const el = e.target as HTMLElement
    if (el === content || (el.dataset.scroll !== undefined && el.scrollHeight > el.clientHeight + 1)) ui.scrolled = el.scrollTop > 6
  }

  async function saveSmart(name: string, rules: Rules) {
    const e = ui.editor
    ui.editor = null
    if (e?.id) await updatePlaylist(e.id, name, JSON.stringify(rules))
    else nav.root({ name: 'playlist', id: await createPlaylist(name, JSON.stringify(rules)) })
  }

  const video = $derived(showingVideo())

  // Back/Forward return to where the page was; a new page starts at the top
  nav.capture = () => (content ? capture(content) : undefined)
  $effect(() => {
    r
    const to = nav.restore
    if (to !== 'keep') ui.scrolled = false
    tick().then(() => content && restore(content, to))
  })

  function keys(e: KeyboardEvent) {
    const pressed = combo(e)
    const k = KEYS[shortcutFor(pressed, settings.keys)]
    // sliders keep arrows for themselves, but Space still plays/pauses
    const typing = (e.target as HTMLElement).closest('input, select, textarea')
    if (!k || (typing && !(k.any && /Ctrl|Alt/.test(pressed)))) return
    if (k.run() !== false) e.preventDefault()
  }
  // a destination chosen from the drawer closes it
  $effect(() => {
    void nav.route
    untrack(() => (ui.drawer = false))
  })
</script>

<svelte:window onkeydown={keys} onpaste={pasteLink} onmouseup={(e) => (e.button === 3 ? nav.back() : e.button === 4 && nav.forward())} />

{#if ui.mini}<MiniPlayer />{/if}
<div class="app" class:video class:hidden={ui.mini} class:card={settings.playerBar === 'card'} class:walled={!!settings.backdrop}>
  {#if settings.backdrop}<Backdrop />{/if}
  <button class="skip" onclick={() => content?.focus()}>{tx('Skip to the page')}</button>
  <div class="row">
  <Sidebar />
  <main class="main">
    <TopBar caps={!ui.panel} solid={fixed} {tabs} />
    <div class="content" class:fixed class:tabs bind:this={content} tabindex="-1" onscrollcapture={scrolled}>
      {#if !lib.loaded}
        <!-- library loads in a few ms; avoid a flash of the welcome screen -->
      {:else if r.name === 'home' && !lib.folders.length && servers.loaded && !servers.list.length && !queue.current && !saved.heard.length}
        <Welcome />
      {:else if r.name === 'home'}
        <Home />
      {:else if r.name === 'recent'}
        <AlbumGrid albums={lib.recent} title={tx('Recently Added')} />
      {:else if r.name === 'albums'}
        <AlbumGrid albums={lib.albums} title={tx('Albums')} />
      {:else if r.name === 'album'}
        <AlbumView key={r.key} />
      {:else if r.name === 'songs'}
        <Songs />
      {:else if r.name === 'artists'}
        <Artists artist={r.artist} />
      {:else if r.name === 'genres'}
        <Genres genre={r.genre} />
      {:else if r.name === 'videos'}
        <Videos />
      {:else if r.name === 'search'}
        <Search />
      {:else if r.name === 'settings'}
        <Settings tab={r.tab} />
      {:else if r.name === 'playlist'}
        {#key r.id}<PlaylistView id={r.id} />{/key}
      {:else if r.name === 'loved'}
        <PlaylistView title={tx('Favorites')} songs={favorites()} subtitle={tx('Songs you love, newest first, and the YouTube songs you saved.')} />
      {:else if r.name === 'recentPlayed'}
        <PlaylistView title={tx('History')} songs={history()} subtitle={tx('The last 100 songs you played.')} />
      {:else if r.name === 'top'}
        <Top />
      {:else if r.name === 'eq'}
        <EqView />
      {:else if r.name === 'radio'}
        <RadioView />
      {:else if r.name === 'spotify'}
        <SpotifyView />
      {:else if r.name === 'composers'}
        <Composers composer={r.composer} />
      {:else if r.name === 'duplicates'}
        <Duplicates />
      {:else if r.name === 'vocabulary'}
        <Vocabulary />
      {:else if r.name === 'downloads'}
        <Downloads />
      {:else if r.name === 'youtube'}
        <YouTube />
      {:else if r.name === 'ytm'}
        <YtMusic />
      {:else if r.name === 'ytmAlbum' || r.name === 'ytmArtist' || r.name === 'ytmPlaylist'}
        {#key r.id}<YtmPage kind={r.name === 'ytmAlbum' ? 'album' : r.name === 'ytmArtist' ? 'artist' : 'playlist'} id={r.id} />{/key}
      {:else if r.name === 'providers'}
        <Providers />
      {:else if r.name === 'server'}
        {#key r.id}<Server id={r.id} tab={r.tab} />{/key}
      {:else if r.name === 'serverPage'}
        {#key r.server + r.id}<ServerPage server={r.server} kind={r.kind} id={r.id} />{/key}
      {:else if r.name === 'apple' || r.name === 'tidal'}
        {#key r.name}<ServiceView kind={r.name} />{/key}
      {/if}
    </div>
  </main>
  {#if ui.panel}<RightPanel />{/if}
  {#if ui.drawer}<button class="scrim" aria-label={tx('Close menu')} onclick={() => (ui.drawer = false)}></button>{/if}
  </div>
  <PlayerBar />
  <!-- over the docked pane's dark backdrop the caption glyphs turn white -->
  <Caps light={!!ui.panel} overPane />
</div>
{#if ui.mini}{:else if video}<VideoView />{:else}<NowPlaying />{/if}
{#if ui.editor}
  <SmartEditor name={ui.editor.name} rules={ui.editor.rules} onsave={saveSmart} oncancel={() => (ui.editor = null)} />
{/if}
{#if ui.tagEditor}
  <TagEditor tracks={ui.tagEditor} onclose={() => (ui.tagEditor = null)} />
{/if}
{#if ui.musicVideo}
  <MusicVideoSheet track={ui.musicVideo} onclose={() => (ui.musicVideo = null)} />
{/if}
{#if ui.shortcuts}
  <ShortcutsSheet onclose={() => (ui.shortcuts = false)} />
{/if}
{#if mpv.error && !setupClosed}
  <PlaybackSetup error={mpv.error} onclose={() => (setupClosed = true)} />
{/if}
{#if ui.quranPick}
  <SurahPicker track={ui.quranPick} onclose={() => (ui.quranPick = null)} />
{/if}
{#if ui.importLink !== null}<ImportLink link={ui.importLink} onclose={() => (ui.importLink = null)} />{/if}
{#if ui.cover}<CoverView {...ui.cover} onclose={() => (ui.cover = null)} />{/if}
{#if ui.quick}<QuickSearch onclose={() => (ui.quick = false)} />{/if}
{#if ui.toFolder !== null}<ToFolder id={ui.toFolder} onclose={() => (ui.toFolder = null)} />{/if}
{#if ui.addTo}
  <AddTo songs={ui.addTo} onclose={() => (ui.addTo = null)} />
{/if}
<ContextMenu />
<DragGhost />
{#if ui.toast}
  {@const { text, action } = ui.toast}
  <div class="toast" role="status">
    {text}{#if action}<button class="act press" onclick={() => { const { run } = action; ui.toast = null; run() }}>{action.label}</button>{/if}
  </div>
{/if}

<style>
  .app { position: relative; height: 100vh; display: flex; flex-direction: column; }
  .row { flex: 1; min-height: 0; display: flex; }
  /* first for Tab, past the sidebar to the page */
  .skip { position: absolute; z-index: 65; left: 12px; top: -60px; padding: 8px 14px; border-radius: var(--r); background: var(--accent); color: var(--on-accent); font-weight: 600; }
  .skip:focus-visible { top: 10px; }
  .app.hidden { display: none; }
  /* a picture behind the app (Backdrop.svelte, which lays the theme's colour over it) */
  .app.walled { isolation: isolate; --sidebar: color-mix(in srgb, var(--bg-2) 35%, transparent); }
  .app.walled .main { background: none; }
  @media (min-width: 601px) {
    .app.card { background: var(--sidebar); }
    .app.card :global(.player) { margin: 10px; border: 1px solid var(--sep); border-radius: var(--r-xl); }
  }
  .toast {
    position: fixed; z-index: 90; left: 50%; bottom: calc(var(--player-h) + 16px); transform: translateX(-50%); max-width: 70vw;
    padding: 9px 16px; border-radius: var(--r-lg); background: var(--bar); backdrop-filter: var(--blur);
    border: 1px solid var(--sep); box-shadow: var(--shadow-pop); animation: rise 220ms var(--ease-out);
  }
  .toast .act { margin: -4px -8px -4px 12px; padding: 4px 8px; border-radius: var(--r-sm); font-weight: 650; color: var(--accent); }
  .toast .act:hover { background: var(--fill-2); }
  @keyframes rise { from { opacity: 0; transform: translate(-50%, 8px); } }
  .main { position: relative; flex: 1; min-width: 0; background: var(--bg); }
  /* isolated: a page's light (Field.svelte) lies behind all of it, not behind the app */
  .content { position: absolute; inset: 0; isolation: isolate; overflow-y: auto; padding: calc(var(--bar-h) + 24px) 28px 48px; }
  .content.tabs { --bar-h: calc(var(--top-h) + 40px); }
  .content.fixed { overflow: hidden; padding: 0; }
  .scrim { display: none; }
  @media (max-width: 600px) {
    .content { padding: calc(var(--bar-h) + 16px) 16px 32px; }
    .scrim { display: block; position: fixed; inset: 0; z-index: 55; background: var(--sheet-dim); }
    .toast { max-width: calc(100vw - 32px); }
  }

  /* video: mpv draws under the whole window; the library steps aside for the player */
  .app.video { visibility: hidden; }
</style>
