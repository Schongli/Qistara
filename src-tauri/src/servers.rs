// Your own music servers: Navidrome and everything else that speaks the Subsonic API (subsonic.rs), and Jellyfin
// (jellyfin.rs). You sign in with your name and password, or on Jellyfin with a Quick Connect code; what the server
// gives back (its token, or for Subsonic the password itself) stays in the OS secret store and only ever goes to that
// server. The page gets one shape whatever the server is. A song is `server://<server>/<song id>` everywhere, which holds
// nothing secret, so playlists, history and the queue can keep it; its real address is made as it's played.
use crate::{jellyfin, subsonic, Lib};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::{Mutex, OnceLock};
use std::time::Duration;
use tauri::State;
use tauri_plugin_http::reqwest;

/// The list of servers (kv): no secrets.
const LIST: &str = "servers";
/// Before 0.7.1 there was one server, kept whole under this name.
const BEFORE: &str = "Qistara Subsonic";

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Subsonic,
    Jellyfin,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Server {
    pub id: String,
    pub kind: Kind,
    pub address: String,
    pub user: String,
    /// what you call it, or what it calls itself
    #[serde(default)]
    pub name: String,
    /// the user's id there (Jellyfin)
    #[serde(default)]
    pub account: String,
    /// this sign-in among Jellyfin's devices: a random number of its own, as Jellyfin keeps one token for each device and
    /// would sign one of your accounts out when you sign in to another
    #[serde(default)]
    pub device: String,
}

/// A server with what signs you in to it: Jellyfin's token, or the Subsonic password.
#[derive(Clone)]
pub struct Login {
    pub server: Server,
    pub secret: String,
}

#[derive(Serialize)]
pub struct Shown {
    #[serde(flatten)]
    server: Server,
    /// false: its sign-in isn't on this computer (a restored backup), or was refused
    ready: bool,
    /// its sign-in will still be there next time
    kept: bool,
}

// ---- what the page gets, from either kind ----

#[derive(Serialize, Default, Debug, PartialEq, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Song {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub artist_id: Option<String>,
    pub album: String,
    pub album_id: Option<String>,
    pub track: Option<u32>,
    pub disc: Option<u32>,
    pub duration: f64,
    pub year: Option<i32>,
    pub genre: String,
    pub codec: String,
    pub lossless: bool,
    pub bitrate: Option<u32>,
    pub sample_rate: Option<u32>,
    pub bit_depth: Option<u8>,
    pub channels: Option<u8>,
    pub cover: Option<String>,
    pub loved: bool,
}

/// An album, artist or playlist.
#[derive(Serialize, Default, Debug, PartialEq, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Card {
    pub kind: &'static str,
    pub id: String,
    pub title: String,
    /// an album's artist
    pub by: String,
    pub by_id: Option<String>,
    pub year: Option<i32>,
    /// an album's or playlist's songs, an artist's albums
    pub count: Option<u32>,
    pub cover: Option<String>,
    pub loved: bool,
}

/// One answer: a page about something (`about`), its songs, and cards.
#[derive(Serialize, Default, Debug, PartialEq)]
pub struct Page {
    pub about: Option<Card>,
    pub songs: Vec<Song>,
    pub cards: Vec<Card>,
    /// there are more after these
    pub more: bool,
}

#[derive(Deserialize, Serialize, Debug, Clone, Copy, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Sort {
    Newest,
    Name,
    Played,
    Recent,
    Loved,
}

/// How many albums come at a time.
pub const PAGE: u32 = 60;

/// Everything the page asks a server for.
#[derive(Deserialize, Debug)]
#[serde(tag = "call", rename_all = "lowercase")]
pub enum Call {
    Albums { sort: Sort, offset: u32 },
    Artists,
    Playlists,
    Album { id: String },
    Artist { id: String },
    Playlist { id: String },
    Search { query: String },
    /// the songs you love
    Loved,
    /// songs that go with this one
    Like { id: String },
    /// any songs, to shuffle
    Random,
}

