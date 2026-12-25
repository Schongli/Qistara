# How Qistara is built

Qistara is a [Tauri 2](https://tauri.app) app. The interface is [Svelte 5](https://svelte.dev) in the system webview (WebView2 on Windows,
WKWebView on macOS, WebKitGTK on Linux).
Playback is [libmpv](https://mpv.io), and everything that touches files, the network or secrets is Rust.

```
┌──────────────────────────── Qistara window ────────────────────────────┐
│  Svelte 5 page (src/)                                                   │
│   views/  components/  lib/*.svelte.ts (state)  lib/*.ts (pure logic)   │
│        │ invoke('command')                    │ cmd / set (mpv)          │
├────────┼──────────────────────────────────────┼──────────────────────────┤
│  Rust (src-tauri/src/)                        ▼                          │
│   lib.rs: commands, setup, migration     mpv.rs: allowlist ──► libmpv ──► WASAPI / CoreAudio / ALSA ──► DAC
│   db.rs  scan.rs  tags.rs  lyrics*.rs  ytdlp.rs  ytmusic.rs  session.rs  │
│   discord.rs  update.rs  providers  keys.rs                              │
└─────────────────────────────────────────────────────────────────────────┘
```

## Layout

| Path | What lives there |
|---|---|
| `src/views/` | One Svelte component per page (Albums, Settings, Equalizer, …) |
| `src/components/` | Shared pieces: player bar, Now Playing, lyrics, tag editor, icons |
| `src/lib/*.svelte.ts` | App state as Svelte runes: queue, player, settings, navigation, lyrics |
| `src/lib/*.ts` | Pure logic with Vitest tests next to it (`*.test.ts`): parsers, the bit-perfect verdict, EQ maths, smart playlists |
| `src-tauri/src/` | Rust commands, one module per concern |
| `scripts/` | Test media generator and the icon generator |

## Rust modules

| Module | Job |
|---|---|
| `lib.rs` | Tauri setup, the command list, data-folder migration, the `UA` constant used by every HTTP request |
| `db.rs` | SQLite library (`library.db`): tracks, playlists, stats and the `kv` table for app state |
| `scan.rs` | Folder scan and file watching |
| `tags.rs` | Tag reading and safe tag writes ([lofty](https://github.com/Serial-ATA/lofty-rs)) |
| `mpv.rs` | The only way the page reaches mpv: an allowlist of commands, properties and values |
| `lyrics.rs`, `lyrics_online.rs` | Local lyrics, online sources (LRCLIB, NetEase, Kugou) and their cache |
| `japanese.rs` | Offline Japanese word analysis ([Lindera](https://github.com/lindera/lindera)); the IPADIC dictionary is an optional download, md5-checked and built on the PC |
| `translate.rs`, `quran.rs` | Lyrics translation (Google, paced) and Qur'an text, through fixed endpoints |
| `translate_local.rs` | Language packs for translating on this PC: Mozilla's registry and models, SHA-256-checked; the page's `mt.worker.ts` runs them (Bergamot WebAssembly) |
| `ytdlp.rs` | yt-dlp, ffmpeg and Deno install (checksum-verified), the JavaScript runtime check, downloads with fixed Video/Audio choices, per-run cookie copies |
| `ytstream.rs` | The streaming engine: YouTube's sound, picture, chapters and captions from guest clients, served to mpv on `127.0.0.1` (see Playback) |
| `ytweb.rs` | YouTube's search and public playlists (InnerTube `WEB`), so the YouTube view doesn't start yt-dlp for them |
| `ytmusic.rs` | YT Music as a guest (InnerTube `WEB_REMIX`): Home, search, albums, artists, playlists, radio; ids validated, thumbnails only from Google's image hosts |
| `session.rs` | Listen together: the host's server and the guest's loopback proxy (see below) |
| `discord.rs` | Discord Rich Presence over Discord's local IPC (named pipe / Unix socket), never the network |
| `update.rs` | Signed updates from GitHub releases (tauri-plugin-updater), check and install only |
| `servers.rs`, `subsonic.rs`, `jellyfin.rs` | Your music servers: the list of them, what a server is, signing in, and one shape of page, song and card for both kinds |
| `server_files.rs` | Songs of a server saved as files: a job in Downloads beside yt-dlp's |
| `stems.rs`, `sound.rs` | A song taken apart into vocals, drums, bass and the rest (see Playback); any song file as plain samples |
| `links.rs` | Playlists and albums behind a shared link, read from Spotify's, Apple Music's, Tidal's and Deezer's public pages |
| `sponsor.rs` | The parts of a music video that aren't music (SponsorBlock), asked for by hash prefix |
| `spotify.rs`, `apple.rs`, `tidal.rs` | Importing all of an account's playlists |
| `lastfm.rs`, `listenbrainz.rs` | Scrobbling, with what couldn't be sent waiting its turn |
| `keys.rs` | Secrets in the OS store: Windows Credential Manager, the macOS Keychain, Secret Service on Linux |
| `media_keys.rs` | Media keys and the system media controls (SMTC, MPNowPlayingInfo, MPRIS) |

## Playback

- **Where libmpv comes from.** The mpv plugin loads libmpv-wrapper, a small C library, which then loads libmpv
  itself. Windows ships both beside the exe. On macOS and Linux the wrapper is one pinned release
  (`scripts/setup-libmpv.sh`), and libmpv is the system's: Homebrew's on macOS, reached through a stub
  `libmpv.dylib` beside the wrapper, and the distribution's `libmpv.so.2` on Linux (the .deb depends on it). When
  libmpv can't be loaded, `mpv.rs` says why and the page shows how to install it (`PlaybackSetup.svelte`).
- **The queue lives in TypeScript** (`queue.svelte.ts`). mpv's own playlist only ever holds the current and the next
  file, which gives gapless playback without mpv owning the order.
- **State flows one way.** The page sets mpv properties through `mpv.rs` and reads state only from observed
  properties (`player.svelte.ts`). It never polls with `getProperty`.
- **Bit-perfect** is the default (`BIT_PERFECT` in `player.svelte.ts`): exclusive output, no resampling, no filters,
  volume sent to the device (`ao-volume`). Exclusive means WASAPI exclusive on Windows, CoreAudio hog mode on macOS
  (`coreaudio_exclusive`) and an ALSA `hw:`, `iec958:` or `hdmi:` device on Linux. `src/lib/signal.ts` compares what
  the decoder produced with what the output receives, and is the one place that decides whether playback is
  bit-perfect.
- **The EQ** is a chain of labelled FFmpeg biquad filters (`eq.ts`). Moving a band retunes its filter with
  `af-command`, so playback doesn't restart.
- **A song in parts.** `stems.rs` runs HTDemucs in Rust ([RTen](https://github.com/robertknight/rten)): the sound goes in
  pieces of 7.8 seconds that overlap by a quarter, and each comes back as a spectrum and a waveform per part. How the
  network computes is `src-tauri/models/htdemucs.onnx.gz` (200 KB, no weights), made by `scripts/export-htdemucs.py`; what it
  learned is fetched from its author once and checked by its SHA-256. The result is one FLAC of eight channels in `stems/`, and
  it's identical to PyTorch's to 77 dB or better.
  The Mixer (`mixer.svelte.ts`) adds that file to the playing song as a second sound track (`audio-add`), behind one filter
  that adds the parts up (`mix.ts` `MIX`), set only for this file (`file-local-options/af`): the queue, lyrics, position and
  plays stay the song's, and the next song starts without it. Levels change live through `af-command`; mpv answers that with
  an error, because the last filter in the graph doesn't know the command, after the mixer has taken it. The EQ comes after it in
  the same chain, so `eq.svelte.ts` sets both. Off means the song's own track again, untouched.
- **Video in the window** is drawn by mpv under the transparent page, through the window's handle. That works on
  Windows only: on macOS and Linux (`SHOWS_VIDEO` in `os.ts`) mpv starts with `vid=no`, video files play their
  sound, and the video features are hidden.
- **YouTube** keeps `ytdl://<watch url>` as a track's path. `loadTrack` asks the engine (`ytstream_url`) for a loopback
  address instead: `/yt/<id>` is the sound, `/ytv/<id>` the picture, `/ytc/<id>` the chapters and `/yts/<id>/<n>` a
  caption track. For a picture, `mpv.rs` (`with_parts`) adds the sound and the chapters to the same `loadfile`, so mpv
  plays them as one file. The engine asks its guest clients in order, sets one aside once it's refused twice, then falls
  back to yt-dlp; live streams and what the engine can't open go through mpv's ytdl hook. The next two songs are looked up
  and their first megabyte fetched only after mpv says the current song has started (`playback-restart`).
- **When a stream ends early** (`streamend.ts` decides) the song opens again where it stopped. One that can't play is
  skipped, and three in a row stop the queue.
- **Video with music.** A music video over a local song is a picture-only track added with `video-add` (`musicvideo.svelte.ts`); the song stays the main file,
  so the bit-perfect path, stats and lyrics are unchanged, and `audio-delay` keeps the two in step.
- **Remote tracks** (YT Music, YouTube, your servers, radio, a session) have negative ids that are new every run, so what
  is kept of one goes by its path. YouTube's songs (`ytdl://` page) and your servers' (`server://<server>/<song>`) are
  kept: in playlists and the play history (`user.rs`, tables `streams`, `stream_plays`, `playlist_items.stream`) and with
  the saved queue, always as title, artist, cover and path. Neither path holds a sign-in: `server_stream` signs a server
  song's address each time it plays. Radio and session streams aren't kept. On the page a
  playlist's entry is a number (a library id) or a string (that path); `entries.svelte.ts` turns either into a track.
- **Sound Check** for a YouTube song: a stream has no ReplayGain tags, so once it's open `mpv_level` sets
  `replaygain-fallback` from the loudness YouTube's reply gave (`Engine::level`).
- **yt-dlp** needs a JavaScript runtime for YouTube: Deno from Downloads, or Node.js 20+.

## The page

- **Rows of songs** behave the same in every list through `songRow` in a `songGrid` (`rows.svelte.ts`): picking, playing, the
  menu, dragging and Delete, one Tab stop, and the grid roles a screen reader needs. `select.ts` has the logic.
- **Headers.** Albums, artists and playlists, wherever they come from, share `PageHead`: the cover in its own light (`Field`),
  the name, and what can be done. It tells the bar (`TopBar`) its name once it has scrolled away. Home's `Beam` is a
  `Slider` drawn as a ruler.
- **Your servers** (`servers.svelte.ts`) turn what `server_call` answers into the same `Item` cards and `Track`s YT Music uses,
  so `RemoteGrid`, `TrackTable` and the menus work for both. Covers are asked for as they come on screen.
- **Dragging** is done with the pointer (`dnd.svelte.ts`): Tauri replaces the web's own drag and drop on Windows to receive
  files dropped on the window, so HTML drag events never fire there.
- **Language:** the English text is the key. `tx('…')` (`i18n.svelte.ts`) looks it up in `id.ts`; `id.test.ts` fails when a text
  has no translation or a translation has no text. What Rust commands fail with is a sentence in English too: `why(e)`
  (`why.ts`) says it in the interface's language, and the test checks that Rust still says it that way.
- **Shortcuts:** `shortcuts.ts` is the table, `keys.svelte.ts` what each does. Quick Search lists the same ones.

## Beyond the window

`desktop.rs`: a second start hands its files and `qistara://` invites to the first (`tauri-plugin-single-instance`; macOS sends
them as events) and the page fetches them with `opened`. An invite is only filled in, never joined by itself. With the tray icon on,
closing the window hides it. The libmpv plugin ends playback on every close request, so `Player` wraps it and keeps that one
from it.

## Listen together

`session.rs`, plain `std::net` threads with `ring` for the crypto:

- **Invite** `qistara://session/<host>:<port>#<secret>`. Both sides send a nonce; keys for each direction come from
  HKDF-SHA256 over the secret and both nonces. Every frame is AES-256-GCM with a counter nonce, at most 1 MiB; any
  failure closes the connection.
- **The host shares track ids, never paths.** Rust looks each id up (`db::path_of`) and serves the file in ranges over
  the encrypted data connection. YouTube ids and radio URLs pass through; songs of a music server are refused, because
  their addresses carry the account's token. Removing a guest bans their address and changes the secret.
- **The guest plays from a loopback proxy** (`127.0.0.1`, Range requests, Host checked). mpv's ytdl hook skips
  `127.0.0.1`. The queue follows the host (`queue.follow`), drift over a second is corrected (`session.ts`), and
  the guest's own seek and pause are locked while following.

## Data

- The app data folder (`%LOCALAPPDATA%\com.qistara.app` on Windows) has `library.db`, which holds the library and, in its `kv` table, every piece of app state
  (settings, EQ, queue, radio). The page reaches it through `src/lib/persist.ts`, never through `localStorage`, which
  WebView2 can lose when the process is killed. State is loaded before it is saved, and a failed load stops saving.
  The playing position is a key of its own (`queuePos`), so the queue isn't written again every few seconds.
- **Backup** (`backup.rs`) is the database in one file (`VACUUM INTO`). A restore is checked, copied beside `library.db`, and
  put in its place at the next start, before anything opens it.
- `stems/` has the songs taken apart (named by a hash of the song's path; the list is `stems` in `kv`) and the model.
- Artwork, lyrics found online and video resume points sit in folders next to it. `bin/` holds yt-dlp, ffmpeg and
  Deno, and `dict/ipadic/` the optional Japanese dictionary.
- **Streaming is kept apart** in `streaming/`: covers from your server and YT Music (`art/`, shown as `stream:` names),
  lyrics for remote tracks (`lyrics/`), per-run cookie copies (`session/`) and download scratch space (`tmp/`).
  Settings › General › Storage clears it without touching the library.
- Secrets (Last.fm keys, your servers' passwords and tokens, the services' tokens) are in the OS secret store, read only by
  Rust. The list of servers (address, user name, the name you gave it) is in `kv`.

## Rules that keep it safe

- **Fixed endpoints.** Every network call goes to a fixed URL (or to the music server you signed in to), with inputs capped
  and ids validated before they reach a URL. Requests identify themselves only as `Qistara/<version>`.
- **Only what's needed leaves the PC.** Lyrics sources get title, artist, album and length. Translation gets the lyric
  lines. Learn mode gets the one word you tap.
- **Spotify, Apple Music and Tidal are import-only.** Their DRM streams are never played, recorded or downloaded.
- **yt-dlp** runs with fixed choices, `--ignore-config` and `--` before URLs, and only for http(s) links (mpv's hook
  gets `ignore-config` too). It, ffmpeg and Deno are installed only from their GitHub releases and must match the
  release's SHA-256 list. A YouTube sign-in's cookies reach yt-dlp only as a per-run copy that's deleted afterwards.
- **Discord** gets title, artist, album, times and an https cover, never a path, and only while it's switched on.
- **Updates** install only with a valid signature from the release key, bound to the version announced.
- **Tag writes** go to a copy: copy, write, read back, then replace with an atomic rename.
- **SQL** takes column names only from fixed enums, and always binds values.
- **The page can't drive mpv freely.** `mpv.rs` allowlists each command, property and value. Options that hold a
  path are set in Rust.
- **Strict CSP.** The page loads no remote code.

## Renames

Qistara was Sonora (0.1), then Confluence Player (0.2). On first start, `lib.rs` copies the newest old data folder
(`OLD_DATA`, newest first) once, and never deletes it. `keys.rs` carries the old Credential Manager entries over.
