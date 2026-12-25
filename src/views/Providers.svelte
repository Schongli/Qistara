<script lang="ts">
  import { tx } from '../lib/i18n.svelte'
  import { KEY_STORE, OS, SHOWS_VIDEO } from '../lib/os'
  // Accounts and servers: your own music servers, YouTube, playlists from other services (by a link, or with an account),
  // and where the rest is set. Each one signs in and out here.
  import { open } from '@tauri-apps/plugin-dialog'
  import { openUrl } from '@tauri-apps/plugin-opener'
  import Artwork from '../components/Artwork.svelte'
  import Icon from '../components/Icon.svelte'
  import SignIn from '../components/SignIn.svelte'
  import { account, signIn as ytSignIn, signOut as ytSignOut } from '../lib/account.svelte'
  import { plural } from '../lib/format'
  import { lastfm, listenbrainz } from '../lib/lastfm.svelte'
  import { lib } from '../lib/library.svelte'
  import { openMenu } from '../lib/menu.svelte'
  import { nav, toast, ui } from '../lib/nav.svelte'
  import { apple, tidal } from '../lib/services.svelte'
  import { forget, rename, serverName, servers, type Server } from '../lib/servers.svelte'
  import { settings } from '../lib/settings.svelte'
  import { connect as connectSpotify, disconnect, setClient, spotify } from '../lib/spotify.svelte'

  // embedded: shown as the Accounts tab in Settings
  let { embedded = false }: { embedded?: boolean } = $props()
  let openId = $state('')
  const toggle = (id: string) => (openId = openId === id ? '' : id)
  let clientId = $state('')
  let teamId = $state('')
  let keyId = $state('')
  let tidalClient = $state('')
  async function pickKey() {
    const f = await open({ multiple: false, title: tx('Choose your MusicKit private key (.p8)'), filters: [{ name: tx('MusicKit key'), extensions: ['p8'] }] })
    if (typeof f === 'string') await apple.setup({ teamId: teamId.trim(), keyId: keyId.trim(), keyPath: f })
  }

  // the sign-in form: for a new server, for one that needs its password again, or closed
  let form = $state<'new' | Server | null>(null)
  const adding = $derived(form === 'new' || (servers.loaded && !servers.list.length && !form))
  let naming = $state<string | null>(null)
  let draft = $state('')
  function named(s: Server, save = true) {
    if (naming !== s.id) return
    naming = null
    if (save && draft.trim() !== s.name) void rename(s.id, draft.trim())
  }
  const field = (el: HTMLInputElement) => (el.focus(), el.select())
  const more = (e: MouseEvent, s: Server) =>
    openMenu(e, [
      { label: tx('Open'), action: () => nav.root({ name: 'server', id: s.id }), disabled: !s.ready },
      { label: tx('Rename…'), action: () => { draft = serverName(s); naming = s.id } },
      { label: tx('Change the address or password…'), action: () => (form = s) },
      'sep',
      { label: tx('Sign Out'), action: () => forget(s.id) },
    ])
  function signedIn(s: Server) {
    form = null
    toast(s.kept === false ? tx('Signed in to {0} until you close Qistara: this system has no keyring to keep it in.', serverName(s)) : tx('Signed in to {0}.', serverName(s)))
    nav.root({ name: 'server', id: s.id })
  }

  const ytStatus = $derived(
    settings.ytCookies === 'firefox' ? tx('Signed in with Firefox')
    : settings.ytCookies && settings.ytCookies !== 'account' ? tx('Signed in with a cookies file')
    : tx('Used as a guest'),
  )
  const ytFile = $derived(settings.ytCookies !== 'firefox' && settings.ytCookies !== 'account' ? settings.ytCookies : '')
  /** Another way to sign in (or none) replaces the account signed in in Qistara's window. */
  async function useYt(v: string) {
    if (account.info) await ytSignOut()
    settings.ytCookies = v
  }
  async function pickCookies() {
    const f = await open({ multiple: false, title: tx('Choose a cookies.txt exported from your browser'), filters: [{ name: 'cookies.txt', extensions: ['txt'] }] })
    if (typeof f === 'string') await useYt(f)
  }
</script>