impl Call {
    /// Ids and searches are checked before either server module sees them.
    fn check(&mut self) -> Result<(), String> {
        match self {
            Call::Album { id } | Call::Artist { id } | Call::Playlist { id } | Call::Like { id } if !valid_id(id) => Err("bad id".into()),
            Call::Search { query } => {
                *query = query.chars().filter(|c| !c.is_control()).collect::<String>().trim().to_string();
                if query.is_empty() || query.len() > 200 { Err("Type what to search for.".into()) } else { Ok(()) }
            }
            _ => Ok(()),
        }
    }
}

pub fn valid_id(id: &str) -> bool {
    (1..=128).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.')) && !id.starts_with('.')
}

/// The file formats that keep every sample.
pub fn lossless(codec: &str) -> bool {
    matches!(codec.to_ascii_lowercase().as_str(), "flac" | "alac" | "wav" | "aiff" | "aif" | "ape" | "wv" | "wavpack" | "tta" | "tak" | "dsf" | "dff")
        || codec.starts_with("pcm")
}

/// `server://<server>/<song>` in its two parts.
pub fn parse_path(path: &str) -> Option<(&str, &str)> {
    let (server, song) = path.strip_prefix("server://")?.split_once('/')?;
    (server.len() == 8 && server.bytes().all(|b| b.is_ascii_hexdigit()) && valid_id(song)).then_some((server, song))
}

// ---- requests ----

/// One client for the whole run: covers and pages come over a connection that's already open.
pub fn client() -> &'static reqwest::Client {
    static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
    CLIENT.get_or_init(|| reqwest::Client::builder().user_agent(crate::UA).timeout(Duration::from_secs(20)).build().expect("a plain HTTP client"))
}

const UNTRUSTED: &str = "This computer doesn't trust the server's certificate.";

/// What went wrong, without the address: it can carry the sign-in.
pub fn plain(e: reqwest::Error) -> String {
    if e.is_timeout() {
        return "The server took too long to answer.".into();
    }
    // a certificate the system doesn't trust is worth naming: "error sending request" says nothing
    let mut why: Option<&dyn std::error::Error> = std::error::Error::source(&e);
    while let Some(w) = why {
        if w.to_string().to_ascii_lowercase().contains("certificate") {
            return UNTRUSTED.into();
        }
        why = w.source();
    }
    if e.is_connect() {
        return "The server isn't answering. Is it on, and are its address and port right?".into();
    }
    format!("Can't reach the server: {}", e.without_url())
}

// ---- signing in ----

/// The addresses to try for what was typed. Without a scheme https:// goes first: a password shouldn't travel in the
/// clear to a server that has TLS. A path is kept, for servers behind a reverse proxy.
pub fn addresses(typed: &str) -> Result<Vec<String>, String> {
    let s = typed.trim();
    let full: Vec<String> = if s.contains("://") { vec![s.into()] } else { vec![format!("https://{s}"), format!("http://{s}")] };
    full.iter()
        .map(|f| {
            let u = url::Url::parse(f).map_err(|_| "That isn't a server address.".to_string())?;
            if !matches!(u.scheme(), "http" | "https") || u.host_str().is_none() || u.query().is_some() || u.fragment().is_some() || !u.username().is_empty() {
                return Err("Use an address like https://music.example.com or 192.168.1.5:4533.".into());
            }
            // the web page's own address, as copied from the browser
            Ok(u.as_str().trim_end_matches('/').trim_end_matches("/web").trim_end_matches("/app").trim_end_matches('/').to_string())
        })
        .collect()
}

/// A server that answered: what it is, where, and what it calls itself.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Found {
    pub kind: Kind,
    pub address: String,
    pub name: String,
}

/// Which of the addresses has a server Qistara knows. Nothing of yours is sent.
async fn find(typed: &str) -> Result<Found, String> {
    let mut last = String::new();
    for address in addresses(typed)? {
        // each kind is asked what it answers without a sign-in
        match jellyfin::who(&address).await {
            Ok(Some(name)) => return Ok(Found { kind: Kind::Jellyfin, address, name }),
            Ok(None) => {}
            // it has TLS, but nothing vouches for it: falling back to http:// would be worse
            Err(e) if e == UNTRUSTED => return Err(e),
            // nothing listens there: the other question would wait just as long
            Err(e) => {
                last = e;
                continue;
            }
        }
        if let Ok(Some(name)) = subsonic::who(&address).await {
            return Ok(Found { kind: Kind::Subsonic, address, name });
        }
        last = "There's no Navidrome, Subsonic or Jellyfin server at that address.".into();
    }
    Err(last)
}

