# Qistara

Lossless music + media player (formerly Confluence Player, before that Sonora). Tauri 2 (Rust) + Svelte 5 + libmpv. Windows,
macOS (Apple Silicon, Homebrew's mpv) and Linux (.deb, AppImage; system libmpv); phones have a build scaffold only (`docs/mobile.md`).
Phases and status: `ROADMAP.md`.

## Commands
- `npm run tauri dev`: run the app. `src-tauri/lib/` first: Windows `npx tauri-plugin-libmpv-api setup-lib`;
  macOS/Linux `bash scripts/setup-libmpv.sh` (macOS needs `brew install mpv` first)
- `npx vitest run` (TS logic) and `cargo test --lib --manifest-path src-tauri/Cargo.toml` (Rust).
  While `tauri dev` runs, add `--target-dir src-tauri/target-test`: the build step re-copies the libmpv DLL the app holds open.
  A Cargo.toml change rebuilds while the app runs and fails the same way: close the app, then restart `tauri dev`.
- Needs Rust 1.94 (rten): `rustup update` when Cargo asks for it.
- IPADIC isn't embedded: `japanese_install` downloads it at runtime (fixed URL, md5 + size checked) and builds `dict/ipadic/`.
- Releases: tag `vX.Y.Z` → `.github/workflows/release.yml` (Windows + SignPath, macOS, Linux, updater signatures, smoke
  tests); `vX.Y.Z-beta.N` publishes a pre-release, its Windows installer unsigned. Setup in `docs/code-signing.md`.
- `scripts/smoke.sh <app>`: starts a packaged build and passes when its log says "mpv started" (Linux: under `xvfb-run`).
- `bash scripts/make-test-media.sh`: regenerate `test-media/` (FLAC 16/44.1 + 24/96, HEVC10 MKV w/ subs, chapters)
- `npm run tauri build`: this OS's packages, unsigned (NSIS; app + dmg; deb + AppImage). CI packages and smoke-tests
  all three on main and on manual runs.

## Debugging
- Webview `console.*` and unhandled rejections are forwarded into the `tauri dev` output.
- Dev builds write mpv's own log to `%LOCALAPPDATA%\com.qistara.app\mpv.log` (WASAPI format negotiation, filter chain).
- Every build logs to the OS log folder (`<log dir>/Qistara.log`, Settings › Show Log): plugin loading, "mpv started"
  or why not. A libmpv that can't be loaded is reported by `mpv.rs` `libmpv_problem` (the plugin only says "Failed
  to create mpv instance"), which `playbackhelp.ts` turns into install steps.
- Don't call `getProperty` from tauri-plugin-libmpv-api: it crashes libmpv-wrapper. State comes from observed properties.
- Integer mpv properties (sid, aid, chapter, sub-margin-y) must be set as text via `cmd('set', name, String(v))`.
- Tests from Claude's shell run inside an MSIX container: `%LOCALAPPDATA%` writes are redirected, Pictures and Music
  aren't writable (screenshots, the default Downloads folder fail there, not in the installed app).

## Invariants
- libmpv per OS. Windows: setup-lib's DLLs beside the exe. macOS/Linux: `scripts/setup-libmpv.sh` puts one pinned
  libmpv-wrapper release (SHA-256 checked; bump `VERSION` and the hashes together) in `src-tauri/lib/`. The wrapper
  loads libmpv itself, beside it or by name. macOS: a stub `libmpv.dylib` re-exporting Homebrew's
  `opt/mpv/lib/libmpv.2.dylib`, in `Contents/MacOS/lib`. Linux: the .deb puts the wrapper in `/usr/lib/qistara`, found
  through the binary's RUNPATH (`build.rs`); the AppImage in `usr/bin/lib`. Bundled libmpv is not shipped there.
- Video in the window is Windows-only: `SHOWS_VIDEO` (`os.ts`). Off it, mpv starts with `vid=no`, so the plugin skips
  embedding and video files play their sound; Watch Video, music videos, the Video button and video keys are hidden.
  The plugin can't embed on Linux (checked under X11) and it's untried on macOS.
- Bit-perfect mode is the default: `BIT_PERFECT` in `src/lib/player.svelte.ts`. Never set `audio-samplerate`,
  `audio-format`, filters, volume != 100 or speed != 1 while it is on. In this mode volume goes to `ao-volume`.
  `ao` is per OS (`AO` in signal.ts): wasapi, coreaudio (exclusive → `coreaudio_exclusive`, hog mode), alsa.
- `src/lib/signal.ts` is the single source of the bit-perfect verdict; extend it (with tests), don't duplicate it.
  Exclusive = WASAPI exclusive, `coreaudio_exclusive`, or an ALSA `hw:`/`iec958:`/`hdmi:` device.
- OS rules in `mpv.rs` are pure functions of an `Os` value (`check_prop_on`, `device`, `local_on`), so every CI runner
  tests all three. ALSA devices: `ALSA_DEVICE` (signal.ts) and `device()` (mpv.rs) accept the same names; change both, with tests.
- Queue lives in TS; mpv's playlist only ever holds [current, next] (gapless).
- The page reaches mpv only through `src-tauri/src/mpv.rs` (`cmd`/`set` in player.svelte.ts), which allowlists each
  command, property and value: a new one must be added there, with a test. Never grant `libmpv:default` or the plugin's
  command/set_property/init; options holding a path (script-opts, ytdl-raw-options, log/resume/screenshot dirs) are set in Rust.
  The hook's script-opts keep `ytdl_hook-exclude` for `127.0.0.1` (session URLs) and its raw options `ignore-config`.
  loadfile's per-file options are only `start=` and `ytdl-format=` + `VIDEO_FORMAT` (the same constant in mpv.rs and
  player.svelte.ts `loadTrack`, the one way the queue loads files); Rust alone adds the engine's sound and chapters to a
  YouTube picture (`with_parts`). loadfile is sent with mpv 0.38's index argument and again without it for older mpv
  (Debian 12, Ubuntu 24.04). `video-add` only takes a local path or `http://127.0.0.1:<port>` (the engine, a session);
  `sub-add` only the engine's own caption addresses, `audio-add` only `stems/<16 hex digits>.flac`. A music video never replaces the song: the song stays the
  main file (bit-perfect, stats, lyrics) and the video is a picture-only track (`musicvideo.svelte.ts`).
