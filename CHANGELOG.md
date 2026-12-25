# Changelog

## 0.7.1 (2026-12-25)

- **Vocals and instruments, apart.** Qistara can take a song apart into vocals, drums, bass and the rest, on your own
  computer, and play them at the levels you like: sing along without the singer, or hear what the bass is doing.
  - Open the **Mixer** (the microphone in the player bar, or **Ctrl+Shift+X**) and choose **Separate This Song**. Your files,
    YouTube songs and your server's all work, one or a whole selection, while you go on listening.
  - **Ctrl+Shift+K**, or the microphone over the lyrics, is karaoke: the vocals off, and on again.
  - Save the instrumental, the vocals, your own mix or all four parts as FLAC files.
  - With the Mixer off a song plays from its own file, bit for bit, as before.
  - The first time, the model that does it (HTDemucs, 84 MB) is fetched from its author. Your songs aren't sent anywhere.
- **Sign in to your own music server with your name and password:** Navidrome, Jellyfin, and anything else that speaks
  Subsonic. Jellyfin also takes a Quick Connect code.
  - Type the address and Qistara finds out what's there, trying the encrypted one first. Several servers can be signed in
    at once, each with a place of its own in the sidebar and a name you choose.
  - Newest, A–Z, most played and lately played albums, artists, playlists, favorites and search. Loving a song and playing
    it count on the server, and Autoplay goes on with songs like it from there.
  - Its songs can now be in your playlists, stay in History, Your Stats and the queue after a restart, and be downloaded
    as the files they are.
- **Bring a playlist over with just its link.** Paste a public playlist or album from Spotify, Apple Music, Tidal or Deezer,
  no account needed: it becomes a playlist of your own files, with the rest found on YT Music.
- **Accounts,** the button at the top right, has every sign-in in one place. It replaces Providers.
- **A new look.**
  - Home opens on the song you're playing, on a beam marked like a ruler that you can drag, with what's next beside it and
    your playlists and albums a click away.
  - Albums, artists and playlists open in the light of their cover, and the bar at the top names them once you scroll.
  - A calmer sidebar: the library is one place with its pages as tabs, playlists show their covers, and **Ctrl+B** folds it
    to icons. The first start offers your files, your server, YT Music or a playlist link.
  - The quality badge stays in the player bar on a monitor turned on its side, and menus are easier to read over bright
    covers.
- **Downloads: the folder button always opens.** Songs whose name had letters outside the system's old code page (Japanese,
  Korean, an emoji) were saved, but Qistara had their name wrong, so the button did nothing. A folder that has moved opens
  the nearest one that's left.
  - What you downloaded stays listed after a restart, to play or show in its folder.
  - A link to a song in a mix now takes that song, not the whole mix, unless you choose **The whole playlist**. Playlists
    get a folder of their own, and the list shows which of how many is on its way.
- **Skip what isn't music** in YouTube's music videos: talking, sketches and sponsors, as marked on SponsorBlock. Off until
  you turn it on in Settings › Playback.
- **Listening sessions:** a guest stopped hearing anything after the fourth song or seek, and one whose connection hung could
  freeze the host's window. Both are fixed.
- **From the keyboard and with a screen reader:** lists of songs are one Tab stop with names for every row, menus open under
  their button and give the focus back, and small grey text is easier to read in both themes.
- **Drop files on Up Next** to queue them, or a folder anywhere to add it to the library.
- Click a cover on its page to see it full size. The speaker in the player bar mutes. The mouse's forward button works.
- Errors are in Indonesian too when the rest of Qistara is.
- A song's file that's gone says so instead of doing nothing. **Rename** is in a playlist's menu and beside its name.
- One listen ListenBrainz or Last.fm refuses no longer holds up all the ones after it. Last.fm now wants the owner of an API
  key to have Last.fm Pro, and Qistara says so when that's why nothing arrives.
- **On a narrow or upright monitor with the side pane open,** pages use the room they have: song lists show their times and
  hearts again, Home keeps a song's name in one piece, and the arrows at the top don't hide behind the search field.