fn list(lib: &Lib) -> Vec<Server> {
    lib.kv_get(LIST).ok().flatten().and_then(|v| serde_json::from_str(&v).ok()).unwrap_or_default()
}

/// The one server from before there could be several joins the list.
fn carry_over(lib: &Lib) -> Option<()> {
    #[derive(Serialize, Deserialize)]
    struct Old {
        server: String,
        user: String,
        password: String,
    }
    if lib.kv_get(LIST).ok()?.is_some() {
        return None;
    }
    let old: Old = crate::keys::load(BEFORE)?;
    let s = Server { id: random(4).ok()?, kind: Kind::Subsonic, address: old.server, user: old.user, name: String::new(), account: String::new(), device: String::new() };
    // (not kept: the old entry stays, for the next start)
    keep(&s.id, &old.password).then_some(())?;
    save(lib, &[s]).ok()
}

fn save(lib: &Lib, all: &[Server]) -> Result<(), String> {
    lib.kv_set(LIST, &serde_json::to_string(all).map_err(|e| e.to_string())?)
}

/// `n` random bytes, in hex.
pub fn random(n: usize) -> Result<String, String> {
    let mut b = vec![0u8; n];
    getrandom::fill(&mut b).map_err(|e| e.to_string())?;
    Ok(b.iter().map(|x| format!("{x:02x}")).collect())
}

/// Sign-ins read from the OS store once: a page of covers would otherwise ask it sixty times.
static SECRETS: Mutex<BTreeMap<String, String>> = Mutex::new(BTreeMap::new());

fn entry(id: &str) -> String {
    format!("Qistara Server {id}")
}

/// Keeps a sign-in for this run, and in the OS store for the next ones. False: there's no store (a Linux desktop without a
/// keyring), so it's asked for again next time.
fn keep(id: &str, secret: &str) -> bool {
    SECRETS.lock().unwrap_or_else(|e| e.into_inner()).insert(id.into(), secret.into());
    crate::keys::store(&entry(id), &secret).inspect_err(|e| log::warn!("a sign-in can't be kept: {e}")).is_ok()
}

fn secret(id: &str) -> Option<String> {
    let mut held = SECRETS.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(s) = held.get(id) {
        return Some(s.clone());
    }
    let s: String = crate::keys::load(&entry(id))?;
    held.insert(id.into(), s.clone());
    Some(s)
}

pub fn login(lib: &Lib, id: &str) -> Result<Login, String> {
    let server = list(lib).into_iter().find(|s| s.id == id).ok_or("You're not signed in to this song's server any more.")?;
    let secret = secret(id).ok_or("Sign in to this server again.")?;
    Ok(Login { server, secret })
}

/// Puts a server in the list, or updates the one it was signed in to before (`again`, or the same user there).
fn add(lib: &Lib, mut new: Server, secret: &str, again: Option<&str>) -> Result<Shown, String> {
    let mut all = list(lib);
    let same = |s: &&mut Server| again == Some(s.id.as_str()) || (s.kind == new.kind && s.address == new.address && s.user == new.user);
    if let Some(was) = all.iter_mut().find(same) {
        new.id = was.id.clone();
        // the name you gave it stays
        if !was.name.is_empty() {
            new.name = was.name.clone();
        }
        *was = new.clone();
    } else {
        all.push(new.clone());
    }
    let kept = keep(&new.id, secret);
    save(lib, &all)?;
    Ok(Shown { server: new, ready: true, kept })
}

#[tauri::command(async)]
pub fn server_list(lib: State<Lib>) -> Vec<Shown> {
    carry_over(&lib);
    list(&lib).into_iter().map(|server| Shown { ready: secret(&server.id).is_some(), server, kept: true }).collect()
}

/// Looks at an address before you sign in: what kind of server is there.
#[tauri::command]
pub async fn server_find(address: String) -> Result<Found, String> {
    find(&address).await
}

