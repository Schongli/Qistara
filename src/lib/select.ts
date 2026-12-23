// Picking rows in a list of songs: click, Ctrl+click, Shift+click. Pure; rows.svelte.ts holds the state.

export interface Picked { rows: Set<number>; anchor: number }
export const NOTHING: Picked = { rows: new Set(), anchor: 0 }

/** The rows picked after clicking row `i`: that one, or with `toggle` (Ctrl) it as well, or with `range` (Shift) all
 *  from the last one clicked. */
export function pick(was: Picked, i: number, { toggle = false, range = false } = {}): Picked {
  if (range) {
    const [from, to] = [Math.min(was.anchor, i), Math.max(was.anchor, i)]
    const rows = new Set(toggle ? was.rows : [])
    for (let r = from; r <= to; r++) rows.add(r)
    return { rows, anchor: was.anchor }
  }
  if (!toggle) return { rows: new Set([i]), anchor: i }
  const rows = new Set(was.rows)
  if (!rows.delete(i)) rows.add(i)
  return { rows, anchor: i }
}

/** What an action on row `i` stands for, in list order: every picked row when it's one of them, else just it. */
export const actsOn = (p: Picked, i: number) => (p.rows.has(i) ? [...p.rows].sort((a, b) => a - b) : [i])

/** Where rows dropped before or after row `i` land once they've left their own places in the list. */
export function landing(from: number[], i: number, after: boolean): number {
  const at = after ? i + 1 : i
  return at - from.filter((f) => f < at).length
}

/** Moves several rows together, keeping their order. */
export function moveRows<T>(items: T[], from: number[], i: number, after: boolean): T[] {
  const gone = new Set(from)
  const rest = items.filter((_, j) => !gone.has(j))
  rest.splice(landing(from, i, after), 0, ...[...from].sort((a, b) => a - b).map((j) => items[j]))
  return rest
}
