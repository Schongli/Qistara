<script lang="ts">
  // Pointer-driven slider: tracks the pointer 1:1 from pointer-down, keeps tracking outside
  // its bounds (pointer capture) and only commits on release unless `live` is set.
  // `wheel` (step per mouse-wheel notch) turns on scrolling over the slider to change it.
  // `tip` names the value under the pointer in a bubble above it (the time a click would seek to).
  let { value, max = 1, label, live = false, wheel = 0, tip, onchange, class: cls = '' }: {
    value: number
    max?: number
    label: string
    live?: boolean
    wheel?: number
    tip?: (v: number) => string
    onchange: (v: number) => void
    class?: string
  } = $props()

  let el: HTMLDivElement
  let drag = $state<number | null>(null)
  // the owner reports the new value asynchronously (mpv), so quick notches build on this, not on a stale `value`
  let pending = $state<number | null>(null)
  let settle: ReturnType<typeof setTimeout>
  const shown = $derived(drag ?? pending ?? value)
  const pct = $derived(max > 0 ? Math.min(100, Math.max(0, (shown / max) * 100)) : 0)

  const at = (e: PointerEvent) => {
    const r = el.getBoundingClientRect()
    return Math.min(1, Math.max(0, (e.clientX - r.left) / r.width)) * max
  }
  function down(e: PointerEvent) {
    if (e.button !== 0) return
    el.setPointerCapture(e.pointerId)
    drag = at(e)
    if (live) onchange(drag)
  }
  let over = $state<number | null>(null)
  function moveTo(e: PointerEvent) {
    if (tip) over = at(e)
    if (drag === null) return
    drag = at(e)
    if (live) onchange(drag)
  }
  function up() {
    if (drag === null) return
    onchange(drag)
    drag = null
  }
  function key(e: KeyboardEvent) {
    const step = max / (e.shiftKey ? 10 : 50)
    if (e.key === 'ArrowRight' || e.key === 'ArrowUp') onchange(Math.min(max, value + step))
    else if (e.key === 'ArrowLeft' || e.key === 'ArrowDown') onchange(Math.max(0, value - step))
    else return
    e.preventDefault()
    e.stopPropagation()
  }
  function scroll(e: WheelEvent) {
    if (!wheel || drag !== null) return
    e.preventDefault()
    // one notch is ~100 px; a touchpad sends fractions of that
    pending = Math.min(max, Math.max(0, (pending ?? value) - (e.deltaY / 100) * wheel))
    onchange(pending)
    clearTimeout(settle)
    settle = setTimeout(() => (pending = null), 400)
  }
</script>

<div
  bind:this={el}
  class="slider {cls}"
  class:dragging={drag !== null}
  role="slider"
  tabindex="0"
  aria-label={label}
  aria-valuemin={0}
  aria-valuemax={max}
  aria-valuenow={Math.round(shown)}
  aria-valuetext={tip ? tip(shown) : `${Math.round(pct)}%`}
  onpointerdown={down}
  onpointermove={moveTo}
  onpointerup={up}
  onpointercancel={() => (drag = over = null)}
  onpointerleave={() => (over = null)}
  onkeydown={key}
  onwheel={scroll}
>
  <div class="track"><div class="fill" style:width="{pct}%"></div></div>
  <div class="knob" style:left="{pct}%"></div>
  {#if tip && max > 0 && (over ?? drag) !== null}<div class="tip" aria-hidden="true" style:left="{((drag ?? over)! / max) * 100}%">{tip((drag ?? over)!)}</div>{/if}
</div>

<style>
  .slider { position: relative; height: 16px; display: flex; align-items: center; touch-action: none; }
  .track { position: relative; width: 100%; height: 4px; border-radius: 2px; background: var(--fill-2); overflow: hidden; transition: height 140ms var(--ease-out); }
  .fill { height: 100%; background: var(--text-2); }
  .slider:hover .track, .dragging .track { height: 6px; }
  .knob {
    position: absolute; top: 50%; width: 12px; height: 12px; margin: -6px 0 0 -6px; border-radius: 50%;
    background: #fff; box-shadow: 0 0 0 0.5px rgba(0, 0, 0, 0.2), 0 1px 3px rgba(0, 0, 0, 0.3);
    opacity: 0; transform: scale(0.6); transition: opacity 140ms, transform 140ms var(--ease-out);
  }
  .slider:hover .knob, .dragging .knob, .slider:focus-visible .knob { opacity: 1; transform: scale(1); }
  .slider:focus-visible { outline-offset: 4px; }
  .tip {
    position: absolute; bottom: 20px; z-index: 1; padding: 2px 7px; border-radius: var(--r-xs); transform: translateX(-50%); pointer-events: none;
    background: #1c1f26; color: #fff; font-size: 11px; font-weight: 600; font-variant-numeric: tabular-nums; box-shadow: var(--shadow-pop);
  }
</style>