- The album page opens at once with thousands of albums. A music folder on a network drive that's away no longer holds up
  the start.
- Now Playing has a coloured background for YouTube and server songs too, instead of black, and it asks about a fifth of the work
  it did from your computer while it's open.

## 0.7.0 (2026-12-23)

- **Playlists mix your files with YouTube songs.** Add either to any playlist, in any order. YouTube songs you play now
  count in History and Your Stats, Favorites shows the ones you saved, and M3U8 files keep them as links.
- **Fill imported playlists from YT Music.** After importing from Spotify, Apple Music or Tidal, one button looks the songs
  you don't have up on YT Music and puts them in their places.
- **Quick Search (Ctrl+K).** Songs, albums, artists, playlists, every page and every action from the keyboard. Enter plays
  or opens, Shift+Enter plays it next. Search everywhere now finds words in any order and looks past accents.
- **Drag and drop**, including on Windows, where dragging rows never worked before: reorder Up Next and playlists, drop
  songs on a playlist in the sidebar or into Up Next.
- **Pick several songs** with Ctrl, Shift, the arrow keys or Ctrl+A, in every list. The menu, dragging, Delete and **Add to
  Playlist…** (with a search) act on all of them.
- **Playlist folders** in the sidebar. Playlists can be dragged into the order you like.
- **Your Stats** replaces Your Top: time listened, plays, days in a row, charts by day and by hour, and your top artists,
  albums and songs for the last 7 days, this month, this year or all time.
- **In Indonesian.** Settings › General › Language switches the whole interface to Bahasa Indonesia; it follows your
  system by default.
- **Follow artists on YT Music without an account.** Their new albums and singles show up on Home, checked once a day.
- **Keep playing in the tray** (Windows) or menu bar (macOS) after closing the window: Settings › General.
- **One Qistara at a time.** Files opened with Qistara play in the one that's running, and a session invite
  (`qistara://…`) opens it with the invite filled in.
- **ListenBrainz**, beside Last.fm. Listens made offline are sent later. YouTube songs are scrobbled without "(Official
  Video)" and the like.
- **Backup and restore:** playlists, favorites, ratings, history and settings in one file (Settings › General).
- **Your own keyboard shortcuts:** click a shortcut's keys in the Ctrl+/ sheet to change them.
- **Sound Check levels YouTube songs too**, so they're about as loud as your files.
- **Look:** a floating player bar, and the playing cover or a picture of yours behind the app (Settings › Appearance).
- The engine remembers which way YouTube answered last time, so the first song of a session starts sooner.
- Fixed: leaving the MiniPlayer made a small window at least 940 pixels wide.

## 0.6.0 (2026-12-23)

Coming from 0.4.1? Everything under 0.5.0 below is new too: Qistara on macOS and Linux, and a log file for bug reports.

- **YouTube and YT Music songs start much faster.** Songs play from Qistara's own streaming engine instead of running
  yt-dlp for each one: it asks YouTube for the song's sound directly and starts as the first bytes arrive.
  - The next two songs are fetched once the current one is playing, and so are the song your pointer rests on and the
    first song of an album or playlist you open.
  - If YouTube refuses mid-song, the engine asks again and carries on. If it can't open a song, yt-dlp plays it as
    before. YT Music no longer needs yt-dlp at all.
  - The betas slowed down when YouTube stopped answering the two guest clients they asked. The engine now asks others,
    and stops asking one that keeps being refused.
- **YouTube videos play from the engine too.** On Windows they come with YouTube's chapters and captions (**V** for the
  next one), up to 1080p or the height you choose in Settings › Providers › YouTube. A video longer than 10 minutes
  carries on where you left it.
- **YouTube search and playlists answer without starting yt-dlp**, and YT Music pages arrive compressed: a long
  playlist is 66 KB instead of about 1 MB.
