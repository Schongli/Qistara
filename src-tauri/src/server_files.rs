// Songs from your servers, kept on this computer as files, exactly as the server has them: a job in Downloads like
// yt-dlp's (the same list, progress and way to cancel), only fetched here. They're filed as artist/album/number title.
use crate::servers;
use crate::ytdlp::{streaming_dir, Downloads, Progress};
use crate::Lib;
use serde::Deserialize;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_http::reqwest;

#[derive(Deserialize, Clone, Debug)]
pub struct Wanted {
    /// server://<server>/<song>
    path: String,
    artist: String,
    album: String,
    title: String,
    disc: Option<u32>,
    track: Option<u32>,
}

/// A server's text as a file or folder name every system takes, and that stays where it's put.
pub fn safe(name: &str, or: &str) -> String {
    let mut s: String = name.chars().map(|c| if c.is_control() || r#"<>:"/\|?*"#.contains(c) { '_' } else { c }).collect();
    while s.len() > 100 {
        s.pop();
    }
    let s = s.trim_matches([' ', '.']);
    let stem = s.split('.').next().unwrap_or_default().to_ascii_uppercase();
    let device = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL") || (stem.len() == 4 && (stem.starts_with("COM") || stem.starts_with("LPT")) && stem.as_bytes()[3].is_ascii_digit());
    if s.is_empty() { or.into() } else if device { format!("_{s}") } else { s.into() }
}

/// What kind of sound file this is, by how it starts: a server can call it anything, or answer with an error page.
fn kind(head: &[u8]) -> Option<&'static str> {
    let at = |i: usize, m: &[u8]| head.get(i..i + m.len()) == Some(m);
    Some(match () {
        _ if at(0, b"fLaC") => "flac",
        _ if at(0, b"OggS") => if head.windows(8).any(|w| w == b"OpusHead") { "opus" } else { "ogg" },
        _ if at(4, b"ftyp") => "m4a",
        _ if at(0, b"RIFF") && at(8, b"WAVE") => "wav",
        _ if at(0, b"FORM") && (at(8, b"AIFF") || at(8, b"AIFC")) => "aiff",
        _ if at(0, b"wvpk") => "wv",
        _ if at(0, b"MAC ") => "ape",
        _ if at(0, b"DSD ") => "dsf",
        _ if at(0, b"FRM8") => "dff",
        _ if at(0, b"\x1aE\xdf\xa3") => "mka",
        _ if at(0, b"ID3") || (head.first() == Some(&0xff) && head.get(1).is_some_and(|b| b & 0xe0 == 0xe0)) => "mp3",
        _ => return None,
    })
}

/// Where a song goes under the folder downloads are saved in, without its extension.
fn place(s: &Wanted) -> PathBuf {
    let number = match (s.disc, s.track) {
        (Some(d), Some(t)) if d > 1 => format!("{d}-{t:02} "),
        (_, Some(t)) => format!("{t:02} "),
        _ => String::new(),
    };
    let mut p = PathBuf::from(safe(&s.artist, "Unknown Artist"));
    if !s.album.trim().is_empty() {
        p.push(safe(&s.album, "Unknown Album"));
    }
    p.join(format!("{number}{}", safe(&s.title, "Untitled")))
}

fn client() -> Result<reqwest::Client, String> {
    // as long as it takes, but not a minute of silence; and the file's own bytes, never compressed on the way
    reqwest::Client::builder().user_agent(crate::UA).connect_timeout(Duration::from_secs(15)).read_timeout(Duration::from_secs(60)).no_gzip().build().map_err(|e| e.to_string())
}