/// Signs in with a name and password. `again`: the server in the list this is for (a changed address or password).
#[tauri::command]
pub async fn server_connect(lib: State<'_, Lib>, address: String, user: String, password: String, again: Option<String>) -> Result<Shown, String> {
    let user = user.trim().to_string();
    if user.is_empty() {
        return Err("Enter your user name.".into());
    }
    let f = find(&address).await?;
    // signed in before: the same device, so the token it had is replaced rather than left behind
    let device = list(&lib).into_iter().find(|s| s.address == f.address && s.user == user).map(|s| s.device).filter(|d| !d.is_empty());
    let mut server = Server { id: random(4)?, kind: f.kind, address: f.address, user, name: f.name, account: String::new(), device: device.map_or_else(|| random(8), Ok)? };
    let secret = match f.kind {
        Kind::Jellyfin => {
            let s = jellyfin::sign_in(&server.address, &server.user, &password, &server.device).await?;
            (server.user, server.account) = (s.user, s.account);
            s.token
        }
        Kind::Subsonic => {
            subsonic::sign_in(&server.address, &server.user, &password).await?;
            password
        }
    };
    add(&lib, server, &secret, again.as_deref())
}

/// A Quick Connect code waiting for you to type it where you're already signed in: the server, the code's secret half and
/// the device it's for.
static WAITING: Mutex<Option<(Found, String, String)>> = Mutex::new(None);

/// Asks a Jellyfin server for a Quick Connect code.
#[tauri::command]
pub async fn server_quick_begin(address: String) -> Result<String, String> {
    let f = find(&address).await?;
    if f.kind != Kind::Jellyfin {
        return Err("Only Jellyfin has Quick Connect. Sign in with your password.".into());
    }
    let device = random(8)?;
    let (code, secret) = jellyfin::quick_begin(&f.address, &device).await?;
    *WAITING.lock().unwrap_or_else(|e| e.into_inner()) = Some((f, secret, device));
    Ok(code)
}

/// Whether the code was typed in: the server, once it was.
#[tauri::command]
pub async fn server_quick_check(lib: State<'_, Lib>) -> Result<Option<Shown>, String> {
    let (f, wait, device) = WAITING.lock().unwrap_or_else(|e| e.into_inner()).clone().ok_or("Ask for a new code.")?;
    let Some(s) = jellyfin::quick_check(&f.address, &wait, &device).await? else { return Ok(None) };
    // (another code may have been asked for meanwhile)
    let mut held = WAITING.lock().unwrap_or_else(|e| e.into_inner());
    if held.as_ref().is_some_and(|(_, w, _)| *w == wait) {
        *held = None;
    }
    drop(held);
    let server = Server { id: random(4)?, kind: f.kind, address: f.address, user: s.user, name: f.name, account: s.account, device };
    add(&lib, server, &s.token, None).map(Some)
}

#[tauri::command(async)]
pub fn server_rename(lib: State<Lib>, id: String, name: String) -> Result<(), String> {
    let mut all = list(&lib);
    let s = all.iter_mut().find(|s| s.id == id).ok_or("That server isn't in the list.")?;
    s.name = name.chars().filter(|c| !c.is_control()).take(60).collect::<String>().trim().to_string();
    save(&lib, &all)
}

/// Signs out: the sign-in is deleted here, and Jellyfin is told to forget its token.
#[tauri::command]
pub async fn server_forget(lib: State<'_, Lib>, id: String) -> Result<(), String> {
    if let Ok(l) = login(&lib, &id)
        && l.server.kind == Kind::Jellyfin
    {
        jellyfin::sign_out(&l).await;
    }
    let mut all = list(&lib);
    let gone: Vec<Server> = all.extract_if(.., |s| s.id == id).collect();
    crate::keys::forget(&entry(&id))?;
    SECRETS.lock().unwrap_or_else(|e| e.into_inner()).remove(&id);
    if gone.iter().any(|s| s.kind == Kind::Subsonic) && !all.iter().any(|s| s.kind == Kind::Subsonic) {
        crate::keys::forget(BEFORE)?;
    }
    save(&lib, &all)
}

// ---- browsing and playing ----

#[tauri::command]
pub async fn server_call(lib: State<'_, Lib>, id: String, mut call: Call) -> Result<Page, String> {
    call.check()?;
    let l = login(&lib, &id)?;
    match l.server.kind {
        Kind::Subsonic => subsonic::call(&l, &call).await,
        Kind::Jellyfin => jellyfin::call(&l, &call).await,
    }
}

