import { describe, expect, it } from 'vitest'
import { compare, merge, type Followed } from './follow'
import type { Item, Page } from './ytmusic.svelte'

const album = (id: string): Item => ({ kind: 'album', id, title: id, subtitle: '2026', artists: [], album: null, duration: null, thumb: null })
const page = (...ids: string[]): Page => ({ title: 'TUYU', subtitle: '', artists: [], thumb: 't', tracks: [], more: null, shelves: [
  { title: 'Albums', items: ids.map(album) }, { title: 'Fans might also like', items: [{ ...album('UCx'), kind: 'artist' }] },
] })
const artist: Followed = { id: 'UC1', name: 'TUYU', thumb: null, known: ['a', 'b'] }

describe('new releases', () => {
  it('are the albums that weren’t on the page before', () => {
    const { artist: now, fresh } = compare(artist, page('c', 'a', 'c'), 5)
    expect(fresh.map((r) => [r.item.id, r.item.artists[0].name, r.at])).toEqual([['c', 'TUYU', 5]])
    // one that has left the page isn't news when it's back
    expect(now.known).toEqual(['c', 'a', 'b'])
    expect(compare(now, page('b', 'a'), 6).fresh).toEqual([])
  })
  it('are none for an artist nothing is known of yet', () => {
    expect(compare({ ...artist, known: [] }, page('a', 'b'), 5)).toMatchObject({ fresh: [], artist: { known: ['a', 'b'] } })
  })
  it('stay on the shelf for three months, newest first, once each', () => {
    const day = 86_400_000
    const rel = (id: string, at: number) => ({ item: album(id), from: 'UC1', at })
    expect(merge([rel('b', 50 * day), rel('old', 1), rel('c', 40 * day)], [rel('c', 100 * day)], 100 * day).map((r) => r.item.id)).toEqual(['c', 'b'])
  })
})
