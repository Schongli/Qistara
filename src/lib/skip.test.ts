import { expect, it } from 'vitest'
import { partAt } from './skip'

it('finds the part that plays, once', () => {
  const parts: [number, number][] = [[0, 21.8], [249.4, 281.5]]
  expect(partAt(parts, 0, new Set())).toBe(0)
  expect(partAt(parts, 12, new Set())).toBe(0)
  expect(partAt(parts, 21.3, new Set())).toBe(-1) // half a second isn't worth a jump
  expect(partAt(parts, 100, new Set())).toBe(-1)
  expect(partAt(parts, 250, new Set())).toBe(1)
  expect(partAt(parts, 12, new Set([0]))).toBe(-1)
})
