<script lang="ts">
  import { tx } from '../lib/i18n.svelte'
  // The first start: where should the music come from? Any of these is enough to begin with; the rest stays in Accounts.
  import { open } from '@tauri-apps/plugin-dialog'
  import Icon from '../components/Icon.svelte'
  import Logo from '../components/Logo.svelte'
  import { addFolder } from '../lib/library.svelte'
  import { nav, ui } from '../lib/nav.svelte'

  async function pick() {
    const dir = await open({ directory: true, multiple: false, title: tx('Choose your music folder') })
    if (typeof dir === 'string') await addFolder(dir)
  }
  const ways = $derived([
    { icon: 'FolderSimplePlus', title: tx('Music on this computer'), text: tx('Choose a folder. FLAC, ALAC, WAV, DSD, MP3 and the rest play as they are, bit for bit.'), run: pick },
    { icon: 'HardDrives', title: tx('Your music server'), text: tx('Sign in to Navidrome, Jellyfin or another Subsonic server with your name and password.'), run: () => nav.root({ name: 'providers' }) },
    { icon: 'YoutubeLogo', title: 'YT Music', text: tx('Search and play right away. Signing in is up to you.'), run: () => nav.root({ name: 'ytm' }) },
    { icon: 'LinkSimple', title: tx('A playlist from somewhere else'), text: tx('Paste a link from Spotify, Apple Music, Tidal or Deezer.'), run: () => (ui.importLink = '') },
  ])
</script>

<div class="welcome">
  <Logo size={52} />
  <h1>{tx('Your music, in true balance.')}</h1>
  <p>{tx('Where should it come from? Start with one of these; you can add the others later.')}</p>
  <div class="ways">
    {#each ways as w (w.title)}
      <button class="press" onclick={w.run}>
        <Icon name={w.icon} size={22} />
        <span><b>{w.title}</b><span>{w.text}</span></span>
        <Icon name="ArrowRight" size={16} weight="bold" />
      </button>
    {/each}
  </div>
</div>

<style>
  .welcome { max-width: 620px; margin: 9vh auto 0; }
  h1 { margin: 22px 0 10px; font-size: clamp(34px, 5vw, 56px); font-weight: 760; line-height: 1.03; letter-spacing: -0.035em; text-wrap: balance; }
  p { margin: 0 0 26px; font-size: 15px; line-height: 1.5; color: var(--text-2); max-width: 52ch; }
  button { display: flex; align-items: center; gap: 18px; width: 100%; padding: 16px 10px; border-top: 1px solid var(--sep); text-align: left; }
  button:last-child { border-bottom: 1px solid var(--sep); }
  button:hover { background: var(--fill); }
  button > span { flex: 1; display: grid; gap: 2px; }
  b { font-size: 15px; font-weight: 650; }
  button > span > span { color: var(--text-2); line-height: 1.45; }
</style>
