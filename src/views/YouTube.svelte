<script lang="ts">
  import { tx } from '../lib/i18n.svelte'
  import { account } from '../lib/account.svelte'
  import Icon from '../components/Icon.svelte'
  import Skeleton from '../components/Skeleton.svelte'
  import TrackTable from '../components/TrackTable.svelte'
  import { warmUp } from '../lib/player.svelte'
  import { likedMusic, lookUp, yt } from '../lib/youtube.svelte'
  import { dl, quickDownload, refreshTools } from '../lib/downloads.svelte'
  import { queue } from '../lib/queue.svelte'
  import { nav } from '../lib/nav.svelte'
  import { settings } from '../lib/settings.svelte'

  let text = $state('')
  if (!dl.tools) refreshTools()
  warmUp()
  const signedIn = $derived(
    settings.ytCookies === 'account' ? (account.info ? tx('your Google account ({0})', account.info.name) : '') : settings.ytCookies === 'firefox' ? 'Firefox' : settings.ytCookies ? tx('a cookies file') : '',
  )
  const urls = () => yt.tracks.map((t) => t.path.replace(/^ytdl:\/\//, ''))
</script>

<header class="head">
  <h1 class="t-title">YouTube</h1>
  <p class="t-sub">
    {tx('Songs and videos from YouTube. {0}', signedIn ? `Signed in with ${signedIn}.` : tx('As a guest.'))}
    <button class="link" onclick={() => nav.root({ name: 'providers' })}>{signedIn ? tx('Change') : tx('Sign in for Liked Music and Premium audio')}</button>
  </p>
</header>

<form class="search" onsubmit={(e) => (e.preventDefault(), text.trim() && lookUp(text))}>
  <Icon name="MagnifyingGlass" size={15} weight="bold" />
  <input bind:value={text} placeholder={tx('Search YouTube, or paste a video, playlist or album link')} aria-label={tx('Search YouTube')} spellcheck="false" />
  <button class="btn primary press" disabled={!text.trim() || yt.loading}>{yt.loading ? tx('Searching…') : tx('Search')}</button>
</form>
{#if signedIn}
  <button class="btn press liked" onclick={likedMusic} disabled={yt.loading}><Icon name="Heart" size={14} weight="fill" />{tx('Liked Music')}</button>
{/if}

{#if dl.tools && !dl.tools.ytdlp}
  <p class="t-sub">{tx('Liked Music, links to other sites and downloads need yt-dlp:')} <button class="link" onclick={() => nav.root({ name: 'downloads' })}>{tx('get it in Downloads')}</button>.</p>
{/if}

{#if yt.error}<p class="err">{yt.error}</p>{/if}
{#if yt.loading}
  <div class="wait"><Skeleton rows={8} label={tx('Searching YouTube')} /></div>
{:else if yt.tracks.length}
  <div class="bar">
    <h2 class="t-h2">{yt.title}</h2>
    <div class="actions">
      <button class="btn primary press" onclick={() => queue.play(yt.tracks)}><Icon name="Play" size={14} weight="fill" />{tx('Play')}</button>
      <button class="btn press" onclick={() => quickDownload(urls())}><Icon name="DownloadSimple" size={14} weight="bold" />{tx('Download All')}</button>
    </div>
  </div>
  <TrackTable tracks={yt.tracks} />
{:else if yt.title}
  <p class="t-sub">{tx('Nothing found.')}</p>
{/if}

<style>
  .head h1 { margin: 0 0 4px; }
  .head p { margin: 0 0 18px; }
  .link { color: var(--accent); text-decoration: underline; text-underline-offset: 2px; }
  .wait { margin-top: 22px; }
  .search { display: flex; align-items: center; gap: 8px; max-width: 760px; height: 40px; padding: 0 4px 0 14px; border-radius: 20px; background: var(--fill-2); color: var(--text-2); }
  .search:focus-within { box-shadow: 0 0 0 2px var(--accent); }
  .search input { flex: 1; min-width: 0; border: 0; background: none; outline: none; color: var(--text); }
  .search .btn { border-radius: 16px; height: 32px; }
  .btn:disabled { opacity: 0.55; }
  .liked { margin-top: 10px; }
  .bar { display: flex; align-items: center; justify-content: space-between; gap: 12px; margin: 22px 0 10px; }
  .bar h2 { margin: 0; min-width: 0; }
  .actions { display: flex; gap: 8px; }
  .err { color: var(--signal-veil); }
</style>
