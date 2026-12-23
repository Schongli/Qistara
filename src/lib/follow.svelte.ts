// Artists you follow on YT Music, kept on this computer (no account needed), and their new albums and singles. Once a
// day each artist's page is read again, one at a time; the shelf is on Home and in YT Music.
import { tx } from './i18n.svelte'
import { invoke } from '@tauri-apps/api/core'
import { compare, merge, releasesOn, type Followed, type Release } from './follow'
import { kvLoad, kvSet } from './persist'
import { toast } from './nav.svelte'
import { hl, type Item, type Page } from './ytmusic.svelte'

const DAY = 86_400_000

export const follow = $state({ artists: [] as Followed[], releases: [] as Release[], loaded: false })
Promise.all([kvLoad<Followed[]>('ytFollow'), kvLoad<Release[]>('ytReleases'), kvLoad<number>('ytFollowChecked')]).then(([artists, releases, checked]) => {
  follow.artists = artists ?? []
  follow.releases = releases ?? []
  follow.loaded = true
  // some time after the start, when songs aren't waiting for the connection
  if (Date.now() - (checked ?? 0) > DAY) setTimeout(check, 30_000)
}, (e) => console.warn('followed artists:', e))

const save = () => {
  kvSet('ytFollow', $state.snapshot(follow.artists))
  kvSet('ytReleases', $state.snapshot(follow.releases))
}

export const follows = (id: string) => follow.artists.some((a) => a.id === id)

export function toggleFollow(id: string, p: Pick<Page, 'title' | 'thumb' | 'shelves'>) {
  if (!follow.loaded) return
  const before = { artists: follow.artists, releases: follow.releases }
  if (follows(id)) {
    follow.artists = follow.artists.filter((a) => a.id !== id)
    follow.releases = follow.releases.filter((r) => r.from !== id)
    toast(tx('You no longer follow {0}.', p.title), { label: tx('Undo'), run: () => (Object.assign(follow, before), save()) })
  } else {
    follow.artists = [...follow.artists, { id, name: p.title, thumb: p.thumb, known: releasesOn(p as Page).map((i) => i.id) }]
    toast(tx('Following {0}. New albums and singles show up on Home.', p.title))
  }
  save()
}

let checking = false
/** Reads every followed artist's page again and puts what's new on the shelf. */
async function check() {
  if (checking || !follow.artists.length) return
  checking = true
  const fresh: Release[] = []
  let failed = 0
  for (const { id } of [...follow.artists]) {
    const p = await invoke<Page>('ytm_artist', { id, hl: hl() }).catch((e) => (console.warn('new releases:', e), null))
    // no connection: it's tried again at the next start
    if (!p && ++failed >= 3) break
    const a = follow.artists.find((x) => x.id === id)
    if (p && a) {
      const r = compare($state.snapshot(a) as Followed, p, Date.now())
      follow.artists = follow.artists.map((x) => (x.id === id ? r.artist : x))
      fresh.push(...r.fresh)
    }
    await new Promise((r) => setTimeout(r, 1500))
  }
  checking = false
  follow.releases = merge($state.snapshot(follow.releases) as Release[], fresh, Date.now())
  save()
  if (failed < 3) kvSet('ytFollowChecked', Date.now())
  if (fresh.length) toast(fresh.length === 1 ? tx('New from {0}: {1}', fresh[0].item.artists[0]?.name, fresh[0].item.title) : tx('{0} new releases from artists you follow.', fresh.length))
}

export const newReleases = (): Item[] => follow.releases.map(({ item }) => ({ ...item, subtitle: [item.artists[0]?.name, item.subtitle].filter(Boolean).join(' · ') }))
/** The followed artists as cards. */
export const followed = (): Item[] =>
  follow.artists.map((a) => ({ kind: 'artist', id: a.id, title: a.name, subtitle: tx('Artist'), artists: [], album: null, duration: null, thumb: a.thumb }))
