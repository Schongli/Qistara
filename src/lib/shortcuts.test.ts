import { describe, expect, it } from 'vitest'
import { bindable, combo, display, keysOf, rebind, shortcutFor, SHORTCUTS, shortcutsFor } from './shortcuts'

const k = (key: string, mods: Partial<Record<'ctrlKey' | 'metaKey' | 'shiftKey' | 'altKey', boolean>> = {}) =>
  ({ key, ctrlKey: false, metaKey: false, shiftKey: false, altKey: false, ...mods })

describe('shortcuts', () => {
  it('spell a key press the way the table does', () => {
    expect(combo(k(' '))).toBe('Space')
    expect(combo(k('l', { ctrlKey: true }))).toBe('Ctrl+L')
    expect(combo(k('L', { ctrlKey: true, shiftKey: true }))).toBe('Ctrl+Shift+L')
    expect(combo(k('ArrowRight', { shiftKey: true }))).toBe('Shift+Right')
    expect(combo(k('ArrowUp', { ctrlKey: true }))).toBe('Ctrl+Up')
    expect(combo(k(',', { ctrlKey: true }))).toBe('Ctrl+,')
    expect(combo(k('/', { ctrlKey: true }))).toBe('Ctrl+/')
    expect(combo(k('ArrowLeft', { altKey: true }))).toBe('Alt+Left')
    expect(combo(k('Escape'))).toBe('Esc')
  })
  it('treat ⌘ as Ctrl, and keep "?" as typed', () => {
    expect(combo(k('s', { metaKey: true }))).toBe('Ctrl+S')
    expect(combo(k('?', { shiftKey: true }))).toBe('?')
  })
  it('have no two app shortcuts on the same keys', () => {
    const app = SHORTCUTS.filter((s) => s.group !== 'Video').map((s) => s.keys)
    expect(new Set(app).size).toBe(app.length)
    for (const s of SHORTCUTS) expect(combo(parse(s.keys)), s.keys).toBe(s.keys)
  })
  it('leave out the video ones where video isn’t shown in the window (macOS, Linux)', () => {
    expect(shortcutsFor(true)).toBe(SHORTCUTS)
    const without = shortcutsFor(false)
    expect(without.some((s) => s.group === 'Video' || s.keys === 'Ctrl+Shift+V')).toBe(false)
    expect(without.map((s) => s.keys)).toContain('Space')
  })
  it('can be given other keys, one shortcut to a key', () => {
    let { own, lost } = rebind({}, 'Ctrl+L', 'Ctrl+D')
    expect([shortcutFor('Ctrl+D', own), shortcutFor('Ctrl+L', own), keysOf('Ctrl+L', own), lost]).toEqual(['Ctrl+L', '', 'Ctrl+D', null])
    // Next song takes Shuffle's keys: Shuffle has none until it's given some
    ;({ own, lost } = rebind(own, 'Ctrl+Right', 'Ctrl+S'))
    expect(lost?.keys).toBe('Ctrl+S')
    expect([shortcutFor('Ctrl+S', own), keysOf('Ctrl+S', own), shortcutFor('Ctrl+Right', own)]).toEqual(['Ctrl+Right', '', ''])
    // the original keys again: nothing is kept
    expect(rebind({ 'Ctrl+L': 'Ctrl+D' }, 'Ctrl+L', 'Ctrl+L').own).toEqual({})
    // Esc and paste stay what they are
    expect(rebind({}, 'Ctrl+L', 'Ctrl+V')).toMatchObject({ own: {}, lost: { keys: 'Ctrl+V' } })
  })
  it('take keys that aren’t needed to get around', () => {
    expect(['Ctrl+D', 'F5', 'Shift+F5', 'P', 'Alt+Left', 'Ctrl+Shift+Up'].filter(bindable)).toHaveLength(6)
    expect(['Ctrl+Control', 'Shift+Shift', 'Esc', 'Enter', 'Up', 'Tab', 'Shift+Tab', 'Delete'].filter(bindable)).toEqual([])
  })
  it('read naturally on each OS', () => {
    expect(display('Ctrl+Shift+L')).toBe('Ctrl+Shift+L')
    expect(display('Shift+Right')).toBe('Shift+→')
    expect(display('Ctrl+Shift+L', true)).toBe('⌘⇧L')
  })
})

/** The key press a table entry stands for. */
function parse(keys: string) {
  const parts = keys.split('+')
  const key = parts.at(-1) === '' ? '+' : parts.pop()!
  const names: Record<string, string> = { Space: ' ', Up: 'ArrowUp', Down: 'ArrowDown', Left: 'ArrowLeft', Right: 'ArrowRight', Esc: 'Escape' }
  return k(names[key] ?? (key.length === 1 ? key.toLowerCase() : key), { ctrlKey: parts.includes('Ctrl'), shiftKey: parts.includes('Shift'), altKey: parts.includes('Alt') })
}
