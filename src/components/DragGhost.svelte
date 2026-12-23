<script lang="ts">
  // What's being dragged, beside the pointer (dnd.svelte.ts).
  import { dnd } from '../lib/dnd.svelte'
</script>

{#if dnd.drag}
  <div class="ghost ellipsis" style:transform="translate({dnd.x + 14}px, {dnd.y + 10}px)" aria-hidden="true">{dnd.drag.label}</div>
{/if}

<style>
  .ghost {
    position: fixed; z-index: 120; top: 0; left: 0; max-width: 260px; padding: 6px 12px; border-radius: var(--r); pointer-events: none;
    background: var(--accent); color: var(--on-accent); font-weight: 600; box-shadow: var(--shadow-pop);
  }
</style>