- **Sign in to YouTube in Qistara's own window.** Providers › YouTube › Sign In with Google opens Google's sign-in
  page in a small window, the way desktop apps sign in.
  - **What you get:** YT Music shows your own Home and a Library tab (Liked Music, your playlists, saved albums,
    followed artists), and age-restricted songs play.
  - **Where it's kept:** encrypted on your computer, with the key in Credential Manager, the Keychain or the Secret
    Service, and it is sent only to YouTube.
  - Firefox and cookies.txt are still there, under "Other ways to sign in".
- **New in YT Music:**
  - **Saved:** keep YouTube songs with the heart or **Ctrl+L**, without an account.
  - **Listen again:** what you played lately, on Home. **Clear** empties it.
  - Suggestions and recent searches as you type.
  - Long playlists and Home load the rest as you scroll, and **Play** plays the whole playlist.
- **Paste a YouTube link** anywhere (**Ctrl+V**), or into the search field, to play it. A video, a playlist and a YT
  Music link all work.
- **Your queue comes back after a restart** with its YouTube songs, and clearing it or removing a song can be undone.
- **A song that can't play is skipped, with the reason**, and playback stops after three in a row instead of running
  through the whole queue.
- **Audio quality:** Standard starts fastest. Premium uses yt-dlp with your account for YouTube Premium's 256 kbps
  audio when it's offered to you.
- **Lyrics for YouTube songs.**
  - Qistara now asks with the song's own title (without "(Official Video)", 【MV】 and the like) and without the
    "YT Music" placeholder album.
  - LRCLIB falls back to its search.
  - A new YT Music lyrics source, on by default, gives YouTube songs the lyrics YouTube itself shows.
- **The adaptive theme follows YouTube and YT Music covers**, and the system's media controls show the song's cover
  instead of the app icon.
- **A spinning ring on Play** while a song or a seek is opening, the time under the pointer on seek sliders, and pages
  that show their layout while they load.
- **Downloads:** Try Again on a failed or cancelled download, and Check for Update says what it found. yt-dlp starts
  faster: it's installed unpacked, keeps YouTube's player code between runs, and updates are checked against the
  release's SHA-256.
- Settings › Playback › **Streaming › Test** times how long YouTube takes to find a song and to start sounding, and
  checks that seeking works.
