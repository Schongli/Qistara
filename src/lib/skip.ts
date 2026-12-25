/** The part (of those not `done` yet) that time `t` is in, unless hardly any of it is left. */
export const partAt = (parts: [number, number][], t: number, done: Set<number>): number =>
  parts.findIndex(([a, b], i) => !done.has(i) && t >= a && t < b - 0.7)