/// Fetches one song into `tmp` and moves it to its place. `step`: how far it is (0 to 1); false stops it.
async fn save(url: &str, s: &Wanted, dest: &Path, tmp: &Path, mut step: impl FnMut(f64) -> bool) -> Result<Option<PathBuf>, String> {
    let mut r = client()?.get(url).send().await.map_err(servers::plain)?;
    if !r.status().is_success() {
        return Err(format!("The server answered {}.", r.status().as_u16()));
    }
    let size = r.content_length().filter(|n| *n > 0);
    let (mut head, mut file, mut to, mut done) = (Vec::new(), std::fs::File::create(tmp).map_err(|e| e.to_string())?, None, 0u64);
    while let Some(c) = r.chunk().await.map_err(servers::plain)? {
        if to.is_none() {
            head.extend_from_slice(&c);
            if head.len() >= 64 {
                let ext = kind(&head).ok_or("The server sent something that isn't a song.")?;
                let path = PathBuf::from([dest.join(place(s)).as_os_str(), ".".as_ref(), ext.as_ref()].into_iter().collect::<std::ffi::OsString>());
                // here already, from a time before
                if size.is_some() && std::fs::metadata(&path).ok().map(|m| m.len()) == size {
                    return Ok(Some(path));
                }
                to = Some(path);
            }
        }
        file.write_all(&c).map_err(|e| e.to_string())?;
        done += c.len() as u64;
        if !step(size.map_or(0.0, |n| done as f64 / n as f64)) {
            return Ok(None);
        }
    }
    drop(file);
    let mut to = to.ok_or("The server sent something that isn't a song.")?;
    if size.is_some_and(|n| n != done) {
        return Err("The connection broke off.".into());
    }
    std::fs::create_dir_all(to.parent().unwrap_or(dest)).map_err(|e| e.to_string())?;
    // another song by this name: both stay
    let (stem, ext) = (to.file_stem().unwrap_or_default().to_string_lossy().into_owned(), to.extension().unwrap_or_default().to_string_lossy().into_owned());
    for n in 2.. {
        if !to.exists() {
            break;
        }
        to.set_file_name(format!("{stem} ({n}).{ext}"));
    }
    // (a rename doesn't reach another drive)
    std::fs::rename(tmp, &to).or_else(|_| std::fs::copy(tmp, &to).map(drop)).map_err(|e| format!("{}: {e}", to.display()))?;
    Ok(Some(to))
}

/// Saves songs of your servers into `dest`, as one job in Downloads: its number.
#[tauri::command]
pub fn server_download(app: AppHandle, dl: State<Downloads>, songs: Vec<Wanted>, dest: String) -> Result<u64, String> {
    if songs.is_empty() || songs.len() > 5000 || songs.iter().any(|s| servers::parse_path(&s.path).is_none()) {
        return Err("Those songs aren't on your servers.".into());
    }
    let dest = PathBuf::from(dest);
    if !dest.is_absolute() {
        return Err("Choose a folder to save into.".into());
    }
    std::fs::create_dir_all(&dest).map_err(|e| format!("{}: {e}", dest.display()))?;
    let tmp = streaming_dir(&app, "tmp")?;
    std::fs::create_dir_all(&tmp).map_err(|e| e.to_string())?;
    let id = dl.enter(&app);
    let tmp = tmp.join(format!("server-{id}.part"));
    std::thread::spawn(move || {
        let dl = app.state::<Downloads>();
        let _slot = dl.turn();
        let end = tauri::async_runtime::block_on(run(&app, &dl, id, &songs, &dest, &tmp));
        let _ = std::fs::remove_file(&tmp);
        // cancelling has said so already
        if dl.leave(id) {
            let _ = app.emit("download-progress", end);
        }
    });
    Ok(id)
}

