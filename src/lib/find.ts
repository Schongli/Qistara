// Matching a typed search against names: every word must be there, accents and case aside, and the best fit comes first.

/** Text as it is compared: case, accents and vowel marks aside. */
export const fold = (s: string) => s.normalize('NFKD').replace(/\p{M}+/gu, '').toLowerCase()
export const words = (q: string) => fold(q).split(/\s+/).filter(Boolean)

/** How well the words fit (0 = not at all). `fields` are folded; the first is the name, which counts most. */
export function score(q: string[], fields: string[]): number {
  let total = 0
  for (const w of q) {
    let best = 0
    for (let i = 0; i < fields.length && best < 6; i++) {
      const at = fields[i].indexOf(w)
      if (at < 0) continue
      // the start of the name, then the start of any word in it, then anywhere
      const fit = at === 0 ? 3 : /[\s\p{P}\p{S}]/u.test(fields[i][at - 1]) ? 2 : 1
      best = Math.max(best, i === 0 ? fit * 2 : fit)
    }
    if (!best) return 0
    total += best
  }
  const phrase = q.join(' ')
  return total + (fields[0] === phrase ? 6 : fields[0].startsWith(phrase) ? 3 : 0)
}

const folded = new WeakMap<object, string[]>()
/** The best `n` of `items` for a search, best first; items that fit equally well keep their order. */
export function best<T extends object>(q: string[], items: T[], fields: (x: T) => string[], n: number): T[] {
  if (!q.length) return []
  const hits: { x: T; s: number }[] = []
  for (const x of items) {
    let f = folded.get(x)
    if (!f) folded.set(x, (f = fields(x).map(fold)))
    const s = score(q, f)
    if (s) hits.push({ x, s })
  }
  return hits.sort((a, b) => b.s - a.s).slice(0, n).map((h) => h.x)
}
