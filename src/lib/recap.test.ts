import { describe, expect, it } from 'vitest'
import { bars, streak, totals, type Day } from './recap'

const now = new Date(2026, 11, 23, 9)
const days: Day[] = [
  ['2025-12-31', 1, 100], ['2026-02-28', 2, 200], ['2026-03-01', 1, 60], ['2026-12-16', 4, 400], ['2026-12-17', 1, 10],
  ['2026-12-20', 3, 300], ['2026-12-21', 1, 50], ['2026-12-22', 5, 500],
]

describe('Your Stats', () => {
  it('has a bar for every day, listened or not', () => {
    const week = bars(days, 'week', now, 'en')
    expect(week.map((b) => [b.label, b.plays])).toEqual([['Thu', 1], ['Fri', 0], ['Sat', 0], ['Sun', 3], ['Mon', 1], ['Tue', 5], ['Wed', 0]])
    const month = bars(days, 'month', now, 'en')
    expect([month.length, month[15].plays, month[15].title]).toEqual([31, 4, 'Wednesday, December 16'])
  })
  it('goes by month over a year, and by year over many', () => {
    const year = bars(days, 'year', now, 'en')
    expect(year.map((b) => b.plays)).toEqual([0, 2, 1, 0, 0, 0, 0, 0, 0, 0, 0, 14])
    const all = bars(days, 'all', now, 'en')
    expect([all.length, all[0].title, all[0].plays]).toEqual([13, 'December 2025', 1])
    expect(bars([['2022-05-01', 9, 1], ...days], 'all', now, 'en').map((b) => [b.label, b.plays])).toEqual([['2022', 9], ['2023', 0], ['2024', 0], ['2025', 1], ['2026', 17]])
    expect(bars([], 'all', now, 'en')).toHaveLength(12)
  })
  it('adds a period up', () => {
    expect(totals(days, 'month', now)).toEqual({ plays: 14, secs: 1260, days: 5 })
    expect(totals(days, 'all', now).plays).toBe(18)
  })
  it('counts days in a row, today still open, across months', () => {
    expect(streak(days, now)).toEqual({ current: 3, longest: 3 })
    expect(streak(days, new Date(2026, 11, 25))).toEqual({ current: 0, longest: 3 })
    expect(streak(days.slice(0, 3), new Date(2026, 2, 1))).toEqual({ current: 2, longest: 2 })
    expect(streak([], now)).toEqual({ current: 0, longest: 0 })
  })
})
