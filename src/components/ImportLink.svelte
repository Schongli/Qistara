<script lang="ts">
  import { tx } from '../lib/i18n.svelte'
  import { why } from '../lib/why'
  // "Import from a Link…": a shared Spotify, Apple Music, Tidal or Deezer playlist becomes one of yours, played from your
  // own files where you have the song and from YT Music where you don't.
  import Artwork from './Artwork.svelte'
  import Icon from './Icon.svelte'
  import Sheet from './Sheet.svelte'
  import { plural } from '../lib/format'
  import { fillFromYtm, importInto } from '../lib/imports.svelte'
  import { lib } from '../lib/library.svelte'
  import { isMusicLink, LINKS, readLink, type Shared } from '../lib/links.svelte'
  import { nav, toast } from '../lib/nav.svelte'
  import { matchTracks } from '../lib/spotify'

  let { link, onclose }: { link: string; onclose: () => void } = $props()
  // svelte-ignore state_referenced_locally (what it starts with)
  let text = $state(link)
  let shared = $state.raw<Shared | null>(null)
  let looking = $state(false)
  let err = $state('')
  let fill = $state(true)
  let done = $state<number | null>(null)
  let closed = false
  $effect(() => () => void (closed = true))

  const mine = $derived(shared ? matchTracks(shared.tracks, lib.tracks).found.filter(Boolean).length : 0)
  const missing = $derived(shared ? shared.tracks.length - mine : 0)

  let turn = 0
  async function read() {
    const now = ++turn
    shared = null
    err = ''
    looking = true
    const r = await readLink(text.trim()).then((s) => s, (e) => String(e))
    if (now !== turn) return
    looking = false
    if (typeof r === 'string') err = r
    else shared = r
  }
  // a pasted link is read at once
  $effect(() => {
    if (isMusicLink(text)) void read()
  })

  async function run() {
    if (!shared) return
    err = ''
    done = 0
    try {
      let r = await importInto(LINKS, shared.id, shared.name, shared.tracks)
      if (fill && r.missing.length) r = await fillFromYtm(r, (n) => (done = n))
      const left = r.missing.length
      toast([tx('Imported {0}.', plural(r.found, 'song')), left && tx('{0} weren’t found.', plural(left, 'song'))].filter(Boolean).join(' '))
      // closed while it went on: the playlist is there, without taking you to it
      if (closed) return
      if (r.playlist) nav.root({ name: 'playlist', id: r.playlist })
      onclose()
    } catch (e) {
      err = String(e)
    } finally {
      done = null
    }
  }
  const first = (el: HTMLInputElement) => el.focus()
</script>

<Sheet title={tx('Import from a Link')} {onclose}>
  <p class="t-sub">{tx('Paste the link to a public playlist or album on Spotify, Apple Music, Tidal or Deezer. No account needed.')}</p>
  <form onsubmit={(e) => (e.preventDefault(), read())}>
    <input bind:value={text} {@attach first} placeholder="https://open.spotify.com/playlist/…" aria-label={tx('Link to the playlist')} spellcheck="false" autocomplete="off" required disabled={done !== null} />
    {#if !shared}<button class="btn press" disabled={looking}>{looking ? tx('Reading…') : tx('Read')}</button>{/if}
  </form>
  {#if err}<p class="err" role="alert">{why(err)}</p>{/if}
  {#if shared}
    <div class="found">
      <Artwork art={null} src={shared.image} size="96px" radius="var(--r)" shadow={false} />
      <div>
        <b>{shared.name}</b>
        <span class="t-sub">{[shared.service, shared.by].filter(Boolean).join(' · ')}</span>
        <span class="t-sub">{plural(shared.tracks.length, 'song')}{#if lib.songs.length}, {tx('{0} of them in your library', mine)}{/if}</span>
      </div>
    </div>
    {#if shared.cut}<p class="t-sub">{tx('Spotify shows only the first 100 songs of a shared playlist. For all of a longer one, connect your account in Accounts.')}</p>{/if}
    {#if missing}<label class="check"><input type="checkbox" bind:checked={fill} disabled={done !== null} />{tx('Find the other {0} on YT Music', missing)}</label>{/if}
    <div class="acts">
      <button class="btn primary big press" onclick={run} disabled={done !== null || (!mine && !fill)}>
        <Icon name="Playlist" size={16} />{done === null ? tx('Make the Playlist') : tx('Looking on YT Music, {0} of {1}…', done, missing)}
      </button>
    </div>
  {/if}
</Sheet>

<style>
  p { margin: 0 0 12px; line-height: 1.5; }
  form { display: flex; gap: 8px; }
  form input { flex: 1; min-width: 0; height: 38px; padding: 0 12px; border: 1px solid var(--sep); border-radius: var(--r); outline: none; background: var(--bg); color: var(--text); font-size: 14px; }
  form input:focus { border-color: var(--accent); box-shadow: 0 0 0 1px var(--accent); }
  form input::placeholder { color: var(--text-2); }
  form .btn { height: 38px; }
  .btn:disabled { opacity: 0.55; }
  .err { margin: 12px 0 0; color: var(--signal-veil); }
  .found { display: flex; align-items: center; gap: 16px; margin: 18px 0 14px; }
  .found > div:last-child { display: grid; gap: 3px; min-width: 0; }
  b { font-size: 18px; font-weight: 700; letter-spacing: -0.015em; line-height: 1.2; overflow-wrap: anywhere; }
  .check { display: flex; align-items: center; gap: 8px; }
  .check input { width: 16px; height: 16px; accent-color: var(--accent); }
  .acts { margin-top: 16px; }
</style>
