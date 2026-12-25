<script lang="ts">
  // A sheet over the app, on the browser's own <dialog>: it keeps the keyboard inside, closes with Esc or a click beside
  // it, and gives the focus back to where it was.
  import { tx } from '../lib/i18n.svelte'
  import type { Snippet } from 'svelte'
  import Icon from './Icon.svelte'

  let { title, width = 560, onclose, children }: { title: string; width?: number; onclose: () => void; children: Snippet } = $props()
  const open = (el: HTMLDialogElement) => {
    el.showModal()
    return () => el.close()
  }
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions, a11y_click_events_have_key_events (Esc closes it: oncancel) -->
<dialog
  aria-label={title} style:--w="{width}px" {@attach open}
  oncancel={(e) => (e.preventDefault(), onclose())}
  onkeydown={(e) => e.stopPropagation()}
  onpointerdown={(e) => e.target === e.currentTarget && onclose()}
>
  <div class="in">
    <header><h2 class="t-h2">{title}</h2><button class="icon-btn press" aria-label={tx('Close')} onclick={onclose}><Icon name="X" size={15} weight="bold" /></button></header>
    {@render children()}
  </div>
</dialog>

<style>
  dialog {
    width: min(var(--w), 94vw); max-height: 86vh; margin: 9vh auto auto; padding: 0; overflow: hidden; display: flex;
    border: 1px solid var(--sep); border-radius: var(--r-xl); background: var(--bg-2); color: var(--text); box-shadow: var(--shadow-pop); animation: come 200ms var(--ease-out);
  }
  dialog::backdrop { background: var(--sheet-dim); animation: fade 180ms; }
  .in { flex: 1; min-width: 0; overflow-y: auto; overscroll-behavior: contain; padding: 16px 20px 20px; }
  header { display: flex; align-items: center; justify-content: space-between; gap: 12px; margin-bottom: 8px; }
  h2 { margin: 0; }
  header .icon-btn { margin-right: -8px; }
  @keyframes come { from { opacity: 0; transform: translateY(-10px) scale(0.985); } }
  @keyframes fade { from { opacity: 0; } }
  @media (prefers-reduced-motion: reduce) { dialog, dialog::backdrop { animation: none; } }
</style>