- Separation (`stems.rs`, `sound.rs`; `mixer.svelte.ts`, `mix.ts`): HTDemucs run by RTen. `src-tauri/models/htdemucs.onnx.gz`
  is the network without its weights (`scripts/export-htdemucs.py`). The weights have no clear licence: never bundle them, they
  come from one fixed address, SHA-256 checked, and the page says "personal use". The parts are one eight-channel FLAC, quieter
  by `ROOM` (undone in mix.ts), played as a second sound track behind the one filter `MIX` (same text in mpv.rs and mix.ts,
  tested), set with `file-local-options/af` so the next song starts without it. The EQ is in the same chain: only `eq.svelte.ts`
  sets `af`. mpv answers `af-command stems weights` with an error although it works.
- Tag writes: copy → write → re-read → atomic rename. Never write tags in place.
- SQL: column names from fixed enums, values always bound.
- No personal data in HTTP requests (User-Agent is `UA` in lib.rs / `ua.ts`: `Qistara/<version>`). Lyrics translation sends only the lyric lines;
  Learn-mode lookups send only the one word. Japanese analysis (`japanese.rs`) is offline.
- Music servers (`servers.rs`; `subsonic.rs`, `jellyfin.rs` behind one shape of `Call`/`Page`/`Song`/`Card`): the list is kv
  `servers`, each secret (Subsonic password, Jellyfin token) the OS store's `Qistara Server <id>`. An address is looked at
  (`find`) before anything of yours is sent, https first when no scheme was typed, never past an untrusted certificate. A
  song is `server://<8 hex>/<song id>` everywhere (`parse_path`, `serverSong`), its cover `server:<id>/<cover>`; the signed
  address is made only as it plays (`server_stream`) and never kept, logged or shown (`plain`). Jellyfin gets one device id
  per sign-in and only the `Authorization` header (12 refuses the older ways), `ApiKey=` where mpv fetches.
  Real-server test: `real_servers` (ignored; env vars in it).
