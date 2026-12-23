<script lang="ts">
  import { tx } from '../lib/i18n.svelte'
  // "Add to Playlist…": pick one by typing its name, or start a new one with these songs.
  import Picker, { type Choice } from './Picker.svelte'
  import { addTo, newPlaylistOf } from '../lib/entries.svelte'
  import { best, words } from '../lib/find'
  import { plural } from '../lib/format'
  import { createPlaylist, entryOf, lib, type Track } from '../lib/library.svelte'

  let { songs, onclose }: { songs: { tracks: Track[]; name: string }; onclose: () => void } = $props()
  let query = $state('')

  const entries = $derived(songs.tracks.map(entryOf).filter((e) => e !== null))
  const lists = $derived(lib.playlists.filter((p) => !p.rules))
  const groups = $derived.by(() => {
    const q = words(query)
    const found = q.length ? best(q, lists, (p) => [p.name, p.folder], 50) : lists
    const name = query.trim() || songs.name
    const fresh: Choice = {
      id: 'new', label: tx('New playlist “{0}”', name), icon: 'Plus',
      // Shift: made without leaving the page you're on
      run: (also) => (also ? createPlaylist(name, null, entries, songs.tracks) : newPlaylistOf(name, songs.tracks)),
    }
    const has = (items: (number | string)[]) => entries.every((e) => items.includes(e))
    const mine = found.map((p): Choice => ({
      id: String(p.id), label: p.name, icon: has(p.items) ? 'CheckCircle' : 'Playlist',
      sub: [p.folder, plural(p.items.length, 'song'), has(p.items) && (entries.length > 1 ? tx('has them already') : tx('has it already'))].filter(Boolean).join(' · '),
      run: () => addTo(p, songs.tracks),
    }))
    // typing a name nothing has means a new one
    return [{ title: tx('Playlists'), items: mine }, { title: tx('New'), items: [fresh] }]
  })
</script>

<Picker label={tx('Add {0} to a playlist', songs.tracks.length > 1 ? plural(songs.tracks.length, 'song') : `“${songs.tracks[0].title}”`)} placeholder={tx('Find a playlist, or name a new one')} bind:query {groups} {onclose} hint={tx('Enter adds to it.')} />
