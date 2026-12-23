// Your Stats: sums over the days you listened (user.rs `when_played`), as bars for a period.

export type Period = 'week' | 'month' | 'year' | 'all'
/** A local date, plays that day, seconds heard. */
export type Day = [date: string, plays: number, secs: number]
export interface Bar { label: string; title: string; plays: number; secs: number }

const pad = (n: number) => String(n).padStart(2, '0')
export const dateKey = (d: Date) => `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`
const plus = (d: Date, days: number) => new Date(d.getFullYear(), d.getMonth(), d.getDate() + days)

/** The first moment of a period: this week is the last seven days, a month and a year are the calendar's. */
export function startOf(p: Period, now: Date): Date {
  if (p === 'week') return plus(now, -6)
  if (p === 'month') return new Date(now.getFullYear(), now.getMonth(), 1)
  if (p === 'year') return new Date(now.getFullYear(), 0, 1)
  return new Date(0)
}

const sum = (days: Day[]) => ({ plays: days.reduce((s, d) => s + d[1], 0), secs: days.reduce((s, d) => s + d[2], 0) })

/** A bar for each day of a week or month, each month of a year, and each month or (after two years) year of all time. */
export function bars(days: Day[], p: Period, now: Date, locale?: string): Bar[] {
  const fmt = (d: Date, o: Intl.DateTimeFormatOptions) => d.toLocaleDateString(locale, o)
  const from = dateKey(startOf(p, now))
  const mine = p === 'all' ? days : days.filter((d) => d[0] >= from)
  const of = (prefix: string) => sum(mine.filter((d) => d[0].startsWith(prefix)))
  if (p === 'week' || p === 'month') {
    const first = startOf(p, now)
    const count = p === 'week' ? 7 : new Date(now.getFullYear(), now.getMonth() + 1, 0).getDate()
    return Array.from({ length: count }, (_, i) => {
      const d = plus(first, i)
      return { label: p === 'week' ? fmt(d, { weekday: 'short' }) : String(d.getDate()), title: fmt(d, { weekday: 'long', day: 'numeric', month: 'long' }), ...of(dateKey(d)) }
    })
  }
  const start = p === 'year' || !mine.length ? new Date(now.getFullYear(), 0, 1) : new Date(+mine[0][0].slice(0, 4), +mine[0][0].slice(5, 7) - 1, 1)
  const end = p === 'year' ? 11 : now.getMonth()
  const months = (now.getFullYear() - start.getFullYear()) * 12 + end - start.getMonth() + 1
  if (months > 24) {
    return Array.from({ length: now.getFullYear() - start.getFullYear() + 1 }, (_, i) => {
      const y = String(start.getFullYear() + i)
      return { label: y, title: y, ...of(y) }
    })
  }
  return Array.from({ length: months }, (_, i) => {
    const d = new Date(start.getFullYear(), start.getMonth() + i, 1)
    return { label: fmt(d, { month: 'short' }), title: fmt(d, { month: 'long', year: 'numeric' }), ...of(dateKey(d).slice(0, 7)) }
  })
}

export const totals = (days: Day[], p: Period, now: Date) => {
  const mine = days.filter((d) => p === 'all' || d[0] >= dateKey(startOf(p, now)))
  return { ...sum(mine), days: mine.length }
}

/** Days in a row with music: the run that reaches today (or yesterday: today isn't over), and the longest ever. */
export function streak(days: Day[], now: Date) {
  let longest = 0
  let run = 0
  let last = ''
  for (const [d] of days) {
    run = last && dateKey(plus(new Date(`${last}T12:00:00`), 1)) === d ? run + 1 : 1
    longest = Math.max(longest, run)
    last = d
  }
  const current = last === dateKey(now) || last === dateKey(plus(now, -1)) ? run : 0
  return { current, longest }
}
