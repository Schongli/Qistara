<script lang="ts">
  import { tx } from '../lib/i18n.svelte'
  // YT Music's search field: suggestions while you type, and what you searched for lately when it's empty.
  import Icon from './Icon.svelte'
  import Artwork from './Artwork.svelte'
  import { remember, suggest, ytm, type Item, type Suggestions } from '../lib/ytmusic.svelte'

  let { q = $bindable(), busy, onsearch, onpick }: { q: string; busy: boolean; onsearch: () => void; onpick: (i: Item) => void } = $props()

  type Option = { text: string; item?: Item; recent?: boolean }
  let open = $state(false)
  let at = $state(-1) // the highlighted option; -1: the text as typed
  let got = $state.raw<{ for: string; s: Suggestions } | null>(null)
  let el: HTMLFormElement

  const typed = $derived(q.trim())
  const options = $derived<Option[]>(
    !typed ? ytm.recent.map((text) => ({ text, recent: true }))
    : got ? [...got.s.searches.slice(0, 6).map((text) => ({ text })), ...got.s.items.slice(0, 4).map((item) => ({ text: item.title, item }))]
    : [],
  )
  const shown = $derived(open && options.length > 0)

  // the latest text wins; the last suggestions stay up until the new ones are here, so the list doesn't blink
  let timer: ReturnType<typeof setTimeout>
  function typing() {
    open = true
    at = -1
    clearTimeout(timer)
    const want = typed
    if (!want) return void (got = null)
    timer = setTimeout(() => suggest(want).then((s) => typed === want && (got = { for: want, s }), () => {}), 150)
  }
  function go() {
    clearTimeout(timer)
    open = false
    if (typed) remember(typed)
    onsearch()
  }
  function choose(o: Option) {
    if (o.item) return (open = false), onpick(o.item)
    q = o.text
    go()
  }
  function key(e: KeyboardEvent) {
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      if (!shown) open = true
      else at = ((at + 1 + (e.key === 'ArrowDown' ? 1 : options.length)) % (options.length + 1)) - 1
    } else if (e.key === 'Enter' && shown && options[at]) choose(options[at])
    else if (e.key === 'Escape' && shown) open = false
    else return
    e.preventDefault()
    e.stopPropagation()
  }
</script>

<form class="search" bind:this={el} onsubmit={(e) => (e.preventDefault(), go())} onfocusout={(e) => !el.contains(e.relatedTarget as Node) && (open = false)}>
  <Icon name="MagnifyingGlass" size={15} />
  <input
    bind:value={q} type="search" placeholder={tx('Songs, albums, artists, playlists')} aria-label={tx('Search YT Music')} spellcheck="false" autocomplete="off"
    role="combobox" aria-expanded={shown} aria-controls="ytm-suggest" aria-autocomplete="list" aria-activedescendant={shown && at >= 0 ? `ytm-s${at}` : undefined}
    oninput={typing} onfocus={() => (open = true)} onclick={() => (open = true)} onkeydown={key}
  />
  {#if busy}<span class="t-sub" role="status">{tx('Searching…')}</span>{/if}
  {#if shown}
    <!-- pointerdown keeps the focus in the field, so the list doesn't close before the click lands -->
    <div class="list" id="ytm-suggest" role="listbox" aria-label={typed ? tx('Suggestions') : tx('Recent searches')} tabindex="-1" onpointerdown={(e) => e.preventDefault()}>
      {#each options as o, i (i)}
        <div class="opt" class:on={i === at} class:item={!!o.item} id="ytm-s{i}" role="option" aria-selected={i === at} tabindex="-1" onpointerenter={() => (at = i)} onclick={() => choose(o)} onkeydown={key}>
          {#if o.item}
            <Artwork art={o.item.thumb} size="34px" radius={o.item.kind === 'artist' ? '50%' : '4px'} shadow={false} />
            <span class="txt"><span class="ellipsis">{o.text}</span><span class="t-sub ellipsis">{o.item.subtitle || o.item.kind}</span></span>
          {:else}
            <span class="ic"><Icon name={o.recent ? 'ClockCounterClockwise' : 'MagnifyingGlass'} size={14} /></span>
            <span class="txt ellipsis">{o.text}</span>
            {#if o.recent}
              <button type="button" class="rm" tabindex="-1" aria-label={tx('Forget “{0}”', o.text)} onclick={(e) => (e.stopPropagation(), remember(o.text, false))}><Icon name="X" size={11} weight="bold" /></button>
            {/if}
          {/if}
        </div>
      {/each}
    </div>
  {/if}
</form>

<style>
  .search { position: relative; z-index: 5; display: flex; align-items: center; gap: 8px; max-width: 560px; height: 38px; padding: 0 12px; border-radius: var(--r-lg); background: var(--fill); color: var(--text-2); }
  .search:focus-within { box-shadow: 0 0 0 2px var(--accent); }
  input { flex: 1; min-width: 0; border: 0; background: none; color: var(--text); font: inherit; font-size: 14px; outline: none; }
  .list {
    position: absolute; top: calc(100% + 6px); left: 0; right: 0; padding: 5px; border-radius: var(--r-lg); color: var(--text);
    background: var(--bg); border: 1px solid var(--sep); box-shadow: var(--shadow-pop);
  }
  .opt { display: flex; align-items: center; gap: 10px; height: 34px; padding: 0 8px; border-radius: var(--r-sm); }
  .opt.item { height: 46px; }
  .opt.on { background: var(--fill-2); }
  .ic { width: 34px; display: grid; place-items: center; color: var(--text-3); }
  .txt { flex: 1; min-width: 0; }
  .item .txt { display: grid; line-height: 16px; }
  .rm { width: 24px; height: 24px; display: grid; place-items: center; border-radius: 50%; color: var(--text-3); }
  .rm:hover { background: var(--fill-2); color: var(--text); }
</style>