- macOS: Now Playing's close button sits below the window buttons. Settings › Appearance › Corners says that it
  shapes buttons, cards and artwork (the window's corners follow the system).
- **Fixes:**
  - Removing a folder of a few thousand songs could freeze the window for seconds.
  - An error from your music server could show its address with your sign-in in it.
  - Editing an MP3 that only had an old ID3v1 tag dropped the fields you didn't edit.
  - In Get Info, what you typed could lose to what MusicBrainz found.
  - Deleting a playlist from its own page didn't ask first.
  - A Tidal playlist lost a song that was in it twice.
  - A slow music server could show one tab's albums under another.
  - Play did nothing when the song before it had failed, and Ctrl+L couldn't take a heart back.
  - A song's play count could stay behind until the next scan when it played again.
  - The position of a song could be saved with the wrong song.

## 0.5.0 (beta)

- **Qistara on macOS and Linux.** A `.dmg` for Macs with Apple Silicon (macOS 13 or newer), and a `.deb` and an
  `.AppImage` for Linux. Your library, bit-perfect playback (CoreAudio hog mode on a Mac, an ALSA `hw:` device on
  Linux), lyrics and translation, YT Music, listening sessions, Discord and in-app updates all come along.
  - **macOS** plays through mpv from Homebrew (`brew install mpv`). Qistara isn't signed by Apple yet: the first
    time, choose System Settings › Privacy & Security › Open Anyway.
  - **Linux:** the `.deb` (Ubuntu 24.04+, Debian 12+, Mint) brings libmpv with it. The AppImage uses your
    system's (Fedora `mpv-libs`, Arch `mpv`).
  - **Music first:** on macOS and Linux, video files play their sound for now. Watch Video and music videos stay
    Windows-only until video can show inside the window there.
- **"Install mpv to play music".** When the player can't start, Qistara says why and how to fix it, with the command
  to copy and a Restart button, instead of staying silent.
- **A log file** for bug reports: Settings › General › Updates › Show Log. It stays on your computer.
- **notch:** the lyrics you see (word timing and translation included), or the ayahs of a recitation with their
  translation, are shared with notch, a separate top-of-screen app, through a local file in Qistara's data folder
  (`notch/now-lyrics.json`). Nothing is sent anywhere.

## 0.4.1 (2026-11-23)

- **Translate on this PC.** Settings › Lyrics › Translation › Translate with: Google, then this PC when Google is busy
  (default); Google only; or this PC only. "This PC" is Firefox's own translator with Mozilla's language packs, about
  100 pairs to and from English (Indonesian, Japanese, Arabic, Korean, Chinese, Malay…), downloaded once and checked;
  then nothing is sent anywhere. The lyrics' language is recognised offline.
- **Google Translate no longer "busy".** A song was sometimes sent line by line in a burst, which Google refuses.
  Now each batch is one request, requests are spaced out, and when Google says it's busy Qistara waits and tries
  again by itself.
- **Watch YouTube songs with their video** (Watch Video, the Video button, Ctrl+Shift+V), and back to sound only.
- **Music videos for your own songs:** link a YouTube video (pasted or found) or one from your library. It shows
  over the song while you still hear your lossless file, bit-perfect, with a Sync control for intros.
- **Watch together:** guests in a session see the YouTube video or music video the host shows.
- **Right-click menus:** Play, Shuffle, Play Next and Play Later on albums, pinned albums, playlists, artists,
  composers, genres, YT Music cards and songs; playlists also get Open, Export and Delete.
- **Keyboard shortcuts:** Ctrl+/ lists them all. New: Ctrl+S shuffle, Ctrl+R repeat, Ctrl+↑/↓ volume, Shift+←/→
  seek, Ctrl+L love, Ctrl+Shift+L / Q lyrics and Up Next, Ctrl+, settings, Ctrl+N new playlist, Alt+→ forward.
- **Readability:** the theme variant list (and every dropdown) is readable in dark themes; Arabic and Hebrew titles
  read in their own direction.
- **Fixes:** hosting a listen-together session on Windows turned every guest away.

## 0.4.0 (2026-11-17)

- **YT Music without an account:** Home, search by songs, albums, artists or playlists, album, artist and playlist
  pages, Start Radio, and endless autoplay from the radio. Songs play through yt-dlp; nothing is signed in or stored.
- **Listen together:** host a session from your PC and share the invite (LAN, Tailscale, ZeroTier or a forwarded
  port). Guests hear the same song at the same moment, your own files included, and chat beside it. The connection
  is end-to-end encrypted; removing a guest changes the invite.
- **Downloads:** pick Video or Audio, then a quality (Best to 240p; Original, M4A, MP3 320/192/128), with the size
  of each shown for a single link.
- **YouTube without Node.js:** Downloads can fetch Deno (checksum-verified) when no JavaScript runtime is
  installed, and says so plainly when one is missing. A YouTube sign-in's cookies are copied per run and deleted
  afterwards.
- **Parametric EQ:** a table of every band (type, frequency, gain, Q, on/off) under the graph; double-click adds a
  band, Shift+drag sets Q, and values are kept in range. The curve uses the real sample rate.
- **Themes:** 17 families with 29 palettes under Qistara's own names (Pastel, Moonbloom, Timber, Sundial, Fjord,
  Nocturne, Neon City, Evergreen, Ukiyo, Slate, Andalus, Madinah, Sakura, Matcha, Pitch Black, WibuFest, plus Light
  and Obsidian). **Adaptive theme** colours the whole app from the cover of what's playing. Every palette is
  contrast-tested.
- **Discord:** show what you're listening to on your Discord profile (off by default; local files never send a
  path).
- **Qur'an mode in Indonesian:** Kemenag surah names, Indonesian titles (`QS`, `murotal`, `asy-`, `adz-`…)
  recognised, Indonesian labels and word meanings.
