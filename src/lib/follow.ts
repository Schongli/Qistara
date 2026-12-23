// New music from the artists you follow on YT Music: which of an artist's albums and singles weren't there before.
import type { Item, Page } from './ytmusic.svelte'

/** `known`: the albums and singles that were on the artist's page when it was last read. */
export interface Followed { id: string; name: string; thumb: string | null; known: string[] }
/** An album or single found on a followed artist's page, and when (ms). */
export interface Release { item: Item; from: string; at: number }

const KEEP = 60
const MONTHS = 90 * 86_400_000

export const releasesOn = (p: Page): Item[] => p.shelves.flatMap((s) => s.items).filter((i) => i.kind === 'album')

/** What a freshly read page changes: the artist with everything on it known, and the releases that are new. */
export function compare(a: Followed, p: Page, now: number): { artist: Followed; fresh: Release[] } {
  const items = releasesOn(p)
  const known = new Set(a.known)
  const fresh = items.filter((i, n) => !known.has(i.id) && items.findIndex((x) => x.id === i.id) === n)
  return {
    // YouTube shows ten or so of each kind: what has left the page stays known, or it would come back as new
    artist: { ...a, name: p.title || a.name, thumb: p.thumb ?? a.thumb, known: [...new Set([...items.map((i) => i.id), ...a.known])].slice(0, 300) },
    // an artist none of whose releases are known is one whose page changed: nothing there is news
    fresh: a.known.length ? fresh.map((item) => ({ item: { ...item, artists: item.artists.length ? item.artists : [{ name: a.name, id: a.id }] }, from: a.id, at: now })) : [],
  }
}

/** The New Releases shelf: the newest finds first, each album once, for three months. */
export const merge = (was: Release[], fresh: Release[], now: number): Release[] =>
  [...fresh, ...was].filter((r, i, all) => now - r.at < MONTHS && all.findIndex((x) => x.item.id === r.item.id) === i).slice(0, KEEP)
