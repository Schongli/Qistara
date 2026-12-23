import { describe, expect, it } from 'vitest'
import { actsOn, landing, moveRows, NOTHING, pick } from './select'

const rows = (p: { rows: Set<number> }) => [...p.rows].sort((a, b) => a - b)

describe('picking rows', () => {
  it('picks one, adds and takes out with Ctrl, and a run with Shift', () => {
    let p = pick(NOTHING, 3)
    expect(rows(p)).toEqual([3])
    p = pick(p, 5, { toggle: true })
    expect(rows(p)).toEqual([3, 5])
    p = pick(p, 3, { toggle: true })
    expect(rows(p)).toEqual([5])
    p = pick(pick(p, 6), 9, { range: true })
    expect(rows(p)).toEqual([6, 7, 8, 9])
    // the run starts at the same row again
    expect(rows(pick(p, 4, { range: true }))).toEqual([4, 5, 6])
  })
  it('acts on all of them, or on the row outside them', () => {
    const p = pick(pick(NOTHING, 8), 2, { toggle: true })
    expect(actsOn(p, 8)).toEqual([2, 8])
    expect(actsOn(p, 5)).toEqual([5])
  })
})

describe('moving rows', () => {
  const abc = ['a', 'b', 'c', 'd', 'e']
  it('lands where the line showed, up or down', () => {
    expect(moveRows(abc, [0], 3, false)).toEqual(['b', 'c', 'a', 'd', 'e'])
    expect(moveRows(abc, [0], 4, true)).toEqual(['b', 'c', 'd', 'e', 'a'])
    expect(moveRows(abc, [4], 0, false)).toEqual(['e', 'a', 'b', 'c', 'd'])
    expect(moveRows(abc, [2], 2, true)).toEqual(abc)
    expect(landing([0], 3, false)).toBe(2)
  })
  it('keeps several together and in order', () => {
    expect(moveRows(abc, [3, 0], 1, true)).toEqual(['b', 'a', 'd', 'c', 'e'])
  })
})
