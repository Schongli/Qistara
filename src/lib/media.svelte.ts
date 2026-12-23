// Keeps the Windows media overlay in sync and routes media keys back to the queue.
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { untrack } from 'svelte'
import { mpv, onMpvEvent, playing, seek, togglePause } from './player.svelte'
import { queue } from './queue.svelte'

const publish = () => invoke('media_state', { playing: playing() && !!queue.current, position: mpv.time })

$effect.root(() => {
  $effect(() => {
    const t = queue.current
    // a streaming song's cover (a YT Music URL or a cached one) is fetched for the overlay in media_keys.rs
    if (t) invoke('media_track', { track: { path: t.path, title: t.title, artist: t.artist, album: t.album, duration: t.duration, art: t.art ?? null } })
  })
  // on play/pause only; seeks publish below. Never per tick.
  $effect(() => {
    playing()
    untrack(publish)
  })
})
onMpvEvent((e) => e.event === 'playback-restart' && publish())

listen<string>('media-key', ({ payload }) => {
  if (!queue.current) return
  if (payload === 'toggle') togglePause()
  else if (payload === 'play') !playing() && togglePause()
  else if (payload === 'pause' || payload === 'stop') playing() && togglePause()
  else if (payload === 'next') queue.next()
  else if (payload === 'previous') queue.prev()
})
listen<number>('media-seek', ({ payload }) => seek(payload))
