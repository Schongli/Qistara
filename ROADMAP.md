# Qistara roadmap

## Phase 1: first build
- [x] M0 Setup: toolchain, Tauri + Svelte scaffold, libmpv
- [x] M1 Engine spike: embedded video under HTML, WASAPI exclusive params match, Mica
- [x] M2 Library: folders, scan + watch, art cache, browse views, search, lossless badges
- [x] M3 Playback: player bar, Up Next, shuffle/repeat, gapless, Now Playing sheet, media keys, devices, shortcuts
- [x] M4 Bit-perfect + Signal Path popover, device volume, Sound Check, passthrough
- [x] M5 Video: subs, tracks, speed, chapters, A-B loop, frame step, screenshot, aspect, resume, info, fullscreen
- [x] M6 Synced lyrics (TTML/LRC/embedded/LRCLIB), word sweep, tap to seek
- [x] M7 Playlists, smart playlists, ratings, Loved, play/skip counts, Your Top
- [x] M8 Tag editor (safe writes), MusicBrainz, Cover Art Archive
- [x] M9 Parametric EQ (curve UI, af-command, presets)
- [x] M10 Last.fm scrobbling, Open URL streams, radio stations
- [x] M11 Review fixes, strict CSP, NSIS installer (lyrics view under CSP and light mode not yet checked by hand)

## Phase 2
- [x] MiniPlayer (Ctrl+Shift+M), Autoplay ∞, sleep timer (minutes or end of song)
- [x] Radio Browser directory search, M3U/M3U8 import + export
- [x] AutoEQ / Equalizer APO preset import (in the EQ), Composers view, duplicate finder
- [x] Lyrics translation (Google Translate, cached), scroll-wheel volume on sliders and video
- [x] Learn mode in lyrics: tap any word for its meaning; Japanese gets furigana, romaji, dictionary forms and
  grammar notes (offline IPADIC via Lindera); saved words → Vocabulary page with line replay and flashcard review
  (not yet checked in the running app)
- [x] Qur'an Learn mode: recitations are recognised by title/album (surah, Juz 'Amma/Tabarak, Hafs or Shu'bah,
  partial selections; "Choose Surah…" to override). Uthmani text with word meanings, transliteration, Kemenag,
  Saheeh and Clear Quran; ayahs synced from the pauses in the recording (quran.com timings for its own Alafasy
  murattal), Fix sync by tapping; words save to Vocabulary
- [ ] Learn mode next: romanization for Korean/Chinese/other scripts, a furigana on/off switch
- [ ] Video thumbnails + Movies/TV grouping, crossfade, CUE-sheet tracks, file organiser

## Phase 3
- [x] Spotify: PKCE sign-in with your own developer app (owner needs Premium), playlist + Liked Songs import
  matched to local files, Connect remote (sign-in and remote not yet tried with a real account)
- [ ] DLNA/UPnP, device sync

## Phase 4: Confluence Player
- [x] Rename from Sonora (name, icon, data folder and Credential Manager migration)
- [x] Streaming-client shell: Home, sidebar groups and Pinned albums, bottom player bar, docked lyrics/Up Next pane,
  back/forward, album header
- [x] Appearance: theme, accent (presets, custom, match artwork), text size, density, font, solid window, sidebar items
- [x] Downloads with yt-dlp (checksum-verified install, presets, playlists, progress, cancel, into the library)
- [x] YouTube: search, links and Liked Music, played through mpv's ytdl hook, guest or cookies sign-in
- [x] Navidrome / Subsonic: browse, search and stream (FLAC as stored)
- [x] Providers page; Apple Music (own MusicKit key) and Tidal (own developer app) playlist import
  (Apple and Tidal not yet tried with real accounts)
- [ ] Offline copies of server songs, Deezer

## Phase 5: Qistara
- [x] Rename from Confluence Player ("Confluence" is a registered name): pivot-Q mark, Obsidian and brass palette,
  signal colours (bit-perfect cyan), data folder and Credential Manager carried over from either old name
- [x] Back and Forward return to the scroll position, the selected artist or composer, Songs sort and Top period
- [x] Downloads remember the folder, format and "add to library" choice (quick downloads use them too)
- [x] Lyrics sources in priority order: local files, Navidrome/Subsonic, LRCLIB, NetEase, Kugou (word-synced KRC),
  with "prefer word-synced"
- [x] Settings tabs and search; theme presets (Catppuccin Frappé, Rosé Pine, Gruvbox Dark, Solarized Dark); corners;
  blur window / blur UI; icon packs (Phosphor, Lucide, Iconoir, Remix, Solar)
  (all of Phase 5 not yet checked by hand in the installed app)

