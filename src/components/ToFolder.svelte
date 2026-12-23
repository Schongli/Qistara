<script lang="ts">
  import { tx } from '../lib/i18n.svelte'
  // "Move to Folder…": one of the sidebar's folders, or a new one. A folder is there as long as something is in it.
  import Picker, { type Choice } from './Picker.svelte'
  import { best, words } from '../lib/find'
  import { lib } from '../lib/library.svelte'
  import { toFolder } from '../lib/menu.svelte'

  let { id, onclose }: { id: number; onclose: () => void } = $props()
  let query = $state('')
  const p = $derived(lib.playlists.find((x) => x.id === id))
  const groups = $derived.by(() => {
    const q = words(query)
    const names = [...new Set(lib.playlists.map((x) => x.folder))].filter((f) => f && f !== p?.folder).map((name) => ({ name }))
    const name = query.trim()
    const items = (q.length ? best(q, names, (f) => [f.name], 20) : names).map((f): Choice => ({ id: f.name, label: f.name, icon: 'FolderSimple', run: () => toFolder(id, f.name) }))
    if (name && !names.some((f) => f.name === name)) items.push({ id: 'new', label: tx('New folder “{0}”', name), icon: 'FolderSimplePlus', run: () => toFolder(id, name) })
    if (p?.folder && !q.length) items.push({ id: 'out', label: tx('Out of “{0}”', p.folder), icon: 'X', run: () => toFolder(id, '') })
    return [{ title: tx('Folders'), items }]
  })
</script>

<Picker label={tx('Move “{0}” to a folder', p?.name)} placeholder={tx('Find a folder, or name a new one')} bind:query {groups} {onclose} hint={tx('Playlists can also be dragged in the sidebar.')} />
