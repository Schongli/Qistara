<script lang="ts">
  // One part of the Mixer: its level against a ruler, up and down. The beam of Home stood on end, so it reads the same: a
  // line with marks, and a blade where it is. Double-click puts it back up. Once it has the focus the arrow keys and the
  // wheel move it a little (not before: scrolling the pane past it would change the mix).
  let { value, label, dim = false, onchange }: { value: number; label: string; dim?: boolean; onchange: (v: number) => void } = $props()
  let el: HTMLDivElement
  let held = $state(false)

  const clamp = (v: number) => (v < 0.02 ? 0 : v > 0.98 ? 1 : v)
  function take(e: PointerEvent) {
    const r = el.getBoundingClientRect()
    onchange(clamp(1 - (e.clientY - r.top) / r.height))
  }
  function down(e: PointerEvent) {
    if (e.button !== 0) return
    el.setPointerCapture(e.pointerId)
    held = true
    take(e)
  }
  function wheel(e: WheelEvent) {
    if (document.activeElement !== el) return
    e.preventDefault()
    onchange(clamp(value - (e.deltaY / 100) * 0.05))
  }
  function key(e: KeyboardEvent) {
    const by = { ArrowUp: 0.02, ArrowRight: 0.02, ArrowDown: -0.02, ArrowLeft: -0.02, PageUp: 0.1, PageDown: -0.1, Home: -1, End: 1 }[e.key]
    if (!by) return
    onchange(clamp(Math.round((value + by * (e.shiftKey ? 5 : 1)) * 100) / 100))
    e.preventDefault()
    e.stopPropagation()
  }
</script>

<div
  bind:this={el} class="fader" class:held class:dim style:--at="{value * 100}%"
  role="slider" tabindex="0" aria-orientation="vertical" aria-label={label} aria-valuemin={0} aria-valuemax={100} aria-valuenow={Math.round(value * 100)} aria-valuetext="{Math.round(value * 100)}%"
  onpointerdown={down} onpointermove={(e) => held && take(e)} onpointerup={() => (held = false)} onpointercancel={() => (held = false)}
  ondblclick={() => onchange(1)} onkeydown={key} onwheel={wheel}
>
  <svg viewBox="0 0 12 100" preserveAspectRatio="none" aria-hidden="true"><path d={Array.from({ length: 21 }, (_, i) => `M12 ${i * 5}H${i % 10 === 0 ? 0 : i % 5 === 0 ? 4 : 8}`).join('')} vector-effect="non-scaling-stroke" /></svg>
  <span class="line"><i></i></span>
  <span class="blade"></span>
</div>

<style>
  .fader { position: relative; width: 56px; height: 100%; cursor: ns-resize; touch-action: none; border-radius: var(--r-sm); }
  svg { position: absolute; right: calc(50% + 4px); top: 0; width: 12px; height: 100%; overflow: visible; }
  path { stroke: rgba(255, 255, 255, 0.38); stroke-width: 1; fill: none; }
  .line { position: absolute; left: 50%; top: 0; bottom: 0; width: 1px; background: rgba(255, 255, 255, 0.4); }
  .line i { position: absolute; left: -1px; bottom: 0; width: 3px; height: var(--at); background: #fff; }
  /* the needle, lying across the line on its fulcrum */
  .blade { position: absolute; left: 50%; bottom: var(--at); width: 30px; height: 2px; margin: 0 0 -1px -10px; background: #fff; }
  .blade::after { content: ''; position: absolute; right: -7px; top: -5px; border: 6px solid transparent; border-left: 0; border-right: 8px solid #fff; }
  .dim { opacity: 0.55; }
  .fader:hover, .held, .fader:focus-visible { opacity: 1; }
  .fader:focus-visible { outline: 2px solid #fff; outline-offset: 6px; }
</style>