## Phase 6: Qistara 0.4
- [x] CI on Windows, macOS and Linux (vitest, svelte-check, cargo test, clippy, the Windows installer); a release
  workflow with SignPath signing and signed in-app updates
- [x] Bit-perfect on macOS (CoreAudio hog mode) and Linux (ALSA `hw:`), Unix paths, per-OS wording
- [x] YouTube without Node.js (Deno on demand, a clear message when no runtime), per-run cookie copies, Video/Audio
  downloads with quality and sizes
- [x] Japanese dictionary as an optional download; streaming data kept apart in `streaming/` with Storage settings
- [x] Parametric EQ table, graph editing (double-click, Shift+drag Q, Delete), real sample rate
- [x] Virtualised track tables and Up Next; icon packs loaded on demand
- [x] Parser hardening and fuzz tests (LRC/TTML/KRC/M3U, metadata tags never shown as lyrics)
- [x] YT Music as a guest (InnerTube): Home, search, albums, artists, playlists, radio, autoplay
- [x] Listen-together sessions with chat (encrypted, hosted on your PC, your files included)
- [x] Themes: 17 families with Qistara's own names (WibuFest included), adaptive theme from the cover
- [x] Discord Rich Presence
- [x] Qur'an mode in Indonesian
- [x] Layout down to 360 px, touch, a mobile build scaffold (playback on phones still needs a native player)

Checked here: unit and fuzz tests, a session between two instances on one machine, and screenshots of every view
at 1280 and 390 px with mocked data. Not yet checked by hand (needs real hardware, accounts or the network):
- [ ] CoreAudio hog mode on a Mac and ALSA `hw:` on Linux, with a DAC; WASAPI exclusive after this release's changes
- [ ] YT Music against live replies; playing its songs; Start Radio and autoplay
- [ ] Deno and IPADIC downloads; downloads at each quality, with and without ffmpeg
- [ ] A session between two PCs over Wi-Fi and over Tailscale, through the firewall prompt
- [ ] Discord on Windows (named pipe) with a real application id
- [ ] A release through SignPath, and an update from 0.4.0 to the next version
- [ ] Touch on a Windows tablet; a phone build (`tauri android init`)

## Phase 7: Qistara 0.4.1
- [x] Readable select lists in every theme; Arabic and Hebrew titles in their own reading order
- [x] Play, Shuffle, Play Next and Play Later in every right-click menu that stands for songs; playlist menus
- [x] Keyboard shortcuts in one table, a Ctrl+/ sheet, and new keys (shuffle, repeat, volume, seek, love, panes)
- [x] Google Translate no longer "busy": a batch per request, paced, with back-off and retry
- [x] Translate on this PC: Firefox's translator with Mozilla's language packs (offline, switchable)
- [x] YouTube songs with their video; music videos over local songs (the song stays bit-perfect); both in sessions

Not yet checked by hand:
- [ ] A language pack download and an offline translation in the installed app (WebView2, CSP)
- [ ] Watch Video and a music video over a FLAC on Windows; Sync; gapless into the next song
- [ ] Watching together between two PCs

## Phase 8: Qistara 0.5 (macOS and Linux)
- [x] macOS app for Apple Silicon (`.dmg`, macOS 13+), playing through Homebrew's mpv; ad-hoc signed
- [x] Linux `.deb` (Ubuntu 24.04+, Debian 12+) and AppImage, playing through the system's libmpv
- [x] libmpv-wrapper pinned and SHA-256 checked; a card that says how to install mpv when it's missing; a log file
- [x] Releases build, sign, smoke-test and publish all three; beta tags become pre-releases
- [x] Music-first on macOS and Linux: video files play their sound, video features are Windows-only

Checked here: the .deb and AppImage built and installed in an Ubuntu 24.04 container, driven through WebDriver:
library scan, Hi-Res FLAC, ALAC and 24/192 playback in real time, the Signal Path, a video file as sound only, the
missing-libmpv card. macOS: built, signature-checked and started in CI. Not yet checked by hand:
- [ ] The .dmg on a real Mac: Open Anyway, `brew install mpv`, playback, CoreAudio hog mode with a DAC
- [ ] ALSA `hw:` with a DAC on Linux; PipeWire and PulseAudio desktops; Wayland sessions
- [ ] Now Playing / MPRIS media keys, Discord, Keychain and Secret Service sign-ins on macOS and Linux
- [ ] An in-app update on macOS and Linux (first possible from 0.5.0 to the next version)
- [ ] Video inside the window on macOS (needs a Mac to try)

## Phase 9: Qistara 0.6 (fast streaming, YouTube sign-in)
- [x] Streaming engine (`ytstream.rs`): guest InnerTube player request, range probe, loopback server that streams as
  bytes arrive and renews refused addresses, songs fetched ahead (next in queue, hover, first of a page), yt-dlp
  and then mpv's hook as fallbacks; a Test in Settings and timings in the log
