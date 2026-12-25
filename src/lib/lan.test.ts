import { expect, it } from 'vitest'
import { isLan } from './lan'
import { isMusicLink } from './links.svelte'

it('tells your own network from the internet', () => {
  for (const a of ['http://localhost:4533', 'http://127.0.0.1', 'http://192.168.1.5:4533', 'http://10.0.0.2', 'http://172.20.1.1', 'http://100.101.1.2:8096', 'http://nas:4533', 'http://musik.local', 'http://[::1]:80', 'http://[fd00::1]:4533']) expect(isLan(a), a).toBe(true)
  for (const a of ['http://music.example.com', 'http://8.8.8.8', 'http://172.32.0.1', 'http://100.1.1.1', 'http://[2001:db8::1]', 'nonsense', 'http://fcbarcelona.com']) expect(isLan(a), a).toBe(false)
})

it('knows a playlist link from other services', () => {
  for (const l of ['https://open.spotify.com/playlist/37i9dQZF1DXcBWIGoYBM5M?si=1', 'https://open.spotify.com/intl-id/album/4aawyAB9vmqN3uQ7FjRGTy', 'spotify:playlist:37i9dQZF1DXcBWIGoYBM5M', ' https://music.apple.com/id/playlist/x/pl.abc ', 'https://tidal.com/browse/playlist/36ea71a8', 'https://www.deezer.com/en/playlist/908622995']) expect(isMusicLink(l), l).toBe(true)
  for (const l of ['https://open.spotify.com/track/abc', 'https://evil.example/open.spotify.com/playlist/x', 'https://music.youtube.com/playlist?list=PL1', 'night', 'https://deezer.com/en/playlist/1 and more']) expect(isMusicLink(l), l).toBe(false)
})