- **macOS and Linux:** bit-perfect output through CoreAudio hog mode and ALSA `hw:` devices, Unix paths, the
  system's own window buttons on macOS. Built and tested on all three in CI.
- **Smaller windows and touch:** the layout works down to 360 px wide (icon rail, drawer, compact player bar), one
  tap plays on a touch screen and a long press opens the menu. The code also builds for phones; playback there
  needs a native player first (docs/mobile.md).
- **Updates:** Settings › General › Updates checks once a day (can be turned off) and installs signed updates when
  you choose to.
- **Japanese dictionary is optional:** the installer is smaller; Learn mode offers the download when you first use
  it.
- **Faster long lists:** song tables and Up Next render only the rows on screen; icon packs load when chosen.
- **Storage:** streaming covers and lyrics are kept apart from your library, with sizes and Clear buttons in
  Settings › General › Storage.
- **Sturdier parsing:** lyrics metadata tags (`[ti:]`, `[ar:]`, `[by:]`…) never show as lines, TTML background
  vocals stay out of the main line, non-UTF-8 lyrics and playlists are decoded, and M3U import handles `file://`
  links, POSIX paths and bad escapes. Parsers are fuzz-tested.

## 0.3.0 (2026-11-14)

Confluence Player is now **Qistara**.

- **New name and look.** A new icon, and the Obsidian and Brass colour theme. The signal badge turns cyan when playback
  is verified bit-perfect. On first start, the library, settings and sign-ins are copied from Confluence Player or Sonora.
- **Lyrics sources** in the order you choose: local files, Navidrome/Subsonic, LRCLIB, NetEase and Kugou (with
  word-by-word timing), plus **Prefer word-synced lyrics**. Results are cached per source.
- **Settings** has tabs and a search (Ctrl+F).
- **Appearance:**
  - Theme presets: Catppuccin Frappé, Rosé Pine, Gruvbox Dark and Solarized Dark.
  - Corner styles, from square to round.
  - Blur on or off, for the window and the interface.
  - Five icon packs: Phosphor, Lucide, Iconoir, Remix and Solar.
- **Back and Forward** return you to where you were scrolled, with the same artist, sort and period selected.
- **Downloads** remember the folder, the format and "add to library", and quick downloads use them too.
- **EQ bands** are coloured by the part of the spectrum they sit in.
- **Safer settings.** A settings read that fails no longer lets defaults overwrite what was stored.
- **Safer playback control.** The interface reaches mpv only through an allowlist of commands and properties in Rust.

## 0.2.0 (2026-11-14): Confluence Player

- **Renamed** from Sonora, with the library and sign-ins carried over.
- **Streaming-app layout:** Home, sidebar groups and pinned albums, a bottom player bar, a docked lyrics and Up Next
  pane, Back and Forward.
- **Appearance settings:** theme, accent colour (a preset, your own, or taken from the cover), text size, density,
  font, solid window and sidebar items.
- **Downloads with yt-dlp,** checksum-verified, with presets, playlists, progress and cancel.
- **YouTube:** search, links and Liked Music, as a guest or signed in with cookies.
- **Navidrome / Subsonic:** browse, search and stream, with FLAC streamed as stored.
- **Playlist import** from Apple Music and Tidal, alongside Spotify.
- **Qur'an Learn mode:** word meanings, transliteration and translations, with ayahs synced to the recitation.

## 0.1.0 (2026-11-12): Sonora

The first release.
- **Bit-perfect WASAPI exclusive playback,** with the Signal Path view.
- **Gapless queue.**
- **Video:** subtitles, tracks, chapters, A-B loop and resume.
- **Synced lyrics** with word highlighting, translation and Learn mode.
- **Playlists:** smart playlists, ratings and play stats.
- **Safe tag editor** with MusicBrainz lookup.
- **Parametric EQ** with AutoEQ import.
- **Services:** Last.fm, radio, and Spotify playlist import.
