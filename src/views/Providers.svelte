<script lang="ts">
  import { tx } from '../lib/i18n.svelte'
  import { KEY_STORE, OS, SHOWS_VIDEO } from '../lib/os'
  // Where music comes from: your folders, YouTube, your own server, and the services whose playlists can be
  // imported. Each one signs in or out here.
  import { open } from '@tauri-apps/plugin-dialog'
  import { openUrl } from '@tauri-apps/plugin-opener'
  import Icon from '../components/Icon.svelte'
  import { server, signIn as serverSignIn, signOut as serverSignOut } from '../lib/subsonic.svelte'
  import { apple, tidal } from '../lib/services.svelte'
  import { lib } from '../lib/library.svelte'
  import { nav } from '../lib/nav.svelte'
  import { settings } from '../lib/settings.svelte'
  import { plural } from '../lib/format'
  import Artwork from '../components/Artwork.svelte'
  import { account, signIn as ytSignIn, signOut as ytSignOut } from '../lib/account.svelte'
  import { connect as connectSpotify, disconnect, setClient, spotify } from '../lib/spotify.svelte'

  // embedded: shown as the Providers tab in Settings
  let { embedded = false }: { embedded?: boolean } = $props()
  let openId = $state('')
  const toggle = (id: string) => (openId = openId === id ? '' : id)
  let clientId = $state('')
  let address = $state('')
  let user = $state('')
  let password = $state('')
  let teamId = $state('')
  let keyId = $state('')
  let tidalClient = $state('')
  async function pickKey() {
    const f = await open({ multiple: false, title: tx('Choose your MusicKit private key (.p8)'), filters: [{ name: tx('MusicKit key'), extensions: ['p8'] }] })
    if (typeof f === 'string') await apple.setup({ teamId: teamId.trim(), keyId: keyId.trim(), keyPath: f })
  }
  async function connectServer() {
    await serverSignIn(address, user, password)
    if (server.account) password = ''
  }

  const ytStatus = $derived(
    settings.ytCookies === 'account' && account.info ? account.info.name
    : settings.ytCookies === 'firefox' ? tx('Signed in with Firefox')
    : settings.ytCookies && settings.ytCookies !== 'account' ? tx('Signed in with a cookies file')
    : tx('Guest'),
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

{#if !embedded}<h1 class="t-title">{tx('Providers')}</h1>{/if}
<p class="t-sub lede">{tx('Your own files always play bit-perfect. Your server and YouTube play here too; Spotify, Apple Music and Tidal lend their playlists, matched to the files you have.')}</p>

<div class="list">
  <section class="prov">
    <button class="top press" aria-expanded={openId === 'local'} onclick={() => toggle('local')}>
      <span class="ic"><Icon name="FolderSimple" size={20} /></span>
      <span class="name">{tx('Local music')}<span class="t-sub">{plural(lib.folders.length, 'folder')} · {plural(lib.tracks.length, 'file')}</span></span>
      <span class="state on">{tx('In use')}</span><span class="caret" class:open={openId === 'local'}><Icon name="CaretDown" size={12} weight="bold" /></span>
    </button>
    {#if openId === 'local'}
      <div class="body">
        <p class="t-sub">{tx('Folders are watched, so new and changed files show up on their own.')}</p>
        <button class="btn press" onclick={() => nav.root({ name: 'settings' })}>{tx('Manage Folders in Settings')}</button>
      </div>
    {/if}
  </section>

  <section class="prov">
    <button class="top press" aria-expanded={openId === 'youtube'} onclick={() => toggle('youtube')}>
      <span class="ic"><Icon name="YoutubeLogo" size={20} /></span>
      <span class="name">YouTube<span class="t-sub">{tx('Search and download through yt-dlp; songs stream through Qistara’s engine')}</span></span>
      <span class="state" class:on={ytStatus !== 'Guest'}>{ytStatus}</span><span class="caret" class:open={openId === 'youtube'}><Icon name="CaretDown" size={12} weight="bold" /></span>
    </button>
    {#if openId === 'youtube'}
      <div class="body">
        {#if account.info}
          <div class="who">
            <Artwork art={null} src={account.info.photo} size="40px" radius="50%" shadow={false} />
            <span class="who-txt"><span>{account.info.name}</span><span class="t-sub">{account.info.handle ?? tx('Signed in to YouTube')}</span></span>
            <button class="btn press" onclick={ytSignOut}>{tx('Sign Out')}</button>
          </div>
          <p class="t-sub">{tx('YT Music shows your Home and your Library, and age-restricted songs play. The sign-in is kept encrypted on this computer and goes only to YouTube.')}</p>
        {:else}
          <p class="t-sub">{tx('Sign in for your own YT Music Home and Library, your Liked Music and age-restricted songs. Google’s sign-in page opens in a small window of Qistara’s: your password goes only to Google, and Qistara keeps the sign-in encrypted on this computer.')}</p>
          <button class="btn primary press" onclick={ytSignIn} aria-busy={account.busy}>
            <Icon name="SignIn" size={15} />{account.busy ? tx('Finish signing in in the window…') : tx('Sign In with Google')}
          </button>
          {#if account.error}<p class="err">{tx('Couldn’t sign in: {0} You can sign in another way below.', account.error)}</p>{/if}
        {/if}
        <label class="quality">
          <span>{tx('Audio quality')}</span>
          <select bind:value={settings.ytQuality}>
            <option value="standard">{tx('Standard: starts fastest')}</option>
            <option value="premium">{tx('Premium 256 kbps when signed in: through yt-dlp')}</option>
          </select>
        </label>
        {#if SHOWS_VIDEO}
          <label class="quality">
            <span>{tx('Video quality')}</span>
            <select bind:value={settings.ytVideo}>
              {#each [480, 720, 1080, 1440, 2160] as h (h)}<option value={h}>{tx('Up to {0}', h === 2160 ? '4K' : `${h}p`)}</option>{/each}
            </select>
          </label>
        {/if}
        <details class="other" open={!!settings.ytCookies && settings.ytCookies !== 'account'}>
          <summary>{tx('Other ways to sign in')}</summary>
          <p class="t-sub">{tx('yt-dlp can also read a sign-in from your browser’s cookies on this computer; your password never leaves the browser.')}{#if OS === 'windows'} {tx('Chrome and Edge lock their cookies to themselves on Windows, so use Firefox or a cookies.txt export.')}{/if}</p>
          <div class="choices" role="radiogroup" aria-label={tx('YouTube sign-in')}>
            <label class="choice"><input type="radio" name="yt" checked={!settings.ytCookies} onchange={() => useYt('')} />{tx('Guest')}</label>
            <label class="choice"><input type="radio" name="yt" checked={settings.ytCookies === 'firefox'} onchange={() => useYt('firefox')} />{tx('Firefox (signed in to YouTube)')}</label>
            <label class="choice"><input type="radio" name="yt" checked={!!ytFile} onchange={pickCookies} />{tx('cookies.txt file')}{#if ytFile}<span class="t-sub ellipsis path">{ytFile}</span>{/if}</label>
          </div>
        </details>
        <button class="btn press" onclick={() => nav.root({ name: 'youtube' })}>{tx('Open YouTube')}</button>
      </div>
    {/if}
  </section>

  <section class="prov">
    <button class="top press" aria-expanded={openId === 'server'} onclick={() => toggle('server')}>
      <span class="ic"><Icon name="HardDrives" size={20} /></span>
      <span class="name">{tx('Navidrome / Subsonic')}<span class="t-sub">{tx('Stream your own music server, lossless included')}</span></span>
      <span class="state" class:on={!!server.account}>{server.account ? tx('{0} on {1}', server.account.user, server.account.server.replace(/^https?:\/\//, '')) : tx('Sign in')}</span><span class="caret" class:open={openId === 'server'}><Icon name="CaretDown" size={12} weight="bold" /></span>
    </button>
    {#if openId === 'server'}
      <div class="body">
        {#if server.account}
          <div class="actions">
            <button class="btn press" onclick={() => nav.root({ name: 'server' })}>{tx('Open Server')}</button>
            <button class="btn press" onclick={serverSignOut}>{tx('Sign Out')}</button>
          </div>
        {:else}
          <p class="t-sub">{tx('Navidrome, Gonic, Airsonic, Ampache and others that speak the Subsonic API. Without https:// the address is used as http://, so type https:// if your server has TLS. The password is kept in {0} and only ever sent to that server, as a salted hash.', KEY_STORE)}</p>
          <form class="form" onsubmit={(e) => (e.preventDefault(), connectServer())}>
            <input bind:value={address} placeholder={tx('Server address, e.g. 192.168.1.5:4533')} aria-label={tx('Server address')} spellcheck="false" />
            <input bind:value={user} placeholder={tx('User name')} aria-label={tx('User name')} spellcheck="false" autocomplete="username" />
            <input bind:value={password} type="password" placeholder={tx('Password')} aria-label={tx('Password')} autocomplete="current-password" />
            <button class="btn primary press" disabled={!address.trim() || !user.trim() || !password || server.busy}>{server.busy ? tx('Signing In…') : tx('Sign In')}</button>
          </form>
        {/if}
        {#if server.error}<p class="err">{server.error}</p>{/if}
      </div>
    {/if}
  </section>

  <section class="prov">
    <button class="top press" aria-expanded={openId === 'spotify'} onclick={() => toggle('spotify')}>
      <span class="ic"><Icon name="SpotifyLogo" size={20} /></span>
      <span class="name">Spotify<span class="t-sub">{tx('Import playlists, control the Spotify app')}</span></span>
      <span class="state" class:on={!!spotify.user}>{spotify.user ? tx('Signed in as {0}', spotify.user) : tx('Sign in')}</span><span class="caret" class:open={openId === 'spotify'}><Icon name="CaretDown" size={12} weight="bold" /></span>
    </button>
    {#if openId === 'spotify'}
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
            <button class="btn primary press" onclick={connectSpotify} disabled={spotify.waiting}>{spotify.waiting ? tx('Waiting for your browser…') : tx('Sign In to Spotify…')}</button>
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
        {#if spotify.error}<p class="err">{spotify.error}</p>{/if}
      </div>
    {/if}
  </section>
  <section class="prov">
    <button class="top press" aria-expanded={openId === 'apple'} onclick={() => toggle('apple')}>
      <span class="ic"><Icon name="AppleLogo" size={20} /></span>
      <span class="name">Apple Music<span class="t-sub">{tx('Import library playlists and songs')}</span></span>
      <span class="state" class:on={!!apple.s.user}>{apple.s.user ? tx('Signed in') : tx('Sign in')}</span><span class="caret" class:open={openId === 'apple'}><Icon name="CaretDown" size={12} weight="bold" /></span>
    </button>
    {#if openId === 'apple'}
      <div class="body">
        {#if apple.s.user}
          <div class="actions">
            <button class="btn press" onclick={() => nav.root({ name: 'apple' })}>{tx('Open Apple Music')}</button>
            <button class="btn press" onclick={() => apple.disconnect()}>{tx('Sign Out')}</button>
          </div>
        {:else if apple.s.configured}
          <p class="t-sub">{tx('A page opens in your browser: click Sign In there and approve with your Apple ID. Qistara never sees your password.')}</p>
          <div class="actions">
            <button class="btn primary press" onclick={apple.connect} disabled={apple.s.waiting}>{apple.s.waiting ? tx('Waiting for your browser…') : tx('Sign In to Apple Music…')}</button>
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
        {#if apple.s.error}<p class="err">{apple.s.error}</p>{/if}
      </div>
    {/if}
  </section>

  <section class="prov">
    <button class="top press" aria-expanded={openId === 'tidal'} onclick={() => toggle('tidal')}>
      <span class="ic"><Icon name="Waves" size={20} /></span>
      <span class="name">Tidal<span class="t-sub">{tx('Import playlists and My Tracks')}</span></span>
      <span class="state" class:on={!!tidal.s.user}>{tidal.s.user ? tx('Signed in as {0}', tidal.s.user) : tx('Sign in')}</span><span class="caret" class:open={openId === 'tidal'}><Icon name="CaretDown" size={12} weight="bold" /></span>
    </button>
    {#if openId === 'tidal'}
      <div class="body">
        {#if tidal.s.user}
          <div class="actions">
            <button class="btn press" onclick={() => nav.root({ name: 'tidal' })}>{tx('Open Tidal')}</button>
            <button class="btn press" onclick={() => tidal.disconnect()}>{tx('Sign Out')}</button>
          </div>
        {:else if tidal.s.configured}
          <p class="t-sub">{tx('Approve Qistara in the browser window that opens. It never sees your Tidal password.')}</p>
          <div class="actions">
            <button class="btn primary press" onclick={tidal.connect} disabled={tidal.s.waiting}>{tidal.s.waiting ? tx('Waiting for your browser…') : tx('Sign In to Tidal…')}</button>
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
        {#if tidal.s.error}<p class="err">{tidal.s.error}</p>{/if}
      </div>
    {/if}
  </section>
</div>

<style>
  h1 { margin: 0 0 6px; }
  .lede { max-width: 640px; margin: 0 0 20px; line-height: 1.5; }
  .list { max-width: 760px; display: grid; gap: 6px; }
  .prov { border-radius: var(--r-lg); background: var(--fill); overflow: hidden; }
  .top { display: flex; align-items: center; gap: 14px; width: 100%; min-height: 58px; padding: 8px 14px; text-align: left; }
  .top:hover { background: var(--fill); }
  .ic { display: grid; place-items: center; width: 34px; height: 34px; border-radius: var(--r); background: var(--fill-2); color: var(--text); flex: none; }
  .name { flex: 1; min-width: 0; display: grid; font-weight: 600; }
  .name .t-sub { font-weight: 400; }
  .state { font-size: 12px; color: var(--text-2); white-space: nowrap; }
  .state.on { color: var(--accent); font-weight: 600; }
  .caret { display: grid; color: var(--text-3); transition: transform 160ms var(--ease-out); }
  .caret.open { transform: rotate(180deg); }
  .body { display: grid; gap: 12px; justify-items: start; padding: 4px 16px 16px 62px; }
  .body p { margin: 0; line-height: 1.5; max-width: 600px; }
  .choices { display: grid; gap: 6px; }
  .choice { display: flex; align-items: center; gap: 8px; min-width: 0; }
  .choice input { accent-color: var(--accent); }
  .path { max-width: 360px; }
  .actions { display: flex; gap: 8px; flex-wrap: wrap; }
  .btn:disabled { opacity: 0.6; }
  .link { color: var(--accent); text-decoration: underline; text-underline-offset: 2px; }
  .steps { margin: 0; padding-left: 20px; line-height: 1.7; }
  .keys { display: flex; gap: 8px; width: min(480px, 100%); }
  .keys input { flex: 1; min-width: 0; height: 30px; padding: 0 10px; border-radius: var(--r); border: 1px solid var(--sep); background: var(--bg-2); color: var(--text); }
  .form { display: grid; grid-template-columns: 1fr 1fr; gap: 8px; width: min(560px, 100%); }
  .form input { height: 30px; padding: 0 10px; border-radius: var(--r); border: 1px solid var(--sep); background: var(--bg-2); color: var(--text); min-width: 0; }
  .form input:first-child { grid-column: 1 / -1; }
  .form .btn { justify-self: start; }
  code { font-size: 12px; padding: 1px 5px; border-radius: var(--r-xs); background: var(--fill-2); user-select: text; }
  .err { color: #e5484d; }
  .who { display: flex; align-items: center; gap: 12px; }
  .who-txt { display: grid; font-weight: 600; }
  .who-txt .t-sub { font-weight: 400; }
  .quality { display: flex; align-items: center; gap: 10px; }
  .other { display: grid; gap: 10px; }
  .other summary { cursor: pointer; color: var(--text-2); font-size: 13px; }
  .other[open] summary { margin-bottom: 8px; }
  .btn[aria-busy='true'] { opacity: 0.7; }
</style>
