// Dragging songs and rows: to another place in a list, onto a playlist, into Up Next. Done with the pointer because on
// Windows Tauri takes the web's own drag and drop over (for files dropped on the window), so it never starts there.
import type { Track } from './library.svelte'

export interface Drag {
  label: string
  /** the songs being dragged; a playlist or a lyrics source has none */
  tracks: Track[]
  /** the list the rows come from, and which rows: the list itself moves them, any other place takes the songs */
  list: unknown
  rows: number[]
}
interface Zone {
  takes: (d: Drag) => boolean
  /** `after`: dropped on the lower half of the element */
  drop: (d: Drag, after: boolean) => unknown
}

class Dnd {
  drag = $state.raw<Drag | null>(null)
  x = $state(0)
  y = $state(0)
}
export const dnd = new Dnd()

const zones = new WeakMap<Element, Zone>()
/** `{@attach dropzone(…)}`: takes what's dropped on the element. `drop-line` in its class shows a line where rows will
 *  go, `drop-into` lights the element up (app.css). */
export const dropzone = (z: Zone) => (el: Element) => {
  zones.set(el, z)
  return () => zones.delete(el)
}

const EDGE = 48
/** Call from a row's onpointerdown: a drag starts once the pointer has moved a little. `make` says what is dragged. */
export function grab(e: PointerEvent, make: () => Drag | null) {
  // touch scrolls and long-presses instead; a button in the row keeps its own press (a grip is there to be dragged)
  if (e.button || e.pointerType === 'touch') return
  const inner = (e.target as Element).closest('button:not(.grip), input, select')
  if (inner && inner !== e.currentTarget) return
  const from = { x: e.clientX, y: e.clientY }
  let over: Element | null = null
  let after = false
  let timer = 0

  const mark = (el: Element | null, low: boolean) => {
    over?.classList.remove('drop-over', 'drop-after')
    over = el
    after = low
    over?.classList.add('drop-over')
    over?.classList.toggle('drop-after', low)
  }
  const look = () => {
    let n = document.elementFromPoint(dnd.x, dnd.y)
    while (n && !zones.get(n)?.takes(dnd.drag!)) n = n.parentElement
    const r = n?.getBoundingClientRect()
    mark(n, !!r && dnd.y > r.top + r.height / 2)
  }
  /** Near the top or bottom of what scrolls under the pointer, it scrolls. */
  const scroll = () => {
    for (let n = document.elementFromPoint(dnd.x, dnd.y); n; n = n.parentElement) {
      if (n.scrollHeight <= n.clientHeight || !/(auto|scroll)/.test(getComputedStyle(n).overflowY)) continue
      const r = n.getBoundingClientRect()
      const by = dnd.y < r.top + EDGE ? -10 : dnd.y > r.bottom - EDGE ? 10 : 0
      if (by) (n.scrollBy(0, by), look())
      return
    }
  }
  const move = (m: PointerEvent) => {
    if (!dnd.drag) {
      if (Math.hypot(m.clientX - from.x, m.clientY - from.y) < 6) return
      const d = make()
      if (!d) return end()
      dnd.drag = d
      document.documentElement.classList.add('dragging')
      timer = window.setInterval(scroll, 16)
    }
    dnd.x = m.clientX
    dnd.y = m.clientY
    look()
  }
  const end = () => {
    clearInterval(timer)
    mark(null, false)
    dnd.drag = null
    document.documentElement.classList.remove('dragging')
    removeEventListener('pointermove', move)
    removeEventListener('pointerup', up)
    removeEventListener('pointercancel', end)
    removeEventListener('keydown', esc, true)
  }
  const up = () => {
    const [d, zone, low] = [dnd.drag, over && zones.get(over), after]
    if (d) {
      // letting go isn't also a click on the row
      const swallow = (c: MouseEvent) => (c.stopPropagation(), c.preventDefault())
      addEventListener('click', swallow, { capture: true, once: true })
      setTimeout(() => removeEventListener('click', swallow, true))
    }
    end()
    if (d && zone) void zone.drop(d, low)
  }
  const esc = (k: KeyboardEvent) => {
    if (k.key === 'Escape' && dnd.drag) (k.stopPropagation(), k.preventDefault(), end())
  }
  addEventListener('pointermove', move)
  addEventListener('pointerup', up)
  addEventListener('pointercancel', end)
  addEventListener('keydown', esc, true)
}