async fn run(app: &AppHandle, dl: &Downloads, id: u64, songs: &[Wanted], dest: &Path, tmp: &Path) -> Progress {
    let n = songs.len();
    let tell = |p: Progress| drop(app.emit("download-progress", Progress { id, status: "running", ..p }));
    let (mut missed, mut row, mut last) = (0, 0, String::new());
    for (i, s) in songs.iter().enumerate() {
        if !dl.has(id) {
            break;
        }
        tell(Progress { percent: Some(i as f64 / n as f64 * 100.0), title: Some(if n > 1 { s.album.clone() } else { s.title.clone() }), nth: (n > 1).then_some((i as u32 + 1, n as u32)), ..Default::default() });
        let mut told = -1.0;
        let got = match servers::address(&app.state::<Lib>(), &s.path) {
            Ok(url) => {
                save(&url, s, dest, tmp, |part| {
                    let percent = (i as f64 + part) / n as f64 * 100.0;
                    if percent - told >= 1.0 {
                        told = percent;
                        tell(Progress { percent: Some(percent), ..Default::default() });
                    }
                    dl.has(id)
                })
                .await
            }
            Err(e) => Err(e),
        };
        match got {
            Ok(file) => {
                row = 0;
                tell(Progress { file, ..Default::default() });
            }
            Err(e) => {
                log::warn!("saving a song from a server: {e}");
                (missed, row, last) = (missed + 1, row + 1, e);
                // the server is off, or you're no longer signed in
                if row == 3 {
                    missed += n - i - 1;
                    break;
                }
            }
        }
    }
    match missed {
        0 => Progress { id, status: "done", ..Default::default() },
        _ if n == 1 => Progress { id, status: "failed", error: Some(last), ..Default::default() },
        m => Progress { id, status: "failed", error: Some(format!("{m} of {n} songs couldn't be saved. {last}")), ..Default::default() },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wanted(title: &str) -> Wanted {
        Wanted { path: "server://0a1b2c3d/1".into(), artist: "AC/DC".into(), album: "Live: 1991?".into(), title: title.into(), disc: Some(2), track: Some(3) }
    }

    #[test]
    fn names_stay_in_their_folder_on_every_system() {
        assert_eq!(place(&wanted("What Is This?")), Path::new("AC_DC").join("Live_ 1991_").join("2-03 What Is This_"));
        for (bad, good) in [("..", "x"), ("../../etc/passwd", "_.._etc_passwd"), ("C:\\Windows", "C__Windows"), ("nul", "_nul"), ("COM1.txt", "_COM1.txt"), ("  . ", "x"), ("a\u{0}b\n", "a_b_"), ("うみべ", "うみべ")] {
            assert_eq!(safe(bad, "x"), good, "{bad:?}");
        }
        let long = safe(&"é".repeat(200), "x");
        assert!(long.len() <= 100 && long.chars().all(|c| c == 'é'));
        let s = Wanted { album: " ".into(), track: None, ..wanted("T") };
        assert_eq!(place(&s), Path::new("AC_DC").join("T"));
    }

    #[test]
    fn knows_a_sound_file_from_an_error() {
        for (head, ext) in [(&b"fLaC\0\0"[..], "flac"), (b"ID3\x04", "mp3"), (b"\xff\xfb\x90", "mp3"), (b"\0\0\0\x20ftypM4A ", "m4a"), (b"OggS\0\x02..................OpusHead", "opus"), (b"RIFF....WAVEfmt ", "wav")] {
            assert_eq!(kind(head), Some(ext));
        }
        for other in [&b"<?xml version=\"1.0\"?><subsonic-response"[..], b"{\"subsonic-response\":", b"RIFF....AVI ", b"", b"\xff"] {
            assert_eq!(kind(other), None);
        }
    }

    /// A small web server that hands out one body, whatever it's asked.
    fn serve(body: Vec<u8>, says: usize) -> String {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let at = format!("http://{}", l.local_addr().unwrap());
        std::thread::spawn(move || {
            for s in l.incoming().flatten() {
                let mut s = s;
                let _ = std::io::Read::read(&mut s, &mut [0u8; 2048]);
                let _ = s.write_all(format!("HTTP/1.1 200 OK\r\nContent-Length: {says}\r\nConnection: close\r\n\r\n").as_bytes()).and_then(|_| s.write_all(&body));
            }
        });
        at
    }

    #[test]
    fn saves_the_file_as_it_is_once() {
        let song = std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/a.flac")).unwrap();
        let dir = std::env::temp_dir().join(format!("qistara-save-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let tmp = dir.join("x.part");
        let go = |url: &str, w: &Wanted, on: bool| tauri::async_runtime::block_on(save(url, w, &dir, &tmp, |_| on));
        let url = serve(song.clone(), song.len());
        let first = go(&url, &wanted("One"), true).unwrap().unwrap();
        assert!(first.ends_with(Path::new("AC_DC").join("Live_ 1991_").join("2-03 One.flac")) && std::fs::read(&first).unwrap() == song);
        // again: the one that's there; another song by the same name: beside it
        assert_eq!(go(&url, &wanted("One"), true).unwrap().unwrap(), first);
        let other = [&song[..], &[0; 40]].concat();
        assert!(go(&serve(other.clone(), other.len()), &wanted("One"), true).unwrap().unwrap().ends_with("2-03 One (2).flac"));
        // stopped, cut off, or not a song at all: nothing is left in the folder
        assert_eq!(go(&url, &wanted("Two"), false), Ok(None));
        assert!(go(&serve(song.clone(), song.len() + 9), &wanted("Three"), true).is_err());
        assert!(go(&serve(vec![b'<'; 200], 200), &wanted("Four"), true).unwrap_err().contains("isn't a song"));
        assert_eq!(std::fs::read_dir(first.parent().unwrap()).unwrap().count(), 2);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
