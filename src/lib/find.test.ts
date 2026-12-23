import { describe, expect, it } from 'vitest'
import { best, words } from './find'

const songs = [
  { title: 'Someone Like You', artist: 'Adele' }, { title: 'Hello', artist: 'Adele' }, { title: 'Hello, Goodbye', artist: 'The Beatles' },
  { title: 'Othello', artist: 'Quartet' }, { title: 'Déjà Vu', artist: 'Beyoncé' }, { title: 'アンダーキッズ', artist: 'TUYU' },
]
const find = (q: string) => best(words(q), songs, (s) => [s.title, s.artist], 10).map((s) => s.title)

describe('finding songs', () => {
  it('needs every word, in any field and order', () => {
    expect(find('adele hello')).toEqual(['Hello'])
    expect(find('hello beatles')).toEqual(['Hello, Goodbye'])
    expect(find('hello zeppelin')).toEqual([])
    expect(find('  ')).toEqual([])
  })
  it('puts the closest name first', () => {
    expect(find('hello')).toEqual(['Hello', 'Hello, Goodbye', 'Othello'])
    expect(find('you')).toEqual(['Someone Like You'])
  })
  it('looks past case, accents and width', () => {
    expect(find('deja beyonce')).toEqual(['Déjà Vu'])
    expect(find('ｱﾝﾀﾞｰ')).toEqual(['アンダーキッズ'])
  })
})
