<script lang="ts" module>
  export interface Choice {
    id: string
    label: string
    sub?: string
    /** a cover, or else an icon */
    art?: string | null
    round?: boolean
    icon?: string
    keys?: string
    /** `also`: chosen with Shift+Enter or Shift+click, for whatever the hint says that does */
    run: (also: boolean) => unknown
  }
</script>

<script lang="ts">
  import { tx } from '../lib/i18n.svelte'
  // A search field over a short list, driven from the keyboard: Quick Search and Add to Playlist.
  import { tick } from 'svelte'
  import Icon from './Icon.svelte'
  import Artwork from './Artwork.svelte'

  let { label, placeholder, query = $bindable(), groups, hint, onclose }: {
    label: string
    placeholder: string
    query: string
    groups: { title: string; items: Choice[] }[]
    hint: string
    onclose: () => void
  } = $props()

  const all = $derived(groups.flatMap((g) => g.items))
  let at = $state(0)
  let input = $state<HTMLInputElement>()
  let list = $state<HTMLDivElement>()
  const before = document.activeElement as HTMLElement | null
  $effect(() => {
    input?.focus()
    return () => before?.focus?.()
  })
  $effect(() => {
    void query
    at = 0
  })

  async function step(by: number) {
    if (!all.length) return
    at = (at + by + all.length) % all.length
    await tick()
    list?.querySelector('.sel')?.scrollIntoView({ block: 'nearest' })
  }
  function choose(c: Choice | undefined, also: boolean) {
    if (!c) return
    // first: closing takes away what the choice was made about
    void c.run(also)
    onclose()
  }
  function key(e: KeyboardEvent) {
    if (e.key === 'ArrowDown') step(1)
    else if (e.key === 'ArrowUp') step(-1)
    else if (e.key === 'Enter' && !e.isComposing) choose(all[at], e.shiftKey)
    else if (e.key === 'Escape') onclose()
    else return
    e.preventDefault()
    e.stopPropagation()
  }
</script>

<div class="scrim" role="presentation" onpointerdown={onclose}></div>
<div class="picker" role="dialog" aria-modal="true" aria-label={label}>
  <label class="field">
    <Icon name="MagnifyingGlass" size={17} weight="bold" />
    <input
      bind:this={input} bind:value={query} {placeholder} aria-label={label} spellcheck="false" autocomplete="off"
      role="combobox" aria-expanded="true" aria-controls="picker-list" aria-activedescendant={all[at] ? `pick-${all[at].id}` : undefined}
      onkeydown={key}
    />
  </label>
  <div class="list" id="picker-list" role="listbox" aria-label={label} bind:this={list}>
    {#each groups.filter((g) => g.items.length) as g (g.title)}
      <div class="title" role="presentation">{g.title}</div>
      {#each g.items as c (c.id)}
        {@const on = all[at]?.id === c.id}
        <!-- the keyboard stays in the field (combobox), which chooses with Enter -->
        <!-- svelte-ignore a11y_click_events_have_key_events -->
        <div class="item" class:sel={on} id="pick-{c.id}" role="option" tabindex="-1" aria-selected={on} onpointermove={() => (at = all.indexOf(c))} onclick={(e) => choose(c, e.shiftKey)}>
          {#if c.icon}<span class="ic"><Icon name={c.icon} size={17} /></span>{:else}<Artwork art={c.art ?? null} size="32px" radius={c.round ? '50%' : 'var(--r-xs)'} shadow={false} />{/if}
          <span class="txt"><span class="ellipsis">{c.label}</span>{#if c.sub}<span class="t-sub ellipsis">{c.sub}</span>{/if}</span>
          {#if c.keys}<kbd>{c.keys}</kbd>{/if}
        </div>
      {/each}
    {:else}
      <p class="t-sub none">{tx('Nothing found.')}</p>
    {/each}
  </div>
  <div class="hint t-sub">{hint}</div>
</div>

<style>
  .scrim { position: fixed; inset: 0; z-index: 92; background: var(--sheet-dim); animation: fade 140ms; }
  .picker {
    position: fixed; z-index: 93; top: min(14vh, 120px); left: 50%; width: min(620px, calc(100vw - 32px)); max-height: min(70vh, 620px);
    transform: translateX(-50%); display: flex; flex-direction: column; border-radius: var(--r-lg); overflow: hidden;
    background: var(--bg-2); border: 1px solid var(--sep); box-shadow: var(--shadow-pop); animation: come 180ms var(--ease-out);
  }
  @keyframes come { from { opacity: 0; transform: translate(-50%, -8px) scale(0.985); } }
  @keyframes fade { from { opacity: 0; } }
  .field { display: flex; align-items: center; gap: 12px; height: 52px; flex: none; padding: 0 18px; color: var(--text-2); border-bottom: 1px solid var(--sep); }
  input { flex: 1; min-width: 0; border: 0; background: none; outline: none; font-size: 16px; color: var(--text); }
  input::placeholder { color: var(--text-2); }
  .list { flex: 1; min-height: 0; overflow-y: auto; padding: 6px; }
  .title { padding: 10px 10px 4px; font-size: 11px; font-weight: 650; color: var(--text-2); }
  .item { display: flex; align-items: center; gap: 12px; min-height: 42px; padding: 5px 10px; border-radius: var(--r); }
  .item.sel { background: var(--fill-2); }
  .ic { display: grid; place-items: center; width: 32px; flex: none; color: var(--accent); }
  .txt { flex: 1; min-width: 0; display: grid; line-height: 17px; }
  kbd { font: inherit; font-size: 12px; color: var(--text-2); }
  .none { margin: 0; padding: 18px 12px; }
  .hint { flex: none; padding: 8px 18px; border-top: 1px solid var(--sep); }
  @media (max-width: 600px) { .picker { top: 12px; max-height: calc(100vh - 24px); } }
  @media (prefers-reduced-motion: reduce) { .picker, .scrim { animation: none; } }
</style>
