// Playlists and albums shared as a link from Spotify, Apple Music, Tidal or Deezer (links.rs): read from the service's
// public page, matched to your files, the rest looked up on YT Music, and kept as a playlist of yours.
import { invoke } from '@tauri-apps/api/core'
import type { RemoteTrack } from './spotify'

export interface Shared { id: string; service: string; name: string; by: string; image: string | null; tracks: RemoteTrack[]; cut: boolean }

/** Whether a text looks like one of theirs: links.rs decides what it really reads. */
export const isMusicLink = (s: string) => /^\s*(https?:\/\/(open\.spotify\.com|music\.apple\.com|((www|listen)\.)?tidal\.com|(www\.)?deezer\.com)\/\S*(playlist|album)|spotify:(playlist|album):)\S+\s*$/i.test(s)
export const readLink = (link: string) => invoke<Shared>('link_tracks', { link })
/** kv: a link's id → the playlist made from it, so importing it again updates that one. */
export const LINKS = 'linkImports'