{#if !embedded}<h1 class="t-title">{tx('Accounts and Servers')}</h1>{/if}

<div class="page">
  <section>
    <h2 class="t-h2">{tx('Your music servers')}</h2>
    <p class="t-sub lede">{tx('Sign in to Navidrome, Jellyfin or another Subsonic server and its albums, playlists and favorites play here in full quality.')}</p>
    {#each servers.list as s (s.id)}
      <div class="row">
        <span class="ic"><Icon name="HardDrives" size={20} /></span>
        <div class="name">
          {#if naming === s.id}
            <input class="rename" {@attach field} bind:value={draft} aria-label={tx('Name of the server')} spellcheck="false" onblur={() => named(s)} onkeydown={(e) => (e.key === 'Enter' ? named(s) : e.key === 'Escape' && (e.stopPropagation(), named(s, false)))} />
          {:else}<b class="ellipsis">{serverName(s)}</b>{/if}
          <span class="t-sub ellipsis">{s.kind === 'jellyfin' ? 'Jellyfin' : 'Subsonic'} · {tx('{0} on {1}', s.user, s.address.replace(/^https?:\/\//, ''))}</span>
        </div>
        {#if s.ready}<button class="btn press" onclick={() => nav.root({ name: 'server', id: s.id })}>{tx('Open')}</button>
        {:else}<button class="btn primary press" onclick={() => (form = s)}>{tx('Sign In Again')}</button>{/if}
        <button class="icon-btn press" aria-label={tx('More for {0}', serverName(s))} onclick={(e) => more(e, s)}><Icon name="DotsThree" size={20} weight="bold" /></button>
      </div>
    {/each}
    {#if form && form !== 'new'}
      <div class="panel">{#key form.id}<SignIn again={form} ondone={signedIn} oncancel={() => (form = null)} />{/key}</div>
    {:else if adding}
      <div class="panel"><SignIn ondone={signedIn} oncancel={servers.list.length ? () => (form = null) : undefined} /></div>
    {:else if servers.loaded}
      <button class="btn press add" onclick={() => (form = 'new')}><Icon name="Plus" size={13} weight="bold" />{tx('Add a Server')}</button>
    {/if}
  </section>

  <section>
    <h2 class="t-h2">YouTube</h2>
    <p class="t-sub lede">{tx('Works without an account. Signed in, YT Music shows your own Home, Library and Liked Music, and age-restricted songs play.')}</p>
    <div class="row">
      {#if account.info}
        <Artwork art={null} src={account.info.photo} size="40px" radius="50%" shadow={false} />
        <div class="name"><b class="ellipsis">{account.info.name}</b><span class="t-sub ellipsis">{account.info.handle ?? tx('Signed in to YouTube')}</span></div>
        <button class="btn press" onclick={() => nav.root({ name: 'ytm' })}>{tx('Open YT Music')}</button>
        <button class="btn press" onclick={ytSignOut}>{tx('Sign Out')}</button>
      {:else}
        <span class="ic"><Icon name="YoutubeLogo" size={20} /></span>
        <div class="name"><b>{ytStatus}</b><span class="t-sub">{tx('Google’s own sign-in page opens in a small window. Your password goes only to Google.')}</span></div>
        <button class="btn primary press" onclick={ytSignIn} aria-busy={account.busy}>{account.busy ? tx('Finish signing in in the window…') : tx('Sign In with Google')}</button>
      {/if}
    </div>
    {#if account.error}<p class="err" role="alert">{tx('Couldn’t sign in: {0} You can sign in another way below.', account.error)}</p>{/if}
    <details class="more" open={!!settings.ytCookies && settings.ytCookies !== 'account'}>
      <summary>{tx('Quality, and other ways to sign in')}</summary>
      <div class="in">
        <label class="pick">
          <span>{tx('Audio quality')}</span>
          <select bind:value={settings.ytQuality}>
            <option value="standard">{tx('Standard: starts fastest')}</option>
            <option value="premium">{tx('Premium 256 kbps when signed in: through yt-dlp')}</option>
          </select>
        </label>
        {#if SHOWS_VIDEO}
          <label class="pick">
            <span>{tx('Video quality')}</span>
            <select bind:value={settings.ytVideo}>
              {#each [480, 720, 1080, 1440, 2160] as h (h)}<option value={h}>{tx('Up to {0}', h === 2160 ? '4K' : `${h}p`)}</option>{/each}
            </select>
          </label>
        {/if}
        <p class="t-sub">{tx('yt-dlp can also read a sign-in from your browser’s cookies on this computer; your password never leaves the browser.')}{#if OS === 'windows'} {tx('Chrome and Edge lock their cookies to themselves on Windows, so use Firefox or a cookies.txt export.')}{/if}</p>
        <div class="choices" role="radiogroup" aria-label={tx('YouTube sign-in')}>
          <label class="choice"><input type="radio" name="yt" checked={!settings.ytCookies} onchange={() => useYt('')} />{tx('Guest')}</label>
          <label class="choice"><input type="radio" name="yt" checked={settings.ytCookies === 'firefox'} onchange={() => useYt('firefox')} />{tx('Firefox (signed in to YouTube)')}</label>
          <label class="choice"><input type="radio" name="yt" checked={!!ytFile} onchange={pickCookies} />{tx('cookies.txt file')}{#if ytFile}<span class="t-sub ellipsis path">{ytFile}</span>{/if}</label>
        </div>
      </div>
    </details>
  </section>

  <section>
    <h2 class="t-h2">{tx('Playlists from other services')}</h2>
    <p class="t-sub lede">{tx('Spotify, Apple Music, Tidal and Deezer keep their own streams to themselves, but your playlists can move: Qistara plays the same songs from your files and from YT Music.')}</p>
    <div class="row">
      <span class="ic"><Icon name="LinkSimple" size={20} /></span>
      <div class="name"><b>{tx('Import from a link')}</b><span class="t-sub">{tx('Any public playlist or album. No account needed.')}</span></div>
      <button class="btn primary press" onclick={() => (ui.importLink = '')}>{tx('Paste a Link…')}</button>
    </div>
    {#each [['spotify', 'Spotify', 'SpotifyLogo', spotify.user], ['apple', 'Apple Music', 'AppleLogo', apple.s.user && tx('Signed in')], ['tidal', 'Tidal', 'Waves', tidal.s.user]] as const as [id, name, icon, who] (id)}
      <div class="row">
        <span class="ic"><Icon name={icon} size={20} /></span>
        <div class="name"><b>{name}</b><span class="t-sub ellipsis">{who ? tx('Signed in as {0}', who) : id === 'spotify' ? tx('All your playlists and Liked Songs, and control of the Spotify app') : tx('All your playlists at once')}</span></div>
        <button class="btn press" aria-expanded={openId === id} onclick={() => toggle(id)}>{who ? tx('Manage') : tx('Connect…')}</button>
      </div>
      {#if openId === id}<div class="panel">{#if id === 'spotify'}{@render spotifySteps()}{:else if id === 'apple'}{@render appleSteps()}{:else}{@render tidalSteps()}{/if}</div>{/if}
    {/each}
  </section>

  <section>
    <h2 class="t-h2">{tx('Elsewhere in Qistara')}</h2>
    <div class="row">
      <span class="ic"><Icon name="FolderSimple" size={20} /></span>
      <div class="name"><b>{tx('Music on this computer')}</b><span class="t-sub">{plural(lib.folders.length, 'folder')} · {plural(lib.tracks.length, 'file')}</span></div>
      <button class="btn press" onclick={() => nav.root({ name: 'settings' })}>{tx('Manage Folders')}</button>
    </div>
    <div class="row">
      <span class="ic"><Icon name="ChartBar" size={20} /></span>
      <div class="name"><b>Last.fm, ListenBrainz, Discord</b><span class="t-sub ellipsis">{[lastfm.user && `Last.fm: ${lastfm.user}`, listenbrainz.user && `ListenBrainz: ${listenbrainz.user}`, settings.discord && 'Discord'].filter(Boolean).join(' · ') || tx('Tell them what you play')}</span></div>
      <button class="btn press" onclick={() => nav.root({ name: 'settings', tab: 'integrations' })}>{tx('Set Up')}</button>
    </div>
  </section>
</div>

{#snippet spotifySteps()}
      <div class="body">
        {#if spotify.user}
          <div class="actions">
            <button class="btn press" onclick={() => nav.root({ name: 'spotify' })}>{tx('Open Spotify')}</button>
            <button class="btn press" onclick={() => disconnect()}>{tx('Sign Out')}</button>
          </div>
          <p class="t-sub">{tx("Signing out deletes Qistara's access. To remove it on Spotify's side too, use")}
            <button class="link" onclick={() => openUrl('https://www.spotify.com/account/apps/')}>{tx('spotify.com/account/apps')}</button>.</p>
        {:else if spotify.configured}
          <p class="t-sub">{tx('Approve Qistara in the browser window that opens. It never sees your Spotify password.')}</p>
          <div class="actions">
            <button class="btn primary press" onclick={connectSpotify}>{spotify.waiting ? tx('Open the Browser Again') : tx('Sign In to Spotify…')}</button>
            <button class="btn press" onclick={() => disconnect(true)}>{tx('Use a Different Client ID')}</button>
          </div>
        {:else}
          <p class="t-sub">{tx('Spotify needs your own free developer app (your account must have Premium):')}</p>
          <ol class="steps t-sub">
            <li>{tx('Open the')} <button class="link" onclick={() => openUrl('https://developer.spotify.com/dashboard')}>{tx('Spotify Developer Dashboard')}</button> {tx('and choose')} <b>{tx('Create app')}</b>.</li>
            <li>{tx('Name it Qistara, add the Redirect URI')} <code>http://127.0.0.1/callback</code> {tx('and tick')} <b>{tx('Web API')}</b>.</li>
            <li>{tx("Copy the app's")} <b>{tx('Client ID')}</b> {tx('and paste it below. No client secret is needed.')}</li>
          </ol>
          <div class="keys">
            <input bind:value={clientId} placeholder={tx('Client ID')} aria-label={tx('Spotify Client ID')} spellcheck="false" />
            <button class="btn press" onclick={() => setClient(clientId.trim())} disabled={!clientId.trim()}>{tx('Save')}</button>
          </div>
        {/if}
        {#if spotify.waiting}<p class="t-sub" role="status">{tx('Waiting for your browser…')}</p>{/if}
        {#if spotify.error}<p class="err" role="alert">{spotify.error}</p>{/if}
      </div>
{/snippet}
{#snippet appleSteps()}
      <div class="body">
        {#if apple.s.user}
          <div class="actions">
            <button class="btn press" onclick={() => nav.root({ name: 'apple' })}>{tx('Open Apple Music')}</button>
            <button class="btn press" onclick={() => apple.disconnect()}>{tx('Sign Out')}</button>
          </div>
        {:else if apple.s.configured}
          <p class="t-sub">{tx('A page opens in your browser: click Sign In there and approve with your Apple ID. Qistara never sees your password.')}</p>
          <div class="actions">
            <button class="btn primary press" onclick={apple.connect}>{apple.s.waiting ? tx('Open the Browser Again') : tx('Sign In to Apple Music…')}</button>
            <button class="btn press" onclick={() => apple.disconnect(true)}>{tx('Use a Different Key')}</button>
          </div>
        {:else}
          <p class="t-sub">{tx('Apple only lets apps read your library with a MusicKit key from the Apple Developer Program (a paid membership). Apple Music streams are DRM-protected, so the import matches songs to the files you have.')}</p>
          <ol class="steps t-sub">
            <li>{tx('In')} <button class="link" onclick={() => openUrl('https://developer.apple.com/account/resources/authkeys/list')}>{tx('Certificates, Identifiers & Profiles › Keys')}</button>{tx(', create a key with')} <b>{tx('Media Services (MusicKit)')}</b> {tx('and download its')} <code>.p8</code> {tx('file.')}</li>
            <li>{tx('Enter your')} <b>{tx('Team ID')}</b> {tx("(top right of the developer site) and the key's")} <b>{tx('Key ID')}</b>{tx(', then choose the')} <code>.p8</code> {tx("file. It's kept in {0}.", KEY_STORE)}</li>
          </ol>
          <div class="keys">
            <input bind:value={teamId} placeholder={tx('Team ID')} aria-label={tx('Apple Team ID')} spellcheck="false" />
            <input bind:value={keyId} placeholder={tx('Key ID')} aria-label={tx('MusicKit Key ID')} spellcheck="false" />
            <button class="btn press" onclick={pickKey} disabled={!teamId.trim() || !keyId.trim()}>{tx('Choose .p8 Key…')}</button>
          </div>
        {/if}
        {#if apple.s.waiting}<p class="t-sub" role="status">{tx('Waiting for your browser…')}</p>{/if}
        {#if apple.s.error}<p class="err" role="alert">{apple.s.error}</p>{/if}
      </div>
{/snippet}
{#snippet tidalSteps()}
      <div class="body">
        {#if tidal.s.user}
          <div class="actions">
            <button class="btn press" onclick={() => nav.root({ name: 'tidal' })}>{tx('Open Tidal')}</button>
            <button class="btn press" onclick={() => tidal.disconnect()}>{tx('Sign Out')}</button>
          </div>
        {:else if tidal.s.configured}
          <p class="t-sub">{tx('Approve Qistara in the browser window that opens. It never sees your Tidal password.')}</p>
          <div class="actions">
            <button class="btn primary press" onclick={tidal.connect}>{tidal.s.waiting ? tx('Open the Browser Again') : tx('Sign In to Tidal…')}</button>
            <button class="btn press" onclick={() => tidal.disconnect(true)}>{tx('Use a Different Client ID')}</button>
          </div>
        {:else}
          <p class="t-sub">{tx("Tidal needs your own free developer app. Tidal's API lets other apps play only previews, so the import matches songs to the files you have.")}</p>
          <ol class="steps t-sub">
            <li>{tx('Open the')} <button class="link" onclick={() => openUrl('https://developer.tidal.com/dashboard')}>{tx('TIDAL Developer Dashboard')}</button> {tx('and create an app.')}</li>
            <li>{tx('Add the Redirect URI')} <code>{tidal.s.redirect || 'http://127.0.0.1:47823/callback'}</code> {tx('and the scopes')} <b>{tx('user.read')}</b>, <b>{tx('collection.read')}</b> {tx('and')} <b>{tx('playlists.read')}</b>.</li>
            <li>{tx("Paste the app's")} <b>{tx('Client ID')}</b> {tx('below. No client secret is needed.')}</li>
          </ol>
          <div class="keys">
            <input bind:value={tidalClient} placeholder={tx('Client ID')} aria-label={tx('Tidal Client ID')} spellcheck="false" />
            <button class="btn press" onclick={() => tidal.setup({ clientId: tidalClient.trim() })} disabled={!tidalClient.trim()}>{tx('Save')}</button>
          </div>
        {/if}
        {#if tidal.s.waiting}<p class="t-sub" role="status">{tx('Waiting for your browser…')}</p>{/if}
        {#if tidal.s.error}<p class="err" role="alert">{tidal.s.error}</p>{/if}
      </div>
{/snippet}

<style>
  h1 { margin: 0 0 24px; }
  .page { max-width: 760px; display: grid; gap: 34px; }
  h2 { margin: 0 0 4px; }
  .lede { max-width: 62ch; margin: 0 0 10px; line-height: 1.5; }
  .row { display: flex; align-items: center; gap: 12px; min-height: 60px; padding: 8px 0; border-top: 1px solid var(--sep); }
  .ic { flex: none; display: grid; place-items: center; width: 40px; height: 40px; border-radius: 50%; background: var(--fill-2); }
  .name { flex: 1; min-width: 0; display: grid; gap: 1px; }
  .name b { font-weight: 600; }
  .rename { width: min(260px, 100%); height: 26px; padding: 0 8px; border: 1px solid var(--accent); border-radius: var(--r-sm); outline: none; background: var(--bg); color: var(--text); font-weight: 600; }
  .panel { padding: 18px 0 22px 52px; border-top: 1px solid var(--sep); }
  .add { margin-top: 4px; }
  .more { border-top: 1px solid var(--sep); padding: 12px 0 0 52px; }
  .more summary { width: fit-content; cursor: pointer; color: var(--text-2); }
  .more summary:hover { color: var(--text); }
  .in { display: grid; gap: 12px; padding: 14px 0 4px; }
  .pick { display: flex; align-items: center; gap: 10px; }
  .pick span { width: 110px; }
  p { margin: 0; line-height: 1.5; max-width: 62ch; }
  .choices { display: grid; gap: 6px; }
  .choice { display: flex; align-items: center; gap: 8px; min-width: 0; }
  .choice input { accent-color: var(--accent); }
  .path { max-width: 360px; }
  .body { display: grid; gap: 12px; justify-items: start; }
  .actions { display: flex; gap: 8px; flex-wrap: wrap; }
  .btn:disabled { opacity: 0.6; }
  .btn[aria-busy='true'] { opacity: 0.7; }
  .link { color: var(--accent); text-decoration: underline; text-underline-offset: 2px; }
  .steps { margin: 0; padding-left: 20px; line-height: 1.7; }
  .keys { display: flex; gap: 8px; width: min(480px, 100%); }
  .keys input { flex: 1; min-width: 0; height: 30px; padding: 0 10px; border-radius: var(--r); border: 1px solid var(--sep); background: var(--bg-2); color: var(--text); }
  code { font-size: 12px; padding: 1px 5px; border-radius: var(--r-xs); background: var(--fill-2); user-select: text; }
  .err { color: var(--signal-veil); }
  @media (max-width: 600px) { .panel, .more { padding-left: 0; } .row { flex-wrap: wrap; } .name { flex-basis: 60%; } }
</style>