- Links (`links.rs`): public playlists read from four fixed hosts by checked id; covers only from `PICTURES` (same hosts in
  the CSP, tested). SponsorBlock (`sponsor.rs`): asked by hash prefix only, off by default (`settings.skipTalk`).
- Services (`spotify.rs`, `tidal.rs`, `apple.rs`): secrets stay in Rust (Credential Manager), commands
  map to fixed endpoints, IDs are validated before they reach a URL, and followed `next` links must stay on the
  service's own API path. Sign-out clears that service's kv import map (`spotifyImports`, `appleImports`,
  `tidalImports`). Apple's loopback page answers only `Host: 127.0.0.1:<port>`. Spotify, Apple Music and Tidal are
  import-only: never play, record or download their DRM streams.
- yt-dlp (`ytdlp.rs`): fixed `Choice`s only, always `BASE` (`--ignore-config --encoding utf-8`: without the encoding the
  frozen build drops what the system's code page lacks, and file names come back wrong; also `-U`/`--version`) and `--` before URLs,
  URLs must be http(s), `--js-runtimes` from `js_runtime()` (bin/ Deno, Node 20+, Deno on PATH; else `NO_JS`).
  It's the unpacked release zip in `bin/ytdlp/` (`unzip_all` refuses unsafe paths; updates re-download it, never
  `-U`), with `--cache-dir streaming/ytdlp-cache` everywhere (mpv's hook too), never `--no-cache-dir`.
  Cookies reach yt-dlp only as a per-run `CookieCopy` in `streaming/session/` (0600, deleted on Drop): yt-dlp writes
  back to it. mpv's hook gets its own copy only while signed in, swept at start and on exit.
  yt-dlp/ffmpeg/Deno are fetched only from their GitHub releases and must match the release's SHA-256 list.
- Streaming data lives in `streaming/` (art as `stream:<name>`, lyrics for `server://`/`ytdl://`/`http`/`session:` keys,
  cookies, tmp), never in the library's `art/`/`lyrics/`; it must stay clearable without touching the library.
- YT Music (`ytmusic.rs`): fixed InnerTube endpoints, no stored visitor id, ids validated (`valid_*`; `LM` only
  when signed in), thumbnails only from `THUMB_HOSTS` (same hosts in the CSP). As a guest: no cookies. Signed in:
  the account's youtube.com cookies and a SAPISIDHASH go to music.youtube.com's InnerTube only (`call_as`).
- YouTube account (`account.rs`): Google's sign-in in the `youtube-sign-in` window: incognito, in no capability
  (remote pages can't reach commands), `on_navigation` limited to https Google/YouTube hosts (`allowed`). Cookies
  are kept only AES-256-GCM-encrypted in `streaming/account.bin` (key in the OS secret store, `Qistara YouTube`;
  the cache clear leaves it), and reach yt-dlp/mpv's hook only as `CookieCopy`/hook copies (`Cookies::Account`,
  `"account"`). The page gets name, handle and picture, never cookies. Sign-out removes file, key and hook copy.
- Sessions (`session.rs`): the host shares track ids, never paths (`db::path_of` + `mpv::local`), and never a
  server's songs (their addresses carry the sign-in). A guest opens a connection per song and seek: `data()` lets go of each. Frames are AES-256-GCM per direction with counter nonces, ≤ 1 MiB; guests ≤ 16, chat
  ≤ 500 chars. Kick bans the address and rekeys. The guest proxy listens on 127.0.0.1 only and checks Host.
- ListenBrainz (`listenbrainz.rs`): one fixed host, the user token (a UUID, checked) in the OS secret store, unsent listens in kv.
- Discord (`discord.rs`): local IPC only; only title, artist, album, times and an https cover, only while the setting
  is on; never a path.
- Updates (`update.rs`): the page gets only `update_check`/`update_install`, never the plugin's commands
  (`updater:default`); the endpoint is fixed in tauri.conf.json and `requireSignedVersion` stays on.
- YouTube tracks keep `ytdl://<watch url>` as their path (their identity everywhere). Songs and videos play from the
  streaming engine (`loadTrack` → `ytstream_url`); live streams, and what the engine couldn't open (`engine.viaHook`),
  play through mpv's ytdl hook (`ytdl_hook-all_formats=no`, bestaudio). Remote tracks (YouTube, server, radio) have
  negative ids, new every run: anything kept of one goes by its path, and only YouTube's and a server's are kept (`keeps`,
  `user.rs` `is_song`: playlists, history; `Kept`: the queue, YT Music › Saved / Listen again), never a stream address. A
  playlist's `items` are ids (files) and those paths: use `entries.svelte.ts`, not `lib.byId`.
- Streaming engine (`ytstream.rs`): guest InnerTube `player` requests from the fixed `CLIENTS` list, carrying only
  the video id and the client's description: no cookies, and YouTube's visitor id stays in memory for the run.
  Only https addresses on `*.googlevideo.com` are fetched (`youtube_media`). Its server listens on 127.0.0.1 and
  answers only `Host: 127.0.0.1:<port>` with `/<run token>/` + `yt/<11-char id>` (sound), `ytv/` (picture), `ytc/`
  (chapters) or `yts/<id>/<n>` (captions). When the guest clients fail it falls back to yt-dlp `-j`
  (`ytdlp::streams`, with the user's sign-in), then the page falls back to the hook. A slow start usually means YouTube
  retired a client: compare `CLIENTS` with yt-dlp's `INNERTUBE_CLIENTS`; the log says why each one was refused.
- Fetch ahead (`warm`) only after mpv's `playback-restart` for the current song: earlier, it slows that song's start.
- YouTube search and public playlists (`ytweb.rs`): fixed InnerTube `WEB` endpoints, no cookies, playlist ids checked
  (`valid_playlist`); yt-dlp stays the fallback and does channels, Liked Music and private playlists.
- HTTP clients ask for gzip (reqwest's feature); one that downloads a file checked by size or hash needs `.no_gzip()`.
- Rename: the data folder was `com.confluenceplayer.app`, before that `com.sonora.player` (`OLD_DATA` in lib.rs, newest
  first); `migrate()` copies the newest once and never deletes it, and `keys.rs` carries "Confluence Player …" and
  "Sonora …" Credential Manager entries over (and forgets all of them on sign-out).
- Translation: Google calls go through `gtx()` (translate.svelte.ts): one at a time, a second apart, a batch per
  request (`alignSegments`), backing off on `google-busy:<s>`; never line-by-line bursts. Offline translation
  (`translate_local.rs`, `mt.worker.ts`): models only from Mozilla's fixed bucket (registry `baseUrl` must match, paths
  checked), the model's SHA-256 checked, files to the worker as raw IPC bytes; CSP adds only `'wasm-unsafe-eval'`.
- Lyrics (`lyrics_online.rs`): each source is a fixed endpoint and gets only title/artist/album/length (a server song's
  id goes only to your own server). Results are cached per (track, source); LRCLIB keeps its old cache key.
- notch handoff (`notch.svelte.ts` → `notch_lyrics`): lyrics go only to `<app data>/notch/now-lyrics.json`, written
  atomically, never over the network or with a path. Its shape (`notch.ts`) is a contract with notch's reader: keep it
  backwards compatible or bump `v`.
- Icons go through `Icon.svelte` (Phosphor names); a new icon needs an entry in `scripts/icon-map.json`, then
  `node scripts/gen-icons.mjs`. Colours with a meaning use the signal tokens in `app.css` (`--signal-pure` = verified
  bit-perfect only); radii use `--r-*` (scaled by Settings › Corners) and blur uses `--blur`.
- App state (settings, EQ, queue, radio) lives in the SQLite `kv` table via `src/lib/persist.ts`, never localStorage
  (WebView2 loses recent localStorage writes when the process is killed). Load before saving. The queue is `queue`, its
  position `queuePos` (every 5 s, so never the whole queue); where long YouTube videos were left is `ytLeft`.
- Closing the window: the libmpv plugin ends mpv on every CloseRequested, so `desktop.rs` `Player` wraps it; the tray
  (Windows, macOS) hides the window instead. Files and `qistara://` invites from outside arrive through `opened`
  (`desktop.svelte.ts`); an invite is only filled in, never joined by itself. Single instance is off in dev builds.
  The `tray-icon` feature comes from the `src-tauri/tray` crate, never `tauri` in Cargo.toml: that breaks the Linux packages.
- Backup (`backup.rs`): `VACUUM INTO`; a restore is checked (no triggers or views, a version we know) and swapped in by
  `apply` before the database opens.
- Database changes are a new entry at the end of `MIGRATIONS` (db.rs); never edit an earlier one. A command that reads
  files or the whole library is `#[tauri::command(async)]`: plain ones run on the window's thread.
- Switching exclusive mode reopens the current file (`queue.reload()`): mpv may not reopen the device on its own.
- Theme tokens use `light-dark()` in `app.css`; Appearance sets `color-scheme`/inline `--accent` (`appearance.svelte.ts`).
  A custom or artwork accent always goes through `readableAccent` (`color.ts`). Lyrics/Qur'an views are white on the
  dark blurred-cover backdrop in both Now Playing and the docked pane (`PanelContent.svelte`).
- Theme palettes (`themes.ts`) carry Qistara's own names (upstream schemes credited in the README) and must pass
  `themes.test.ts` contrast checks, also on `--bar` (90 % its own colour: `BAR`, and app.css) over a white cover;
  `RENAMED` maps old ids. Adaptive theme = `adaptivePalette`, tested over all hues.
- Look: album, artist and playlist pages start with `PageHead` (cover, its light behind it: `Field`, name, one brass Play);
  no small capitals, no label above a heading; brass means "where you are" or "what Play does". Text over a cover's light uses
  the text colour thinned out, not `--text-2`'s grey. Check a new page with axe in both themes.
- Layout: ≤900 px icon rail, ≤600 px drawer + sheet; what's inside a page follows the page's width (`@container`), since the
  side pane takes 340 px of the window; rows play via `activate()` (`touch.ts`), not `ondblclick`.
- Keys live in `shortcuts.ts` (one table: App dispatches it, the Ctrl+/ sheet lists it, the user guide copies it).
  What each does is `KEYS` in `keys.svelte.ts` (Quick Search lists them too); show keys with `shown()`/`withKeys()`, since
  users can change them (`settings.keys`).
  Menus that stand for songs start with `playItems` (Play, Shuffle, Play Next, Play Later) in `menu.svelte.ts`.
- Rows of songs use `songRow` + `Selection` inside a `songGrid` (`rows.svelte.ts`): picking, menu, dragging, Delete, one Tab
  stop; what's in a row is `role="gridcell"`. Drag with `grab`/`dropzone`
  (`dnd.svelte.ts`), never HTML drag and drop: Tauri's file-drop handler turns it off on Windows.
- Every text the user reads goes through `tx('English text', …parts)` (`i18n.svelte.ts`; counts through `plural`), with its
  Indonesian in `id.ts`; `id.test.ts` fails on a missing or leftover one. Lists kept in constants are translated where
  they're shown, so the language can change. Never `tx` a song title or other user content. An error from Rust is an English
  sentence, shown through `why(e)` (`why.ts`), with its Indonesian in `id.ts` too (one with changing parts: `PARTS`).
  The root's `has-caps` class means Caps.svelte draws the window buttons (not macOS, not phones).

## Skills (IWNOTS map)
- Always: `/ponytail`. Big feature: `/feature-dev`. Logic: `/test-driven-development`.
- UI: `/interface-design`, `/apple-design` (springs, sheets, materials), polish `/emil-design-eng`, `/impeccable polish`.
- Review: `/impeccable critique` or `@design-critic`, `/break-ui`, `/ponytail-review`, rust/typescript reviewer agents.
- Bugs: `/systematic-debugging`. Security (tags, Last.fm, HTTP): `/security-review`, `/supply-chain-risk-auditor`.
- Done: `/verification-before-completion`.
