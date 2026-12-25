<script lang="ts">
  import { tx } from '../lib/i18n.svelte'
  import { why } from '../lib/why'
  // Signing in to one of your music servers with its address, your name and password, or on Jellyfin with a Quick Connect
  // code. What the server is, is found out from its address before anything of yours is sent.
  import { untrack } from 'svelte'
  import Icon from './Icon.svelte'
  import { isLan } from '../lib/lan'
  import { KEY_STORE } from '../lib/os'
  import { connect, find, quickCode, quickDone, serverName, type Found, type Server } from '../lib/servers.svelte'

  // again: a server you were signed in to before, whose password is asked for anew
  let { again, ondone, oncancel }: { again?: Server; ondone: (s: Server) => void; oncancel?: () => void } = $props()
  const KIND = { jellyfin: 'Jellyfin', subsonic: 'Subsonic' }
  // svelte-ignore state_referenced_locally (what it starts with)
  let address = $state(again?.address ?? '')
  // svelte-ignore state_referenced_locally
  let user = $state(again?.user ?? '')
  let password = $state('')
  let visible = $state(false)
  let found = $state<Found | null>(null)
  let looking = $state(false)
  let busy = $state(false)
  let err = $state('')
  let code = $state('')
  let there = true
  $effect(() => () => void (there = false))

  let looked = ''
  async function look() {
    const now = address.trim()
    if (!now || now === looked) return
    looked = now
    found = null
    err = ''
    code = ''
    looking = true
    const r = await find(now).then((f) => f, (e) => String(e))
    if (looked !== now) return
    looking = false
    if (typeof r === 'string') err = r
    else found = r
  }
  $effect(() => {
    // what was found belongs to the address it was found at
    if (address.trim() !== untrack(() => looked)) found = null
    if (!address.trim()) return
    // once you stop typing, so the name and the password find out sooner than Sign In would
    const t = setTimeout(look, 900)
    return () => clearTimeout(t)
  })

  async function submit() {
    busy = true
    err = ''
    try {
      ondone(await connect(address.trim(), user.trim(), password, again?.id))
    } catch (e) {
      err = String(e)
      // the address answered before: it's the name or the password
      if (/password/.test(err)) field?.select()
    } finally {
      busy = false
    }
  }
  async function quick() {
    err = ''
    try {
      code = await quickCode(address.trim())
      const s = await quickDone(() => there && !!code)
      if (s) ondone(s)
    } catch (e) {
      err = String(e)
      code = ''
    }
  }
  let field = $state<HTMLInputElement>()
  const first = (el: HTMLInputElement) => el.focus()
</script>

{#if code}
  <div class="quick" role="status">
    <p>{tx('On a device where you’re signed in to Jellyfin already, open your profile, choose Quick Connect and type this code:')}</p>
    <output>{code.slice(0, 3)} {code.slice(3)}</output>
    <p class="t-sub">{tx('Qistara signs in by itself once you have. Waiting…')}</p>
    <button class="btn press" onclick={() => (code = '')}>{tx('Use my password instead')}</button>
  </div>
{:else}
  <form onsubmit={(e) => (e.preventDefault(), submit())}>
    <label>
      <span>{tx('Server address')}</span>
      <!-- svelte-ignore a11y_autofocus -->
      <input bind:value={address} {@attach (el) => { if (!again) first(el) }} onblur={look} placeholder="musik.contoh.id · 192.168.1.5:4533" autocomplete="url" spellcheck="false" autocapitalize="off" />
      <small class:ok={!!found}>
        {#if looking}{tx('Looking for the server…')}
        {:else if found}<Icon name="CheckCircle" size={14} weight="fill" />{tx('{0} found', found.kind === 'jellyfin' ? `${KIND.jellyfin}${found.name ? ` (${found.name})` : ''}` : found.name || KIND.subsonic)}
        {:else}{tx('Navidrome, Jellyfin, Gonic, Airsonic, Ampache and others that speak Subsonic.')}{/if}
      </small>
    </label>
    <label>
      <span>{tx('User name')}</span>
      <input bind:value={user} autocomplete="username" spellcheck="false" autocapitalize="off" />
    </label>
    <label>
      <span>{tx('Password')}</span>
      <span class="pw">
        <input bind:this={field} bind:value={password} {@attach (el) => { if (again) first(el) }} type={visible ? 'text' : 'password'} autocomplete="current-password" spellcheck="false" />
        <button type="button" class="icon-btn press" aria-label={visible ? tx('Hide the password') : tx('Show the password')} aria-pressed={visible} onclick={() => (visible = !visible)}><Icon name={visible ? 'EyeSlash' : 'Eye'} size={16} /></button>
      </span>
    </label>
    {#if found?.address.startsWith('http://') && !isLan(found.address)}
      <p class="warn">{tx('This address isn’t encrypted (http://): someone on the way could read your sign-in. Use https:// if the server has it.')}</p>
    {/if}
    {#if err}<p class="err" role="alert">{why(err)}</p>{/if}
    <div class="acts">
      <button class="btn primary big press" disabled={busy || !address.trim() || !user.trim() || (!password && found?.kind !== 'jellyfin')}>{busy ? tx('Signing In…') : tx('Sign In')}</button>
      {#if found?.kind === 'jellyfin'}<button type="button" class="btn big press" onclick={quick}>{tx('Use a code (Quick Connect)')}</button>{/if}
      {#if oncancel}<button type="button" class="btn big press" onclick={oncancel}>{tx('Cancel')}</button>{/if}
    </div>
    <p class="t-sub">{again ? tx('Signing in to {0} again.', serverName(again)) : ''} {tx('What signs you in is kept in {0} and only ever sent to this server.', KEY_STORE)}</p>
  </form>
{/if}

<style>
  form { display: grid; gap: 14px; max-width: 460px; }
  label { display: grid; gap: 5px; font-weight: 600; }
  input {
    width: 100%; height: 38px; padding: 0 12px; border: 1px solid var(--sep); border-radius: var(--r); outline: none;
    background: var(--bg); color: var(--text); font-size: 14px; font-weight: 400;
  }
  input:focus { border-color: var(--accent); box-shadow: 0 0 0 1px var(--accent); }
  input::placeholder { color: var(--text-2); }
  small { display: flex; align-items: center; gap: 5px; min-height: 17px; font-size: 12px; font-weight: 400; color: var(--text-2); }
  .ok { color: var(--signal-sage); }
  .pw { position: relative; }
  .pw input { padding-right: 42px; }
  .pw .icon-btn { position: absolute; right: 3px; top: 3px; }
  p { margin: 0; line-height: 1.5; }
  .acts { display: flex; flex-wrap: wrap; gap: 8px; }
  .acts .btn { padding: 0 20px; }
  .btn:disabled { opacity: 0.5; }
  .err { color: var(--signal-veil); }
  .warn { padding: 9px 12px; border-radius: var(--r); background: color-mix(in srgb, var(--accent) 14%, transparent); }
  .quick { display: grid; gap: 12px; justify-items: start; max-width: 460px; }
  output { font-size: 44px; font-weight: 700; letter-spacing: 0.04em; font-variant-numeric: tabular-nums; user-select: text; }
</style>
