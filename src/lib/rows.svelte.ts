// A row of songs, in every list that has them (songRow): click picks it, Ctrl and Shift pick more, double-click or
// Enter plays, and the menu, dragging and Delete act on all that are picked.
import { tx } from './i18n.svelte'
import { tick } from 'svelte'
import { grab } from './dnd.svelte'
import { plural } from './format'
import type { Track } from './library.svelte'
import { openMenu, trackMenu, type MenuItem } from './menu.svelte'
import { queue } from './queue.svelte'
import { actsOn, NOTHING, pick, type Picked } from './select'

export class Selection {
  #p = $state.raw<Picked>(NOTHING)
  /** the songs the picked rows were: a list that changed underneath has other songs there, which aren't picked */
  #ids = new Map<number, number>()

  #set(p: Picked, list: Track[]) {
    this.#p = p
    this.#ids = new Map([...p.rows].map((i) => [i, list[i]?.id]))
  }
  has = (i: number, list: Track[]) => this.#p.rows.has(i) && this.#ids.get(i) === list[i]?.id
  /** The rows an action on row `i` stands for. */
  of = (i: number, list: Track[]) => (this.has(i, list) ? actsOn(this.#p, i).filter((r) => this.has(r, list)) : [i])
  pick(i: number, list: Track[], how?: { toggle: boolean; range: boolean }) {
    this.#set(pick(this.#p, i, how), list)
  }
  all(list: Track[]) {
    this.#set({ rows: new Set(list.keys()), anchor: 0 }, list)
  }
}

interface Options {
  /** the rows' place in a list that can take them elsewhere: names the list a drag comes from */
  list?: unknown
  onremove?: (rows: number[]) => void
  /** other first menu items (Up Next rows jump instead of playing) */
  play?: (i: number) => MenuItem[]
  onplay?: (i: number) => unknown
}

const names = (tracks: Track[]) => (tracks.length > 1 ? plural(tracks.length, 'song') : tracks[0].title)
const coarse = typeof matchMedia === 'undefined' ? null : matchMedia('(pointer: coarse)')

/** Spread onto what holds a list's rows: a grid to a screen reader, and one stop for Tab, which lands on the row you
 *  picked or the first one in view. The arrows go on from there. */
export const songGrid = (count: number, label = tx('Songs')) => !count ? { 'data-rows': '' } : ({
  'data-rows': '',
  role: 'grid',
  tabindex: 0,
  'aria-label': label,
  'aria-rowcount': count,
  'aria-multiselectable': true,
  onfocusin(e: FocusEvent) {
    const el = e.currentTarget as HTMLElement
    if (e.target === el) {
      const rows = [...el.querySelectorAll<HTMLElement>('[data-row]')]
      const row = rows.find((r) => r.ariaSelected === 'true') ?? rows.find((r) => r.getBoundingClientRect().top > 90) ?? rows[0]
      row?.focus()
    }
    // while the keyboard is inside, Shift+Tab goes on to what's before the list
    el.tabIndex = -1
  },
  onfocusout(e: FocusEvent) {
    const el = e.currentTarget as HTMLElement
    if (!el.contains(e.relatedTarget as Node | null)) el.tabIndex = 0
  },
})

/** Spread onto the row of `list[i]`, in a songGrid; what's in it is marked role="gridcell". */
export function songRow(sel: Selection, list: Track[], i: number, { list: from, onremove, play, onplay = (n) => queue.play(list, n) }: Options = {}) {
  const how = (e: MouseEvent) => ({ toggle: e.ctrlKey || e.metaKey, range: e.shiftKey })
  const touched = (e: MouseEvent) => coarse?.matches || (e as PointerEvent).pointerType === 'touch'
  const onRow = (e: Event) => !(e.target as Element).closest('button, input, select')
  return {
    'data-row': i,
    role: 'row' as const,
    tabindex: -1,
    'aria-rowindex': i + 1,
    'aria-selected': sel.has(i, list),
    onpointerdown(e: PointerEvent) {
      if (e.pointerType === 'touch' || !onRow(e)) return
      const many = e.ctrlKey || e.metaKey || e.shiftKey
      // a press on one of several picked rows may start dragging them all: only letting go picks it alone (onclick)
      if (e.button === 0 ? many || !sel.has(i, list) : !sel.has(i, list)) sel.pick(i, list, e.button === 0 ? how(e) : undefined)
      if (!many) grab(e, () => {
        const rows = sel.of(i, list)
        const tracks = rows.map((r) => list[r])
        return { label: names(tracks), tracks, list: from ?? list, rows }
      })
    },
    onclick(e: MouseEvent) {
      if (!onRow(e)) return
      if (touched(e)) onplay(i)
      else if (!e.ctrlKey && !e.metaKey && !e.shiftKey) sel.pick(i, list)
    },
    ondblclick(e: MouseEvent) {
      if (onRow(e)) onplay(i)
    },
    oncontextmenu(e: MouseEvent) {
      if (!sel.has(i, list)) sel.pick(i, list)
      const rows = sel.of(i, list)
      const remove: MenuItem[] = onremove ? ['sep', { label: rows.length > 1 ? tx('Remove {0}', plural(rows.length, 'Song')) : tx('Remove'), action: () => onremove(rows), keys: 'Delete' }] : []
      openMenu(e, [...trackMenu(rows.map((r) => list[r]), { ...(rows.length === 1 && !play && { from: { list, index: i } }), play: rows.length === 1 ? play?.(i) : undefined }), ...remove])
    },
    async onkeydown(e: KeyboardEvent) {
      if (!onRow(e)) return
      const row = e.currentTarget as HTMLElement
      if (e.key === 'Enter') onplay(i)
      else if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'a') sel.all(list)
      else if (e.key === 'Delete' && onremove) onremove(sel.of(i, list))
      else if ((e.key === 'ArrowDown' || e.key === 'ArrowUp') && !e.ctrlKey && !e.metaKey && !e.altKey) {
        const to = i + (e.key === 'ArrowDown' ? 1 : -1)
        if (!list[to]) return
        sel.pick(to, list, { toggle: false, range: e.shiftKey })
        const table = row.closest('[data-rows]')
        await tick()
        const next = table?.querySelector<HTMLElement>(`[data-row="${to}"]`)
        next?.focus({ preventScroll: true })
        next?.scrollIntoView({ block: 'nearest' })
      } else return
      e.preventDefault()
      e.stopPropagation()
    },
  }
}
