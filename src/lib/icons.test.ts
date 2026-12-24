// An icon that isn't in scripts/icon-map.json draws nothing, without a word: every name the app uses must be there.
import { expect, it } from 'vitest'
import { PHOSPHOR } from './icon-data'

const files: Record<string, string> = import.meta.glob(['../**/*.{svelte,ts}', '!../**/*.test.ts', '!./icon-*'], { query: '?raw', import: 'default', eager: true })

it('has every icon the app draws', () => {
  const used = new Map<string, string>()
  for (const [f, code] of Object.entries(files)) {
    const at = (names: string) => [...names.matchAll(/'([A-Z][A-Za-z]+)'/g)].forEach((m) => used.set(m[1], f))
    for (const m of code.matchAll(/<Icon\b[^>]*?\bname=(?:"([A-Z][A-Za-z]+)"|\{([^}]*)\})/g)) m[1] ? used.set(m[1], f) : at(m[2])
    for (const m of code.matchAll(/\bicon: ([^,\n}]+)/g)) at(m[1])
  }
  expect(used.size).toBeGreaterThan(60)
  expect([...used].filter(([n]) => !(n in PHOSPHOR))).toEqual([])
})
