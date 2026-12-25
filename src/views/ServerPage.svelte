<script lang="ts">
  import { tx } from '../lib/i18n.svelte'
  import { why } from '../lib/why'
  // An album, artist or playlist on one of your servers.
  import Icon from '../components/Icon.svelte'
  import PageHead from '../components/PageHead.svelte'
  import RemoteGrid from '../components/RemoteGrid.svelte'
  import Skeleton from '../components/Skeleton.svelte'
  import TrackTable from '../components/TrackTable.svelte'
  import { plural, quality, totalTime } from '../lib/format'
  import { openMenu, serverMenu, shuffle } from '../lib/menu.svelte'
  import { toast } from '../lib/nav.svelte'
  import { queue } from '../lib/queue.svelte'
  import { ask, cardTracks, openPage, type Page } from '../lib/servers.svelte'
  import type { Item } from '../lib/ytmusic.svelte'

  let { server, kind, id }: { server: string; kind: 'album' | 'artist' | 'playlist'; id: string } = $props()
  let p = $state.raw<Page | null>(null)
  let err = $state('')
  function load() {
    p = null
    err = ''
    ask(server, { call: kind, id }).then((r) => (p = r), (e) => (err = why(e)))
  }
  $effect(load)

  const a = $derived(p?.about)
  const tracks = $derived(p?.tracks ?? [])
  const best = $derived(tracks.length ? quality(tracks.reduce((b, t) => ((t.sampleRate ?? 0) > (b.sampleRate ?? 0) ? t : b))).badge : null)
  const all = (then: (t: typeof tracks) => unknown) => () => a && cardTracks(server, a).then(then, (e) => toast(why(e)))
  const some = $derived(tracks.length || p?.items.length)
</script>

{#snippet by()}{#each a?.artists ?? [] as r, n (n)}{#if r.id}<button class="link" onclick={() => openPage(server, 'artist', r.id!)}>{r.name}</button>{:else}{r.name}{/if}{/each}{/snippet}

{#if err}
  <p class="err">{err}</p>
  <button class="btn press" onclick={load}>{tx('Try again')}</button>
{:else if !p}
  <div class="wait"><span class="skel"></span></div>
  <Skeleton rows={8} label={tx('Loading…')} />
{:else if a}
  <PageHead
    art={a.thumb ?? tracks[0]?.art ?? null} title={a.title} round={kind === 'artist'} zoom=""
    by={a.artists.length ? by : undefined}
    meta={kind === 'artist' ? [plural(p.items.length, 'album')] : [kind === 'album' && a.subtitle.split(' · ')[1], plural(tracks.length, 'song'), totalTime(tracks.reduce((s, t) => s + t.duration, 0)), best && tx(best)]}
    play={some ? all((t) => queue.play(t)) : null} shuffle={some ? all(shuffle) : null}
  >
    {#snippet actions()}<button class="icon-btn press" aria-label={tx('More for {0}', a.title)} onclick={(e) => openMenu(e, serverMenu(server, a))}><Icon name="DotsThree" size={20} weight="bold" /></button>{/snippet}
  </PageHead>
  {#if tracks.length}<section>{#if kind === 'artist'}<h2 class="t-h2">{tx('Most played songs')}</h2>{/if}<TrackTable {tracks} numbered={kind === 'album'} /></section>{/if}
  {#if p.items.length}
    <section>{#if tracks.length}<h2 class="t-h2">{tx('Albums')}</h2>{/if}<RemoteGrid items={p.items} onopen={(i: Item) => openPage(server, i.kind as 'album', i.id)} onplay={(i) => void cardTracks(server, i).then((t) => queue.play(t), (e) => toast(why(e)))} menu={(i) => serverMenu(server, i)} /></section>
  {/if}
{:else}
  <p class="t-sub">{tx('That isn’t on the server any more.')}</p>
{/if}

<style>
  .wait { margin-bottom: 28px; }
  .wait .skel { display: block; width: 232px; max-width: 24%; aspect-ratio: 1; border-radius: var(--r-art); }
  .link:hover { text-decoration: underline; text-underline-offset: 2px; }
  section { margin-bottom: 30px; }
  h2 { margin: 0 0 12px; }
  .err { margin: 0 0 12px; color: var(--signal-veil); }
</style>