/// Where mpv gets a song.
#[tauri::command(async)]
pub fn server_stream(lib: State<Lib>, path: String) -> Result<String, String> {
    address(&lib, &path)
}

/// The signed address of a song's file, as the server stores it: a FLAC stays bit-perfect.
pub fn address(lib: &Lib, path: &str) -> Result<String, String> {
    let (server, song) = parse_path(path).ok_or("not a server song")?;
    let l = login(lib, server)?;
    match l.server.kind {
        Kind::Subsonic => subsonic::stream(&l, song),
        Kind::Jellyfin => jellyfin::stream(&l, song),
    }
}

/// Loves a song on its server, or stops.
#[tauri::command]
pub async fn server_love(lib: State<'_, Lib>, path: String, on: bool) -> Result<(), String> {
    let (server, song) = parse_path(&path).ok_or("not a server song")?;
    let l = login(&lib, server)?;
    match l.server.kind {
        Kind::Subsonic => subsonic::love(&l, song, on).await,
        Kind::Jellyfin => jellyfin::love(&l, song, on).await,
    }
}

/// Tells the server a song was heard, for its own play counts.
#[tauri::command]
pub async fn server_heard(lib: State<'_, Lib>, path: String) -> Result<(), String> {
    let (server, song) = parse_path(&path).ok_or("not a server song")?;
    let l = login(&lib, server)?;
    match l.server.kind {
        Kind::Subsonic => subsonic::heard(&l, song).await,
        Kind::Jellyfin => jellyfin::heard(&l, song).await,
    }
}

/// A song's lyrics on its server, as LRC ("" when it has none).
pub async fn lyrics(lib: &Lib, path: &str, artist: &str, title: &str) -> Result<String, String> {
    let (server, song) = parse_path(path).ok_or("not a server song")?;
    let l = login(lib, server)?;
    match l.server.kind {
        Kind::Subsonic => subsonic::lyrics(&l, song, artist, title).await,
        Kind::Jellyfin => jellyfin::lyrics(&l, song).await,
    }
}

/// A cover the page knows as `server:<server>/<cover id>`: its file in streaming/art, fetched the first time.
/// `size`: the longest side it's wanted at.
pub async fn cover(lib: &Lib, art: &str, size: u32) -> Option<std::path::PathBuf> {
    let (server, cover) = art.strip_prefix("server:")?.split_once('/')?;
    if !valid_id(cover) {
        return None;
    }
    let mut h = std::hash::DefaultHasher::new();
    std::hash::Hash::hash(&(server, cover, size), &mut h);
    let key = std::hash::Hasher::finish(&h);
    let name = format!("s{key:016x}.jpg");
    let file = lib.stream_art.dir.join(&name);
    if file.is_file() {
        return Some(file);
    }
    // a home server is asked for six at a time, not for a page of sixty; someone may have fetched this one meanwhile
    static TURNS: [tauri::async_runtime::Mutex<()>; 6] = [const { tauri::async_runtime::Mutex::const_new(()) }; 6];
    let _turn = TURNS[(key % 6) as usize].lock().await;
    if file.is_file() {
        return Some(file);
    }
    let l = login(lib, server).ok()?;
    let url = match l.server.kind {
        Kind::Subsonic => subsonic::cover(&l, cover, size).ok()?,
        Kind::Jellyfin => jellyfin::cover(&l, cover, size)?,
    };
    let r = client().get(url).send().await.ok()?.error_for_status().ok()?;
    let bytes = r.bytes().await.ok().filter(|b| b.len() <= 20 << 20)?;
    let dir = lib.stream_art.dir.clone();
    tauri::async_runtime::spawn_blocking(move || crate::scan::Art::new(dir).save(&name, &bytes, size).then_some(file)).await.ok()?
}