- [x] yt-dlp unpacked from its release zip, with a cache in `streaming/`; updates by re-downloading
- [x] Sign-in window (`account.rs`): Google's page in a private window kept on Google/YouTube, cookies encrypted
  with the key in the OS secret store; signed-in YT Music Home and Library; Premium quality through yt-dlp
- [x] Lyrics for YouTube songs (clean titles, LRCLIB search, a YT Music source); adaptive theme and OS media cover
  for streams; betas build Windows too

Checked here: unit tests (the server against a fake YouTube, ffmpeg reading and seeking through it), the Linux app
driven through WebDriver (the engine's address and fallback, the sign-in window opening Google's page and closing
cleanly). This container can't reach YouTube, so these need a real connection:
- [ ] Songs start fast on Windows and macOS through the engine (Settings › Streaming › Test; `Qistara.log`)
- [ ] Signing in through the window on Windows (WebView2), macOS (WKWebView) and Linux (WebKitGTK)
- [ ] Signed-in Home and Library; Liked Music; an age-restricted song; Premium quality with a Premium account

0.6.0 (in beta.2 YouTube refused the engine's two guest clients, so every song waited for yt-dlp):
- [x] Engine on guest clients YouTube answers, setting aside one that's refused; picture, chapters and captions; the next
  songs fetched only once the current one plays; compressed replies over kept connections
- [x] YouTube search and public playlists without yt-dlp (`ytweb.rs`); YT Music Saved, Listen again, suggestions, load more
- [x] YouTube songs kept in the saved queue; undo for Clear and Remove; pasted links; unplayable songs skipped, with why
- [x] Audit: database indexes, sign-in out of server error messages, old ID3v1 tags, Tidal repeats, slow disk reads off
  the window's thread

Checked with a fake YouTube (Rust tests, ffmpeg) and the page in a browser against a stand-in player. YouTube's player
API refuses this container's address, so these wait for a real connection:
- [x] Settings › Playback › Streaming › Test names Qistara's engine, not yt-dlp (Windows: found in 438 ms, sound 67 ms later)
- [ ] A YouTube video in the window on Windows, with chapters and captions; 1440p and 2160p

## Phase 10: Qistara 0.7 (everything in one place)
- [x] Playlists, History, Favorites and stats with files and YouTube songs together; missing songs of an import filled from
  YT Music
- [x] Quick Search (Ctrl+K), several songs at once, dragging that works on Windows, playlist folders, your own shortcuts
- [x] Your Stats; artists to follow and New releases; ListenBrainz; Sound Check for YouTube songs
- [x] Tray and menu bar, one copy at a time, files and invites opened from outside; backup and restore
- [x] The interface in Indonesian; background pictures; floating player bar

Checked with unit tests, the page in a browser against a stand-in player, and the .deb in an Ubuntu container. Not yet by
hand:
- [ ] The tray on Windows and the menu bar on macOS; a clicked invite on Windows and macOS
- [ ] Filling an import from YT Music, new releases, and Sound Check on YouTube songs, against the real YouTube
- [ ] ListenBrainz with a real account
- [ ] Crossfade, CUE sheets: ideas for later

## Phase 11: Qistara 0.7.1 (your servers, and a new look)
- [x] Sign in with a name and password to Navidrome, Subsonic and Jellyfin (Quick Connect too), several at once; their songs in
  playlists, history and the queue, and saved as files
- [x] Playlists from a link (Spotify, Apple Music, Tidal, Deezer) without a developer app; one Accounts page
- [x] Home on the beam, headers in the cover's light, the library as one place with tabs, a sidebar that folds
- [x] Downloads that find their files whatever they're called, and stay listed; SponsorBlock; files dropped on Up Next
- [x] Vocals and instruments apart, on the PC (HTDemucs in Rust), with a live mixer, karaoke over the lyrics and saving as files
- [x] Audit: sessions past the fourth song, screen readers and the keyboard, contrast, errors in Indonesian, scrobbles that
  can't block the rest, crates with known problems

Checked with real Jellyfin 12.4, Navidrome 0.66 (also under a path) and Gonic servers, the services' real pages, the
official yt-dlp build, unit tests, the page in a browser, and the Linux package driven from the first start to a restart.
Not yet by hand:
- [ ] The new look on Windows (Mica) and macOS; the Mixer through WASAPI exclusive
- [ ] Separation on the graphics card: would be several times faster, but needs a second runtime per system
- [ ] Plex, Emby; Spotify's own playback through its official player (needs Premium and a key of yours): ideas for later

Not planned: fake-lossless checker, native DSD/DoP (mpv converts DSD to PCM), playing or downloading DRM streams.
