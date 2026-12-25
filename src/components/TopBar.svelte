<script lang="ts">
  import { tx } from '../lib/i18n.svelte'
  // The bar over the page: back and forward, what the page is about once its header has scrolled away, search and your
  // accounts; in the library also its pages, as tabs. It's clear until something scrolls under it. The window's own
  // buttons live in App.
  import Icon from './Icon.svelte'
  import { LIBRARY, serverItems, visible } from './Sidebar.svelte'
  import { account } from '../lib/account.svelte'
  import { nav, ui } from '../lib/nav.svelte'
  import { followLink, knowsLink } from '../lib/open'
  import { openMenu } from '../lib/menu.svelte'
  import { shown } from '../lib/keys.svelte'

  // caps: leave room for the caption buttons when nothing is docked to the right. solid: never clear
  let { caps = true, solid = false, tabs = false }: { caps?: boolean; solid?: boolean; tabs?: boolean } = $props()
  let input: HTMLInputElement
  $effect(() => {
    if (ui.search) input.focus()
  })

  function key(e: KeyboardEvent) {
    if (e.key === 'Escape') {
      nav.query = ''
      input.blur()
      if (nav.route.name === 'search') nav.back()
    } else if (e.key === 'Enter' && knowsLink(nav.query)) {
      const url = nav.query
      nav.query = ''
      input.blur()
      void followLink(url)
    }
  }

  const accounts = (e: MouseEvent) =>
    openMenu(e, [
      ...(account.info ? [{ label: tx('YouTube: {0}', account.info.name), action: () => nav.root({ name: 'ytm' }) }] : []),
      ...serverItems().map((s) => ({ label: s.label, action: () => nav.root(s.route) })),
      ...(account.info || serverItems().length ? (['sep'] as const) : []),
      { label: tx('Accounts and Servers…'), action: () => nav.root({ name: 'providers' }) },
      { label: tx('Settings'), action: () => nav.root({ name: 'settings' }), keys: 'Ctrl+,' },
    ])
</script>

<header class="bar" class:caps class:ground={solid || ui.scrolled} class:tabbed={tabs}>
  <div class="line" class:titled={ui.past && ui.headline} data-tauri-drag-region>
    <div class="hist" data-tauri-drag-region>
      <button class="icon-btn press menu" aria-label={tx('Menu')} aria-expanded={ui.drawer} onclick={() => (ui.drawer = !ui.drawer)}><Icon name="ListBullets" size={18} weight="bold" /></button>
      <button class="icon-btn press" aria-label={tx('Back')} disabled={!nav.canBack} onclick={() => nav.back()}><Icon name="CaretLeft" size={17} weight="bold" /></button>
      <button class="icon-btn press fwd" aria-label={tx('Forward')} disabled={!nav.canForward} onclick={() => nav.forward()}><Icon name="CaretRight" size={17} weight="bold" /></button>
      {#if ui.past && ui.headline}
        <div class="about" data-tauri-drag-region>
          {#if ui.headline.play}<button class="go press" aria-label={tx('Play {0}', ui.headline.title)} onclick={() => ui.headline?.play?.()}><Icon name="Play" size={13} weight="fill" /></button>{/if}
          <span class="ellipsis" data-tauri-drag-region>{ui.headline.title}</span>
        </div>
      {/if}
    </div>
    <label class="search">
      <Icon name="MagnifyingGlass" size={15} weight="bold" />
      <input
        bind:this={input}
        bind:value={nav.query}
        placeholder={tx('Search, or paste a link')}
        aria-label={tx('Search')}
        spellcheck="false"
        autocomplete="off"
        oninput={() => nav.route.name !== 'search' && nav.go({ name: 'search' })}
        onkeydown={key}
      />
      <kbd>{shown('Ctrl+F')}</kbd>
    </label>
    <button class="icon-btn press me" aria-label={tx('Accounts')} title={tx('Accounts')} aria-haspopup="menu" onclick={accounts}>
      {#if account.info?.photo}<img src={account.info.photo} alt="" />{:else}<Icon name="UserCircle" size={22} />{/if}
    </button>
  </div>
  {#if tabs}
    <nav class="tabs" aria-label={tx('Library')}>
      {#each LIBRARY.filter(visible) as it (it.id)}
        {@const on = nav.route.name === it.route.name}
        <button class="press" class:on aria-current={on ? 'page' : undefined} onclick={() => nav.root(it.route)}>{tx(it.label)}</button>
      {/each}
    </nav>
  {/if}
</header>

<style>
  .bar { position: absolute; z-index: 10; inset: 0 0 auto 0; border-bottom: 1px solid transparent; transition: background-color 160ms, border-color 160ms; }
  .ground { background: var(--bar); backdrop-filter: var(--blur); border-color: var(--sep); }
  /* beside a docked pane there may be little room: the arrows keep theirs, and a page's name takes some of the search's */
  .line { --hist: 66px; height: var(--top-h); display: grid; grid-template-columns: minmax(var(--hist), 1fr) minmax(min(180px, 35%), 400px) auto; align-items: center; gap: 10px; padding: 0 14px; }
  .line.titled { --hist: min(230px, 43%); }
  .caps .line { padding-right: 146px; }
  :global(.os-macos) .caps .line { padding-right: 14px; }
  .hist { display: flex; align-items: center; gap: 2px; min-width: 0; }
  .icon-btn:disabled { color: var(--text-3); background: none; }
  .about { display: flex; align-items: center; gap: 10px; min-width: 0; margin-left: 8px; font-weight: 650; font-size: 14px; animation: up 180ms var(--ease-out); }
  .go { flex: none; display: grid; place-items: center; width: 30px; height: 30px; border-radius: 50%; background: var(--accent); color: var(--on-accent); }
  @keyframes up { from { opacity: 0; transform: translateY(6px); } }
  .search {
    display: flex; align-items: center; gap: 8px; height: 32px; min-width: 0; padding: 0 10px 0 12px;
    border-radius: 16px; background: color-mix(in srgb, var(--text) 9%, transparent); color: var(--text-2);
  }
  .search:focus-within { box-shadow: 0 0 0 2px var(--accent); background: var(--bg); }
  input { flex: 1; min-width: 0; border: 0; background: none; outline: none; color: var(--text); text-overflow: ellipsis; }
  input::placeholder { color: var(--text-2); }
  kbd { font: 600 10px var(--font); color: var(--text-2); }
  .search:focus-within kbd { display: none; }
  .me img { width: 24px; height: 24px; border-radius: 50%; }
  .tabs { display: flex; gap: 2px; height: 40px; align-items: flex-start; padding: 2px 30px 0 18px; overflow-x: auto; scrollbar-width: none; mask-image: linear-gradient(to left, transparent, #000 30px); }
  .tabs button { flex: none; height: 30px; padding: 0 12px; border-radius: 15px; font-weight: 600; color: var(--text-2); white-space: nowrap; }
  .tabs button:hover { color: var(--text); background: var(--fill); }
  .tabs .on { color: var(--text); background: var(--fill-2); }
  .menu { display: none; }
  @media (max-width: 600px) {
    .line { grid-template-columns: auto minmax(0, 1fr) auto; gap: 6px; padding-left: 10px; }
    .about, .fwd { display: none; }
    /* Caps.svelte's buttons are 36 px wide here, and always over this bar (the pane is a sheet below it) */
    :global(.has-caps) .line { padding-right: 114px; }
    .menu { display: grid; }
    .tabs { padding: 2px 10px 0; }
    kbd { display: none; }
  }
  @media (prefers-reduced-transparency: reduce) { .ground { backdrop-filter: none; } }
</style>