/// The page asks for a cover by that name: the "stream:<name>" it can show.
#[tauri::command]
pub async fn server_cover(lib: State<'_, Lib>, art: String) -> Result<Option<String>, String> {
    Ok(cover(&lib, &art, 400).await.and_then(|f| Some(format!("stream:{}", f.file_name()?.to_str()?))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tries_https_first_when_no_scheme_was_typed() {
        assert_eq!(addresses("192.168.1.5:4533").unwrap(), ["https://192.168.1.5:4533", "http://192.168.1.5:4533"]);
        assert_eq!(addresses(" https://music.example.com/navidrome/ ").unwrap(), ["https://music.example.com/navidrome"]);
        // copied from the browser, with the web page's own part
        assert_eq!(addresses("http://nas:8096/web/").unwrap(), ["http://nas:8096"]);
        assert_eq!(addresses("https://m.example.com/app").unwrap(), ["https://m.example.com"]);
        for bad in ["ftp://x.org", "https://user:pw@x.org", "https://x.org/?a=1", "", "http://"] {
            assert!(addresses(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_song_path_names_a_server_and_a_song_only() {
        assert_eq!(parse_path("server://0a1b2c3d/tr-42"), Some(("0a1b2c3d", "tr-42")));
        for bad in ["server://0a1b2c3d/", "server://0a1b2c3d/../x", "server://nas/1", "server://0a1b2c3d/a?t=1", "https://x/1", "server://0a1b2c3d/a/b"] {
            assert_eq!(parse_path(bad), None, "{bad}");
        }
        assert!(!valid_id("..") && !valid_id("a&u=admin") && valid_id("al-3f9c_65f0a1b2"));
    }

    #[test]
    fn checks_what_the_page_asks_for() {
        let mut c: Call = serde_json::from_str(r#"{"call":"albums","sort":"newest","offset":60}"#).unwrap();
        assert!(c.check().is_ok() && matches!(c, Call::Albums { sort: Sort::Newest, offset: 60 }));
        let mut c: Call = serde_json::from_str(r#"{"call":"search","query":" halcyon\n"}"#).unwrap();
        assert!(c.check().is_ok() && matches!(&c, Call::Search { query } if query == "halcyon"));
        for bad in [r#"{"call":"album","id":"../../x"}"#, r#"{"call":"search","query":"  "}"#, r#"{"call":"like","id":""}"#] {
            assert!(serde_json::from_str::<Call>(bad).unwrap().check().is_err(), "{bad}");
        }
        assert!(serde_json::from_str::<Call>(r#"{"call":"delete","id":"1"}"#).is_err());
    }

    /// Everything the page does, against real servers:
    /// `QISTARA_JELLYFIN='127.0.0.1:8096|name|password' QISTARA_SUBSONIC='127.0.0.1:4533|name|password' cargo test real_servers -- --ignored --nocapture`
    #[test]
    #[ignore = "needs a Jellyfin or Subsonic server"]
    fn real_servers() {
        for (var, kind) in [("QISTARA_JELLYFIN", Kind::Jellyfin), ("QISTARA_SUBSONIC", Kind::Subsonic)] {
            let Ok(v) = std::env::var(var) else { continue };
            let [address, user, password] = v.split('|').collect::<Vec<_>>()[..] else { panic!("{var}: address|name|password") };
            tauri::async_runtime::block_on(async {
                let f = find(address).await.unwrap();
                println!("{f:?}");
                assert_eq!(f.kind, kind);
                let device = &random(8).unwrap();
                let mut server = Server { id: "0a1b2c3d".into(), kind, address: f.address.clone(), user: user.into(), name: f.name, account: String::new(), device: device.clone() };
                let secret = if kind == Kind::Jellyfin {
                    assert_eq!(jellyfin::sign_in(&f.address, user, "wrong", device).await.err().as_deref(), Some("Wrong user name or password."));
                    let s = jellyfin::sign_in(&f.address, user, password, device).await.unwrap();
                    (server.user, server.account) = (s.user, s.account);
                    let other = &random(8).unwrap();
                    let (code, wait) = jellyfin::quick_begin(&f.address, other).await.unwrap();
                    assert!(code.len() == 6 && jellyfin::quick_check(&f.address, &wait, other).await.unwrap().is_none());
                    // approved the way you would in Jellyfin's own page
                    let ok = client().post(format!("{}/QuickConnect/Authorize?code={code}", f.address)).header("Authorization", format!("MediaBrowser Client=\"t\", Device=\"t\", DeviceId=\"t\", Version=\"1\", Token=\"{}\"", s.token)).send().await.unwrap();
                    assert!(ok.status().is_success());
                    let q = jellyfin::quick_check(&f.address, &wait, other).await.unwrap().expect("signed in by its code");
                    assert_eq!(q.user, server.user);
                    s.token
                } else {
                    assert_eq!(subsonic::sign_in(&f.address, user, "wrong").await.unwrap_err(), "Wrong user name or password.");
                    subsonic::sign_in(&f.address, user, password).await.unwrap();
                    password.into()
                };
                let l = Login { server, secret };
                let ask = async |c: Call| if kind == Kind::Jellyfin { jellyfin::call(&l, &c).await } else { subsonic::call(&l, &c).await };
                for sort in [Sort::Newest, Sort::Name, Sort::Played, Sort::Recent, Sort::Loved] {
                    let p = ask(Call::Albums { sort, offset: 0 }).await.unwrap();
                    println!("{sort:?}: {}", p.cards.iter().map(|c| format!("{} by {} ({:?}, {:?})", c.title, c.by, c.year, c.count)).collect::<Vec<_>>().join("; "));
                }
                let albums = ask(Call::Albums { sort: Sort::Name, offset: 0 }).await.unwrap().cards;
                let artists = ask(Call::Artists).await.unwrap().cards;
                println!("artists: {:?}", artists.iter().map(|a| &a.title).collect::<Vec<_>>());
                let album = ask(Call::Album { id: albums.iter().find(|a| a.title == "Nightfall").unwrap().id.clone() }).await.unwrap();
                println!("album: {:?}\n  {}", album.about, album.songs.iter().map(|s| format!("{:?} {} [{} {:?} {:?}] {}s", s.track, s.title, s.codec, s.sample_rate, s.bit_depth, s.duration)).collect::<Vec<_>>().join("\n  "));
                let artist = ask(Call::Artist { id: artists[0].id.clone() }).await.unwrap();
                println!("artist: {} albums, {} songs", artist.cards.len(), artist.songs.len());
                let found = ask(Call::Search { query: "low".into() }).await.unwrap();
                println!("search: {:?} {:?}", found.songs.iter().map(|s| &s.title).collect::<Vec<_>>(), found.cards.iter().map(|c| &c.title).collect::<Vec<_>>());
                println!("like: {}, random: {}, playlists: {}", ask(Call::Like { id: album.songs[0].id.clone() }).await.unwrap().songs.len(), ask(Call::Random).await.unwrap().songs.len(), ask(Call::Playlists).await.unwrap().cards.len());
                let song = album.songs[0].id.clone();
                let url = if kind == Kind::Jellyfin { jellyfin::stream(&l, &song) } else { subsonic::stream(&l, &song) }.unwrap();
                let r = client().get(url).send().await.unwrap();
                let (status, bytes) = (r.status(), r.bytes().await.unwrap());
                assert!(status.is_success() && bytes.starts_with(b"fLaC"), "the file itself: {status}");
                let art = album.songs[0].cover.clone().unwrap();
                let url = if kind == Kind::Jellyfin { jellyfin::cover(&l, &art, 400).unwrap() } else { subsonic::cover(&l, &art, 400).unwrap() };
                assert!(image::load_from_memory(&client().get(url).send().await.unwrap().bytes().await.unwrap()).is_ok(), "a cover");
                println!("lyrics: {:?}", if kind == Kind::Jellyfin { jellyfin::lyrics(&l, &song).await } else { subsonic::lyrics(&l, &song, "Marlow", "Paper Lanterns").await });
                for on in [true, false] {
                    if kind == Kind::Jellyfin { jellyfin::love(&l, &song, on).await } else { subsonic::love(&l, &song, on).await }.unwrap();
                    assert_eq!(ask(Call::Loved).await.unwrap().songs.iter().any(|s| s.id == song && s.loved), on, "loved: {on}");
                }
                if kind == Kind::Jellyfin { jellyfin::heard(&l, &song).await } else { subsonic::heard(&l, &song).await }.unwrap();
                assert_eq!(ask(Call::Albums { sort: Sort::Recent, offset: 0 }).await.unwrap().cards[0].title, "Nightfall", "what was heard is what was played last");
                if kind == Kind::Jellyfin {
                    jellyfin::sign_out(&l).await;
                    assert_eq!(ask(Call::Artists).await.unwrap_err(), "Sign in to this server again.");
                }
            });
        }
    }
}
