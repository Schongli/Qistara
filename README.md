# Qistara

A lossless music and media player for Windows, macOS and Linux that keeps your music in true
balance: what reaches your DAC is what is in the file. Your files, your music server and YT Music in one place, and
friends listening along.
Built with [Tauri 2](https://tauri.app), [Svelte 5](https://svelte.dev) and [libmpv](https://mpv.io).

![Qistara's Home, open on the song that plays: its cover, its length as a beam, what's next, and your playlists](docs/screenshots/home.png)

## Features

- **Bit-perfect audio.** Exclusive output at each file's own sample rate and bit depth, on by default: WASAPI
  exclusive on Windows, CoreAudio hog mode on macOS, an ALSA `hw:` device on Linux.
  A Signal Path view shows every step from file to DAC and says when something changes the sound.
- **Plays almost anything.** FLAC, ALAC, WAV, AIFF, APE, WavPack, DSD (as PCM), Opus, MP3, AAC and more.
  Video works like VLC: subtitles, audio tracks, chapters, speed, A-B loop, frame step, screenshots, resume.
  YouTube songs play with their video on request, and your own songs can show a music video over them while what
  you hear stays your lossless file.
- **Home** opens on the song you're playing, with what's next, your playlists and what's new.
- **Library.** Watched folders, plus Albums, Artists, Genres, Composers, Songs, Videos, History and search.
  Albums pinned to the sidebar, Lossless and Hi-Res badges, and a duplicate finder. **Quick Search** (Ctrl+K) finds any
  song, page or action from the keyboard.
- **Playback.** Gapless queue with Up Next, shuffle, repeat and Autoplay. A player bar, a lyrics and Up Next pane
  beside the library, full-screen Now Playing, MiniPlayer, sleep timer, media keys, and scroll-wheel volume.
- **Lyrics.**
  - Synced lyrics from TTML, LRC, embedded tags, your own music server, [LRCLIB](https://lrclib.net),
    NetEase or Kugou, asked in the order you set, with word-by-word highlight (and an option to prefer word timing).
  - Translation under each line: with Google, or offline on this PC with Firefox's translator and language packs from
    Mozilla (Google first and this PC when it's busy, by default).
  - Learn mode: tap a word for its meaning. Japanese also gets furigana, romaji and a vocabulary review.
  - Qur'an: recitations are recognised by their titles (surahs, Juz 'Amma, Hafs or Shu'bah). Uthmani text with
    word meanings, transliteration and the Kemenag, Saheeh International and Clear Quran translations, the ayah
    being recited kept in view, and words saved to Vocabulary. In English or Indonesian, with Kemenag surah names
    and Indonesian titles (`QS`, `murotal`) recognised.
- **Vocals and instruments, apart.** Take a song apart into vocals, drums, bass and the rest, on your own computer, and mix
  them while it plays: karaoke with the synced lyrics, or one instrument to play along to. Works for your files, YouTube
  songs and your server's; save the instrumental, the vocals or your mix as files.
- **Organise.** Playlists that mix your files with YouTube songs and your server's, in folders, by drag and drop. Paste a
  link to a public Spotify, Apple Music, Tidal or Deezer playlist to bring it over, no account needed. Smart playlists, ratings,
  favorites, M3U8 import and export, and a backup of it all in one file.
- **Your Stats.** Time listened, days in a row, when you listen, and your top songs, artists and albums.
- **Tag editor.** Safe writes (copy, write, verify, then replace), with MusicBrainz and Cover Art Archive lookup.
- **Parametric EQ.** A response curve you work in directly, a table of every band, and AutoEQ / Equalizer APO
  preset import.
- **Appearance.** Light, Qistara Obsidian or automatic, plus 17 theme families with light and dark variants (Pastel,
  Moonbloom, Timber, Sundial, Fjord, Neon City, Ukiyo, WibuFest and more), an **adaptive theme** that colours the
  whole app from the playing cover; nine accent colours or your own, or one taken from the playing cover; five icon packs; corners from square
  to round; text size, compact rows, Inter or Segoe UI, Mica and blur on or off, and which sidebar items show. The playing cover or your own picture behind the app, and a floating player bar.
  Settings has tabs and a search (Ctrl+F). The layout fits windows down to 360 px wide and works by touch.
- **Listen together.** Host a session from your PC and send the invite: friends on your network or VPN hear the
  same song at the same moment, your own files included, and chat beside it. End-to-end encrypted.
- **English and Indonesian**, following your system or as you choose.
- **Discord.** Show what you're listening to on your Discord profile (off until you turn it on).
- **Accounts and servers, all optional.**
  - **YT Music:** Home, search, albums, artists, playlists and radio, as a guest or signed in (your Home and your
    Library: Liked Music, playlists, albums, artists). Save songs and follow artists (for their new releases)
    without an account, paste a link to play it, and find
    your queue again after a restart. Songs play from Qistara's own streaming engine, which starts them as the first
    bytes arrive and fetches the next ones ahead.
  - **Your own music server:** Navidrome, Jellyfin or anything else that speaks Subsonic, signed in with your name and
    password (or a Jellyfin Quick Connect code), several at once. FLAC streams as stored, so it stays bit-perfect; songs
    can be downloaded, loved and kept in playlists.
  - **YouTube:** search, playlists and videos with captions and chapters; downloads through
    [yt-dlp](https://github.com/yt-dlp/yt-dlp). Sign in with Google in a
    small window of Qistara's (or with Firefox's cookies or a cookies.txt file) for your library, age-restricted
    songs and Premium audio. Parts of music videos that aren't music can be skipped (SponsorBlock).
  - **Spotify, Apple Music, Tidal:** connect an account to import all your playlists at once as playlists of your own
    files, with what you don't have filled in from YT Music if you like, plus a Spotify Connect remote. Their streams are DRM-protected, so they never play or download here.
  - Last.fm and ListenBrainz scrobbling, and internet radio ([Radio Browser](https://www.radio-browser.info)).
- **Downloads.** Paste links (videos, songs, playlists, channels) and pick Video (best down to 240p) or Audio
  (original, M4A, MP3 320/192/128), with each size shown for a single link, into a folder that joins your library.
  yt-dlp, ffmpeg and Deno (YouTube needs a JavaScript runtime) come from their official GitHub releases and are
  checked against the release's SHA-256 list; an ffmpeg or Node.js 20+ already installed is used.
  Download only what you have the right to keep.

## Screenshots

| | |
|---|---|
| ![The album library, with its pages as tabs](docs/screenshots/albums.png) | ![An album with its synced lyrics beside it, highlighted word by word](docs/screenshots/album-lyrics.png) |
| The library | An album, with lyrics highlighted word by word |
| ![Now Playing with synced lyrics](docs/screenshots/now-playing.png) | ![The albums of a Navidrome server you're signed in to](docs/screenshots/server.png) |
| Now Playing | Your own music server (Navidrome, Jellyfin, Subsonic) |
| ![The Signal Path, showing a 24-bit/96 kHz FLAC reaching the DAC untouched](docs/screenshots/signal-path.png) | ![The parametric equalizer with five bands](docs/screenshots/equalizer.png) |
| The Signal Path: every step from file to DAC | Parametric EQ, with AutoEQ import |
| ![The Mixer: a song's vocals, drums, bass and the rest, each on a fader of its own](docs/screenshots/mixer.png) | ![Quick Search finding songs, albums and artists from the keyboard](docs/screenshots/quick-search.png) |
| The Mixer: a song's vocals and instruments, apart | Quick Search (Ctrl+K) |
| ![Appearance settings: themes, accent colours, corners and icon packs](docs/screenshots/settings.png) | ![The album library in the light theme](docs/screenshots/albums-light.png) |
| Settings, with tabs and search | The light theme |

The screenshots show the demo library that `scripts/make-test-media.sh` makes: the artists are made up.

## Documentation

- [User guide](docs/user-guide.md): every feature, the Signal Path, lyrics sources, accounts, shortcuts and troubleshooting.
- [How Qistara is built](docs/architecture.md): the parts, how playback and data work, and the rules that keep it safe.
- [Contributing](CONTRIBUTING.md), [Security policy](SECURITY.md) and [Changelog](CHANGELOG.md).

## Install

From [Releases](https://github.com/Schongli/Qistara/releases):

| System | Download | Also needs |
|---|---|---|
| Windows 10 or 11, 64-bit | `Qistara_x.y.z_x64-setup.exe` | nothing |
| macOS 13 or newer, Apple Silicon | `Qistara_x.y.z_aarch64.dmg` | mpv from [Homebrew](https://brew.sh): `brew install mpv` |
| Ubuntu 24.04+, Debian 12+, Mint 22+ | `Qistara_x.y.z_amd64.deb`: `sudo apt install ./Qistara_x.y.z_amd64.deb` | nothing (it brings libmpv) |
| Other Linux, x86-64 | `Qistara_x.y.z_amd64.AppImage` | the system's libmpv: Fedora `mpv-libs`, Arch `mpv`, openSUSE `libmpv2` |

- **Windows warning:** until code signing is set up ([docs/code-signing.md](docs/code-signing.md)), Windows shows "Windows protected your PC". Choose **More info → Run anyway**.
- **macOS warning:** Qistara isn't signed by Apple yet. The first time, macOS won't open it: choose **System Settings › Privacy & Security › Open Anyway**.
- **macOS and Linux play music first:** video files play their sound; showing the picture in the window is Windows-only for now.
- **Updates:** Settings › General › Updates checks once a day and installs signed updates when you choose to.

## Build from source

You need:
- [Node.js](https://nodejs.org) 22 or newer and [Rust](https://rustup.rs) (stable)
- Windows 10/11 x64: Visual Studio Build Tools with the "Desktop development with C++" workload
- macOS (Apple Silicon): Xcode command line tools and `brew install mpv`
- Linux: `libwebkit2gtk-4.1-dev libdbus-1-dev build-essential pkg-config file libmpv2` (Debian/Ubuntu names)

```bash
npm install
npx tauri-plugin-libmpv-api setup-lib   # Windows: puts libmpv-2.dll and libmpv-wrapper.dll in src-tauri/lib
bash scripts/setup-libmpv.sh            # macOS/Linux: the libmpv wrapper (pinned, checked) in src-tauri/lib
npm run tauri dev                       # run the app
npm run tauri build                     # packages in src-tauri/target/release/bundle (nsis, dmg, deb, appimage)
```

macOS and Linux play through the system's libmpv (Homebrew's on macOS). The Japanese dictionary isn't part of the
build: Learn mode downloads it when first used. Phones: [docs/mobile.md](docs/mobile.md).
Releases: [docs/code-signing.md](docs/code-signing.md).

Tests: `npx vitest run` and `cargo test --lib --manifest-path src-tauri/Cargo.toml`. More in [CONTRIBUTING.md](CONTRIBUTING.md).
`bash scripts/make-test-media.sh` (needs ffmpeg) makes test files: hi-res FLAC tones, an HEVC 10-bit video with subtitles,
and a small tagged library.

## Privacy

Qistara has no account, no telemetry and no servers of its own. It only contacts these services, and only for the features that need them:

| Service | When | What is sent |
|---|---|---|
| LRCLIB | a song has no local lyrics | title, artist, album, length |
| YT Music lyrics (music.youtube.com) | a YouTube song has no lyrics higher in the list | the video id |
| NetEase Cloud Music, Kugou | you turn them on in Settings › Lyrics and a song has no lyrics higher in the list | title, artist, length |
| MusicBrainz, Cover Art Archive | you look up tags or artwork | album and artist |
| Google Translate | you turn on translation or Learn mode (unless you translate on this PC only) | the lyric lines, or the one word you tap |
| Mozilla (storage.googleapis.com) | you add a language pack for translating on this PC | nothing but the download |
| Hugging Face (huggingface.co) | the first time you separate a song's vocals and instruments | nothing but the download of the model |
| Radio Browser | you search for stations | your search text |
| quran.com, GitHub (fawazahmed0 quran-api) | a Qur'an recitation plays | the surah number |
| YouTube (Qistara's streaming engine) | a YouTube or YT Music song plays, is next, or your pointer rests on it | the video id; no cookies, no account |
| YouTube (search and public playlists) | you search or open a playlist in Links & Videos | your search text or the playlist id; no cookies |
| YouTube (through yt-dlp) | you download, open a channel, Liked Music or a private playlist, a song the engine can't open, Premium quality, a search YouTube didn't answer | the link or your search text; your cookies only if you sign in |
| YT Music (music.youtube.com) | you browse or search YT Music; once a day for artists you follow; you fill an imported playlist's missing songs | your search text (as you type, for suggestions), or the album, artist or playlist id; the missing songs' titles and artists; your cookies only if you sign in |
| Google (sign-in window) | you choose Sign In with Google | what you type into Google's own page; Qistara only keeps the YouTube cookies it ends with |
| GitHub releases | you install or update yt-dlp, ffmpeg or Deno; the daily update check (can be turned off) | nothing but the download |
| Lindera.dev | you install the Japanese dictionary | nothing but the download |
| The people in your session | you host or join one | the shared songs and your chat, straight between you and them, encrypted |
| Discord (the app on your PC) | you turn it on | title, artist, album, times; a cover only when it's already a public https picture |
| Your music servers | you sign in to them | only to that server: your user name and password when you sign in to Jellyfin (then a token), or a salted password hash with each request (Subsonic); which songs you browse, play, love and look up lyrics for |
| Spotify, Apple Music, Tidal, Deezer (their public pages) | you import a playlist from its link | the playlist's or album's id |
| SponsorBlock (sponsor.ajay.app) | you turn on "Skip what isn't music" and a YouTube song plays | the first four digits of a hash of the video's id, which about 90 videos share |
| Last.fm, ListenBrainz | you connect your own account | each song you hear: title, artist, album, length and when |
| Spotify, Apple Music, Tidal | you connect your own account | what that feature needs |

Requests identify themselves only as `Qistara/<version>` (the streaming engine as the YouTube app it asks as).
Last.fm keys, your ListenBrainz token, your servers' passwords and tokens and the Spotify, Apple Music and Tidal sign-ins are kept in the OS secret store
(Windows Credential Manager, the macOS Keychain, Secret Service on Linux). Your YouTube sign-in is kept encrypted in
Qistara's data folder, its key in that same store.

### Coming from Confluence Player or Sonora

This app was called Confluence Player, and before that Sonora. On first start, Qistara copies the newest old library,
settings and caches (`%LOCALAPPDATA%\com.confluenceplayer.app` or `com.sonora.player`) and the saved sign-ins; the old
folders are left as they were, and the old app can be uninstalled.

## Credits

- Inspired by [Molow](https://github.com/Dlcuy22/molow).
- Playback by [mpv](https://mpv.io) / FFmpeg.
- Tags by [lofty](https://github.com/Serial-ATA/lofty-rs).
- Japanese analysis by [Lindera](https://github.com/lindera/lindera) with the IPADIC dictionary.
- Offline translation by [Bergamot](https://browser.mt) (Firefox Translations, MPL-2.0) with Mozilla's
  [translation models](https://github.com/mozilla/translations); language detection by [franc](https://github.com/wooorm/franc).
- Vocals and instruments taken apart by [HTDemucs](https://github.com/adefossez/demucs) (Alexandre Défossez and Meta; MIT),
  run by [RTen](https://github.com/robertknight/rten). What the network learned isn't part of Qistara: it's fetched from
  [its author's page](https://huggingface.co/adefossez/HTDemucs), which names no licence for it, so keep it to personal use.
- Downloads and YouTube by [yt-dlp](https://github.com/yt-dlp/yt-dlp), with [Deno](https://deno.com) as its JavaScript runtime; Qur'an text from [quran.com](https://quran.com)
  and [fawazahmed0/quran-api](https://github.com/fawazahmed0/quran-api); Arabic font: [Amiri Quran](https://www.amirifont.org).
- Parts to skip in music videos from [SponsorBlock](https://sponsor.ajay.app) (data: CC BY-NC-SA 4.0).
- Icons by [Phosphor](https://phosphoricons.com) (MIT), [Lucide](https://lucide.dev) (ISC), [Iconoir](https://iconoir.com) (MIT),
  [Remix Icon](https://remixicon.com) (Apache 2.0) and [Solar](https://www.figma.com/community/file/1166831539721848736) by 480 Design (CC BY 4.0),
  through [Iconify](https://iconify.design); font: [Inter](https://rsms.me/inter/).
- Theme palettes follow these open-source schemes, under Qistara's own names: [Catppuccin](https://catppuccin.com) (Pastel),
  [Rosé Pine](https://rosepinetheme.com) (Moonbloom), [Gruvbox](https://github.com/morhetz/gruvbox) (Timber),
  [Solarized](https://ethanschoonover.com/solarized/) (Sundial), [Nord](https://www.nordtheme.com) (Fjord), [Dracula](https://draculatheme.com) (Nocturne),
  [Tokyo Night](https://github.com/enkia/tokyo-night-vscode-theme) (Neon City), [Everforest](https://github.com/sainnhe/everforest) (Evergreen),
  [Kanagawa](https://github.com/rebelot/kanagawa.nvim) (Ukiyo) and [One Dark](https://github.com/atom/atom/tree/master/packages/one-dark-ui) (Slate).
  WibuFest's colours come from the WibuFest logo.

Qistara is not affiliated with Apple, Spotify, Tidal, Deezer, Google, YouTube, Navidrome, Jellyfin, NetEase, Kugou or Discord.

## License

[MIT](LICENSE) © 2026 Schongli.
The installer also ships libmpv and FFmpeg from [zhongfly/mpv-winbuild](https://github.com/zhongfly/mpv-winbuild), which are
licensed under the GPL; their source is at [mpv-player/mpv](https://github.com/mpv-player/mpv) and [ffmpeg.org](https://ffmpeg.org/download.html).
