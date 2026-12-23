import { afterEach, describe, expect, it } from 'vitest'
import { plural, totalTime } from './format'
import { lang, tx } from './i18n.svelte'

afterEach(() => (lang.now = 'en'))

describe('the interface’s language', () => {
  it('fills in the parts, in the order the language wants', () => {
    expect(tx('{0} of {1} found', 3, 5)).toBe('3 of 5 found')
    lang.now = 'id'
    expect(tx('{0} of {1} found', 3, 5)).toBe('3 dari 5 ditemukan')
    // what isn't translated stays English, and a part that isn't there stays as it is
    expect(tx('Not a text of Qistara’s: {0}{1}', 'x')).toBe('Not a text of Qistara’s: x{1}')
    // a song called {0} doesn't fill anything in
    expect(tx('Removed “{0}”.', '{1}')).toBe('“{1}” dihapus.')
  })
  it('counts', () => {
    expect([plural(1, 'song'), plural(2, 'song'), totalTime(3700)]).toEqual(['1 song', '2 songs', '1 hr 2 min'])
    lang.now = 'id'
    expect([plural(1, 'song'), plural(2, 'song'), totalTime(3700)]).toEqual(['1 lagu', '2 lagu', '1 jam 2 mnt'])
  })
})
