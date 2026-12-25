// Fast YouTube playback, the way Sonora does it (written for Qistara, none of its code): ask YouTube's player API
// for a video's sound and picture from a guest client whose stream addresses need no deciphering, check a new
// client's address with a two-byte read, keep it until shortly before it expires, and serve mpv from a loopback
// server that fetches it in ranges and asks again when YouTube refuses an address midway. The next songs and the one
// under the pointer are looked up and their first megabyte fetched ahead, so they start at once. yt-dlp (the user's
// sign-in included) is the fallback when the guest clients can't open a video. A client YouTube refuses twice is set
// aside, so a client that stops working costs two songs a little time, not every song.
//
// Only the video id and the client's description go to YouTube: no cookies, and the visitor id YouTube hands out
// is kept in memory for this run only. The server listens on 127.0.0.1, answers only Host: 127.0.0.1:<port> and a
// path with this run's random token, and fetches only https addresses on YouTube's video host.
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet, VecDeque};
use std::io::Write;
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tauri::async_runtime::block_on as rt;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_http::reqwest;

const PLAYER: &str = "https://www.youtube.com/youtubei/v1/player?prettyPrint=false";
/// The guest clients asked, in order: their stream addresses come signed, with nothing to decipher and no proof-of-
/// origin token. YouTube retires these from time to time (ANDROID_VR 1.65 and IOS were refused everywhere from
/// August 2026): yt-dlp's `INNERTUBE_CLIENTS` (extractor/youtube/_base.py) shows what works now.
const CLIENTS: [Client; 2] = [
    Client {
        name: "VISIONOS",
        id: "101",
        version: "1.02",
        user_agent: "Mozilla/5.0 (Macintosh; Intel Mac OS X 15_7_3) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Safari/605.1.15",
        device: &[("deviceMake", "Apple"), ("deviceModel", "RealityDevice17,1"), ("osName", "visionOS"), ("osVersion", "26.5.23O471")],
    },
    // for "made for kids" videos, which the first one doesn't get
    Client {
        name: "IOS_PRODUCER",
        id: "92",
        version: "0.147.945",
        user_agent: "com.google.ios.youtubeproducer/0.147.945 (iPhone16,2; U; CPU iOS 18_3_2 like Mac OS X;)",
        device: &[("deviceMake", "Apple"), ("deviceModel", "iPhone16,2"), ("osName", "iPhone"), ("osVersion", "18.3.2.22D82")],
    },
];
/// Where the client that worked last is kept (kv).
const CLIENT_KEY: &str = "ytClient";
/// Refused this often in a row, a client isn't asked again this run.
const SET_ASIDE: i8 = -2;
/// How much is fetched per request from YouTube's video host (it slows down long single reads).
const CHUNK: u64 = 1 << 20;
/// The same for a picture, which is some ten times bigger.
const PICTURE_CHUNK: u64 = 8 << 20;
/// What is fetched ahead for a song that will probably play next.
const AHEAD: usize = 1 << 20;
/// Streams kept; their read-ahead bytes stay within MAX_AHEAD in all.
const KEEP: usize = 64;
const MAX_AHEAD: usize = 16 << 20;
/// An address is used until this long before YouTube says it expires.
const MARGIN: u64 = 30 * 60;
/// Where an address is tried before it's used: deep in the file, where some clients' addresses stop working
/// after the first megabyte or so (and where a seek goes).
const PROBE_AT: u64 = 3 << 20;

struct Client {
    name: &'static str,
    id: &'static str,
    version: &'static str,
    user_agent: &'static str,
    device: &'static [(&'static str, &'static str)],
}

/// What is asked of a video: its sound, or its picture alone (mpv plays the two together, mpv.rs with_sound).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Part {
    Sound,
    Picture,
}
type Key = (String, Part);

/// How the page wants YouTube's streams: yt-dlp's sign-in, Premium sound, and the tallest picture.
#[derive(Deserialize, Clone, Debug, PartialEq)]
pub struct Want {
    cookies: Option<crate::ytdlp::Cookies>,
    premium: bool,
    height: u32,
}

impl Default for Want {
    fn default() -> Self {
        Self { cookies: None, premium: false, height: 1080 }
    }
}

/// What a video says about itself besides its streams.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct About {
    title: String,
    channel: String,
    duration: Option<f64>,
    captions: Vec<Caption>,
    /// (seconds, title)
    chapters: Vec<(u32, String)>,
    /// how much louder than YouTube's level (-14 LUFS) the sound is, in dB
    loudness: Option<f64>,
}

/// Captions a video carries: the track's name and language, and YouTube's address for them.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Caption {
    name: String,
    lang: String,
    #[serde(skip)]
    url: String,
}

/// One part of a video: where to fetch it and how.
#[derive(Clone, Debug, PartialEq)]
pub struct Stream {
    url: String,
    user_agent: String,
    mime: &'static str,
    len: Option<u64>,
    /// unix seconds; 0 when the address doesn't say
    expires: u64,
    /// which engine found it, for the log and Settings › Streaming › Test
    engine: &'static str,
    /// the guest client it came from (an index into CLIENTS); None from yt-dlp
    client: Option<usize>,
    /// YouTube's format number: a renewed address continues a song only when it's the same format and length
    itag: Option<u32>,
    ahead: Option<Arc<Vec<u8>>>,
    about: Arc<About>,
}

#[derive(Default)]
pub struct Engine {
    /// (port, token) once the server runs
    server: OnceLock<(u16, String)>,
    streams: Mutex<HashMap<Key, Stream>>,
    order: Mutex<VecDeque<Key>>,
    visitor: Mutex<Option<String>>,
    /// the client that worked last, in this run or the one before
    client: AtomicUsize,
    recalled: OnceLock<()>,
    warming: Mutex<HashSet<Key>>,
    /// what mpv is reading now (how many reads of each): never fetched ahead at the same time
    playing: Mutex<HashMap<Key, usize>>,
    /// what the page last asked with
    want: Mutex<Want>,
    /// one lookup per video at a time
    busy: Mutex<HashMap<String, Arc<tauri::async_runtime::Mutex<()>>>>,
    /// videos no engine could open lately, and why: asked again at once, they fail at once (mpv then plays them
    /// through its hook without waiting for the same lookups twice)
    failed: Mutex<HashMap<Key, (Instant, String)>>,
    /// what this run knows of each guest client: 1 its addresses work, 0 nothing yet, below that how often in a row
    /// they were refused (SET_ASIDE: not asked again)
    trust: Mutex<[i8; CLIENTS.len()]>,
}

/// How long a song that couldn't be opened isn't looked up again.
const FAILED_FOR: Duration = Duration::from_secs(30);

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// The `expire` a stream address carries (unix seconds).
fn expires(url: &str) -> u64 {
    url::Url::parse(url).ok().and_then(|u| u.query_pairs().find(|(k, _)| k == "expire").and_then(|(_, v)| v.parse().ok())).unwrap_or(0)
}

/// The `itag` (format number) a stream address carries.
fn itag(url: &str) -> Option<u32> {
    url::Url::parse(url).ok().and_then(|u| u.query_pairs().find(|(k, _)| k == "itag").and_then(|(_, v)| v.parse().ok()))
}

/// The same bytes: the same format and length (YouTube serves a format identically from any address).
fn same_file(a: &Stream, b: &Stream) -> bool {
    a.len.is_some() && a.len == b.len && a.itag == b.itag
}

/// The first byte a `Content-Range: bytes a-b/total` reply starts at.
pub fn range_start(content_range: &str) -> Option<u64> {
    content_range.trim().strip_prefix("bytes ")?.split('-').next()?.trim().parse().ok()
}

/// A reply is the bytes asked for from `at`: a 206 starting there, or (only from the start) the whole file.
fn fits(status: u16, content_range: Option<&str>, at: u64) -> bool {
    match status {
        206 => content_range.and_then(range_start) == Some(at),
        200 => at == 0,
        _ => false,
    }
}

fn fresh(s: &Stream) -> bool {
    s.expires == 0 || s.expires > now() + MARGIN
}

/// Only https addresses on YouTube's video host are ever fetched.
pub fn youtube_media(url: &str) -> bool {
    url::Url::parse(url).is_ok_and(|u| u.scheme() == "https" && u.host_str().is_some_and(|h| h.ends_with(".googlevideo.com")))
}

fn valid_id(id: &str) -> bool {
    id.len() == 11 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

fn body(c: &Client, id: &str, visitor: Option<&str>) -> Value {
    let mut client = json!({ "clientName": c.name, "clientVersion": c.version, "hl": "en", "gl": "US" });
    for (k, v) in c.device {
        client[*k] = json!(v);
    }
    if let Some(v) = visitor {
        client["visitorData"] = json!(v);
    }
    json!({ "context": { "client": client }, "videoId": id, "contentCheckOk": true, "racyCheckOk": true,
        "playbackContext": { "contentPlaybackContext": { "html5Preference": "HTML5_PREF_WANTS" } } })
}

/// Why a live stream isn't played from here: it has no fixed length. mpv's hook plays it (youtube.svelte.ts).
const LIVE: &str = "a live stream";

/// The formats in a player reply whose address is plain (not ciphered). Err says why there are none.
fn formats(reply: &Value) -> Result<impl Iterator<Item = &Value>, String> {
    let status = reply["playabilityStatus"]["status"].as_str().unwrap_or("");
    if status != "OK" {
        let why = reply["playabilityStatus"]["reason"].as_str().unwrap_or(status);
        return Err(format!("YouTube: {why}"));
    }
    if reply["videoDetails"]["isLive"].as_bool().unwrap_or(false) {
        return Err(LIVE.into());
    }
    let all = reply["streamingData"]["adaptiveFormats"].as_array().ok_or("YouTube sent no streams")?;
    Ok(all.iter().filter(|f| f["url"].as_str().is_some_and(youtube_media)))
}

type Found = (String, &'static str, Option<u64>);

fn found(f: &Value) -> Found {
    let mime = ["audio/mp4", "video/mp4", "video/webm"].into_iter().find(|m| f["mimeType"].as_str().is_some_and(|t| t.starts_with(m))).unwrap_or("audio/webm");
    (f["url"].as_str().unwrap_or_default().to_string(), mime, f["contentLength"].as_str().and_then(|n| n.parse().ok()))
}

/// The sound to play from a player reply: the best audio format, in the original language when a video has dubbed
/// tracks, without dynamic-range compression.
pub fn pick_audio(reply: &Value) -> Result<Found, String> {
    let audio = |f: &&Value| {
        f["mimeType"].as_str().is_some_and(|m| m.starts_with("audio/"))
            && !f["isDrc"].as_bool().unwrap_or(false)
            && f["audioTrack"]["audioIsDefault"].as_bool().unwrap_or(true)
    };
    let best = formats(reply)?.filter(audio).max_by_key(|f| f["bitrate"].as_u64().unwrap_or(0));
    best.map(found).ok_or_else(|| "no plain audio stream (this client would need deciphering)".into())
}

/// The picture to play: the sharpest up to `height` lines (the short side, so an upright video counts the same),
/// then the most frames; H.264 before VP9 before AV1, because every graphics chip decodes it. HDR only when that's
/// all there is.
pub fn pick_video(reply: &Value, height: u32) -> Result<Found, String> {
    let lines = |f: &Value| f["height"].as_u64().unwrap_or(0).min(f["width"].as_u64().unwrap_or(u64::MAX));
    let codec = |f: &Value| {
        let t = f["mimeType"].as_str().unwrap_or("");
        if t.contains("avc1") { 3 } else if t.contains("vp9") || t.contains("vp09.00") { 2 } else { 1 }
    };
    let video: Vec<&Value> = formats(reply)?.filter(|f| f["mimeType"].as_str().is_some_and(|m| m.starts_with("video/"))).collect();
    let hdr = |f: &Value| f["qualityLabel"].as_str().is_some_and(|q| q.contains("HDR"));
    let fits = video.iter().filter(|f| lines(f) <= height as u64).max_by_key(|f| (!hdr(f), lines(f), f["fps"].as_u64().unwrap_or(0), codec(f), f["bitrate"].as_u64().unwrap_or(0)));
    fits.or_else(|| video.iter().min_by_key(|f| lines(f))).map(|f| found(f)).ok_or_else(|| "no plain picture stream".into())
}

/// Chapters written in a video's description, as YouTube reads them: a line per chapter starting with its time, the
/// first at 0:00, at least three, in order.
pub fn chapters_in(description: &str) -> Vec<(u32, String)> {
    let at = |line: &str| -> Option<(u32, String)> {
        let line = line.trim_start_matches(|c: char| c.is_whitespace() || "-–—•*►▶([".contains(c));
        let (time, title) = line.split_at(line.find(|c: char| !c.is_ascii_digit() && c != ':')?);
        let title = title.trim_matches(|c: char| c.is_whitespace() || "-–—•*:|)]".contains(c));
        (!title.is_empty()).then_some((crate::ytmusic::seconds(time)? as u32, title.chars().take(200).collect()))
    };
    let all: Vec<(u32, String)> = description.lines().filter_map(at).collect();
    let ok = all.len() >= 3 && all[0].0 == 0 && all.windows(2).all(|w| w[0].0 < w[1].0);
    if ok { all } else { Vec::new() }
}

/// Chapters as an ffmetadata file, which mpv reads (`chapters-file`).
fn ffmetadata(chapters: &[(u32, String)]) -> String {
    let clean = |t: &str| t.chars().filter(|c| !c.is_control()).flat_map(|c| if "=;#\\".contains(c) { vec!['\\', c] } else { vec![c] }).collect::<String>();
    let one = |(i, (at, title)): (usize, &(u32, String))| {
        let end = chapters.get(i + 1).map_or(at + 1, |n| n.0);
        format!("[CHAPTER]\nTIMEBASE=1/1\nSTART={at}\nEND={end}\ntitle={}\n", clean(title))
    };
    format!(";FFMETADATA1\n{}", chapters.iter().enumerate().map(one).collect::<String>())
}

/// Only YouTube's own caption addresses are fetched.
fn youtube_captions(url: &str) -> bool {
    url::Url::parse(url).is_ok_and(|u| u.scheme() == "https" && u.host_str() == Some("www.youtube.com") && u.path() == "/api/timedtext")
}

/// The captions and chapters in a player reply; people's captions come before YouTube's automatic ones.
fn about(reply: &Value) -> About {
    let tracks = reply["captions"]["playerCaptionsTracklistRenderer"]["captionTracks"].as_array();
    let auto = |t: &&Value| t["kind"] == "asr";
    let mut tracks: Vec<&Value> = tracks.into_iter().flatten().collect();
    tracks.sort_by_key(auto);
    let name = |n: &Value| n["simpleText"].as_str().map(str::to_owned).unwrap_or_else(|| n["runs"].as_array().into_iter().flatten().filter_map(|r| r["text"].as_str()).collect());
    let caption = |t: &Value| {
        let mut url = url::Url::parse(t["baseUrl"].as_str()?).ok()?;
        let rest: Vec<(String, String)> = url.query_pairs().filter(|(k, _)| k != "fmt").map(|(k, v)| (k.into(), v.into())).collect();
        url.query_pairs_mut().clear().extend_pairs(rest).append_pair("fmt", "vtt");
        Some(Caption { name: name(&t["name"]), lang: t["languageCode"].as_str()?.to_string(), url: url.into() }).filter(|c| youtube_captions(&c.url))
    };
    let d = &reply["videoDetails"];
    About {
        title: d["title"].as_str().unwrap_or_default().to_string(),
        channel: d["author"].as_str().unwrap_or_default().trim_end_matches(" - Topic").to_string(),
        duration: d["lengthSeconds"].as_str().and_then(|n| n.parse().ok()),
        captions: tracks.into_iter().filter_map(caption).collect(),
        chapters: chapters_in(d["shortDescription"].as_str().unwrap_or("")),
        loudness: reply["playerConfig"]["audioConfig"]["loudnessDb"].as_f64(),
    }
}

/// The visitor id in YouTube's sw.js_data reply (a base64 "Cg…" string), for a client YouTube wants one from.
pub fn visitor_in(text: &str) -> Option<String> {
    text.split('"').find(|t| t.starts_with("Cg") && (20..=80).contains(&t.len()) && t.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_%=".contains(&b))).map(str::to_owned)
}

/// One client for the whole run, so reads from YouTube's video host reuse their connection. YouTube's video
/// host often sends a range on to another of its servers: redirects are followed there only (https, at most 5).
fn http() -> &'static reqwest::Client {
    static HTTP: OnceLock<reqwest::Client> = OnceLock::new();
    HTTP.get_or_init(|| {
        let policy = reqwest::redirect::Policy::custom(|a| {
            let to = a.url().as_str();
            // (the tests stand in for YouTube on this machine)
            if a.previous().len() < 5 && (youtube_media(to) || (cfg!(test) && to.starts_with("http://127.0.0.1:"))) { a.follow() } else { a.stop() }
        });
        reqwest::Client::builder()
            .redirect(policy)
            .connect_timeout(Duration::from_secs(10))
            .read_timeout(Duration::from_secs(20))
            .build()
            .unwrap_or_default()
    })
}

impl Engine {
    async fn visitor(&self) -> Option<String> {
        if let Some(v) = self.visitor.lock().unwrap().clone() {
            return Some(v);
        }
        let r = http().get("https://www.youtube.com/sw.js_data").header("User-Agent", CLIENTS[0].user_agent).send().await.ok()?;
        let v = visitor_in(&r.text().await.ok()?)?;
        *self.visitor.lock().unwrap() = Some(v.clone());
        Some(v)
    }

    async fn ask(&self, c: &Client, id: &str, visitor: Option<&str>) -> Result<Value, String> {
        let mut req = http()
            .post(PLAYER)
            .timeout(Duration::from_secs(10))
            .header("Content-Type", "application/json")
            .header("User-Agent", c.user_agent)
            .header("X-YouTube-Client-Name", c.id)
            .header("X-YouTube-Client-Version", c.version)
            .header("Origin", "https://www.youtube.com");
        if let Some(v) = visitor {
            req = req.header("X-Goog-Visitor-Id", v);
        }
        let r = req.body(body(c, id, visitor).to_string()).send().await.map_err(|e| format!("network: {}", e.without_url()))?;
        if !r.status().is_success() {
            return Err(format!("YouTube answered {}", r.status().as_u16()));
        }
        serde_json::from_str(&r.text().await.map_err(|e| e.to_string())?).map_err(|_| "unexpected reply".to_string())
    }

    /// One guest client: the part asked for from its reply (asked again with a visitor id when YouTube wants one),
    /// and the other part when that's there too, so a video needs one lookup.
    async fn guest(&self, i: usize, id: &str, part: Part, height: u32) -> Result<(Stream, Option<Stream>), String> {
        let c = &CLIENTS[i];
        let known = self.visitor.lock().unwrap().clone();
        let mut reply = self.ask(c, id, known.as_deref()).await?;
        if formats(&reply).err().is_some_and(|e| e != LIVE) && known.is_none()
            && let Some(v) = self.visitor().await {
                reply = self.ask(c, id, Some(&v)).await?;
            }
        if let Some(v) = reply["responseContext"]["visitorData"].as_str().and_then(|v| visitor_in(&format!("\"{v}\""))) {
            self.visitor.lock().unwrap().get_or_insert(v);
        }
        let about = Arc::new(about(&reply));
        let stream = |(url, mime, len): Found| Stream { expires: expires(&url), itag: itag(&url), url, user_agent: c.user_agent.into(), mime, len, engine: c.name, client: Some(i), ahead: None, about: about.clone() };
        let (sound, picture) = (pick_audio(&reply).map(stream), pick_video(&reply, height).map(stream));
        match part {
            Part::Sound => Ok((sound?, picture.ok())),
            Part::Picture => Ok((picture?, sound.ok())),
        }
    }

    /// Whether a guest client's address can be used. One from a client whose addresses worked this run is taken as it
    /// is (if YouTube refuses it after all, `serve` asks again); another is tried deep in the file first.
    async fn usable(&self, i: usize, s: &Stream) -> Result<bool, String> {
        if self.trust.lock().unwrap()[i] > 0 {
            return Ok(true);
        }
        let ok = probe(s).await?;
        if ok {
            self.trust.lock().unwrap()[i] = 1;
        } else {
            self.refused(i);
        }
        Ok(ok)
    }

    /// YouTube refused this client's address where it was tried.
    fn refused(&self, i: usize) {
        let mut trust = self.trust.lock().unwrap();
        trust[i] = trust[i].min(0) - 1;
        if trust[i] == SET_ASIDE {
            log::warn!("stream: YouTube refuses {}'s addresses; using the others for this run", CLIENTS[i].name);
        }
    }

    /// YouTube refused an address midway. The first time it may just have expired, or the computer moved to another
    /// network: the client's next address is tried deep in the file again. Refused `again`, the client is set aside.
    fn refused_midway(&self, s: &Stream, again: bool) {
        let Some(i) = s.client else { return };
        let mut trust = self.trust.lock().unwrap();
        trust[i] = if again { SET_ASIDE } else { trust[i].min(0) };
        if again {
            log::warn!("stream: {}'s addresses stop midway; using the others for this run", CLIENTS[i].name);
        }
    }

    /// The level Sound Check plays a YouTube song at: as loud as your files' ReplayGain makes them (-18 LUFS). Only
    /// ever quieter, so nothing clips. None when YouTube didn't say how loud the song is.
    pub fn level(&self, id: &str) -> Option<f64> {
        self.about(id).loudness.map(|loud| (-4.0 - loud).clamp(-24.0, 0.0))
    }

    /// The first lookup of a run asks the client that worked last time first: one YouTube has stopped answering would
    /// hold up the first song every time.
    fn recall(&self, app: &AppHandle) {
        self.recalled.get_or_init(|| {
            let last = app.state::<crate::Lib>().kv_get(CLIENT_KEY).ok().flatten();
            if let Some(i) = CLIENTS.iter().position(|c| last.as_deref() == Some(c.name)) {
                self.client.store(i, SeqCst);
            }
        });
    }

    /// The guest clients to ask, the one that worked last first, without those set aside.
    fn clients(&self) -> Vec<usize> {
        let first = self.client.load(SeqCst) % CLIENTS.len();
        let trust = *self.trust.lock().unwrap();
        (0..CLIENTS.len()).map(|n| (first + n) % CLIENTS.len()).filter(|&i| trust[i] > SET_ASIDE).collect()
    }

    /// One part of a video: the guest clients, then yt-dlp with the user's sign-in. For Premium sound with a sign-in,
    /// yt-dlp is asked first. The other part, found on the way, is kept.
    async fn resolve(&self, app: &AppHandle, id: &str, part: Part) -> Result<Stream, String> {
        let started = Instant::now();
        self.recall(app);
        let want = self.want.lock().unwrap().clone();
        let premium = want.premium && want.cookies.is_some();
        let other = if part == Part::Sound { Part::Picture } else { Part::Sound };
        let mut why = Vec::new();
        if premium && part == Part::Sound {
            match with_ytdlp(app, id, part, &want).await {
                Ok((s, _)) => {
                    log::info!("stream {id}: yt-dlp (Premium quality) in {} ms", started.elapsed().as_millis());
                    return Ok(s);
                }
                Err(e) => why.push(format!("yt-dlp: {e}")),
            }
        }
        for i in self.clients() {
            let e = match self.guest(i, id, part, want.height).await {
                Ok((s, too)) => match self.usable(i, &s).await {
                    Ok(true) => {
                        if self.client.swap(i, SeqCst) != i {
                            let _ = app.state::<crate::Lib>().kv_set(CLIENT_KEY, CLIENTS[i].name);
                        }
                        let before = if why.is_empty() { String::new() } else { format!(" ({})", why.join("; ")) };
                        log::info!("stream {id}: {} in {} ms{before}", s.engine, started.elapsed().as_millis());
                        if let Some(o) = too.filter(|_| !(premium && other == Part::Sound) && self.cached(id, other).is_none()) {
                            self.keep(id, other, o);
                        }
                        return Ok(s);
                    }
                    Ok(false) => "address refused deep in the file".into(),
                    Err(e) => e,
                },
                // no client or yt-dlp lookup changes that: mpv's hook plays it
                Err(e) if e == LIVE => return Err(e),
                Err(e) => e,
            };
            why.push(format!("{}: {e}", CLIENTS[i].name));
        }
        if !(premium && part == Part::Sound) {
            match with_ytdlp(app, id, part, &want).await {
                Ok((s, too)) => {
                    log::info!("stream {id}: yt-dlp in {} ms ({})", started.elapsed().as_millis(), why.join("; "));
                    if let Some(o) = too {
                        self.keep(id, other, o);
                    }
                    return Ok(s);
                }
                Err(e) => why.push(format!("yt-dlp: {e}")),
            }
        }
        let why = why.join("; ");
        log::warn!("stream {id} failed: {why}");
        Err(why)
    }

    /// The sign-in and quality the page asks with; a change drops what was found with the old ones.
    fn ask_with(&self, new: Want) {
        let mut want = self.want.lock().unwrap();
        if *want != new {
            *want = new;
            drop(want);
            self.forget_all();
        }
    }

    /// Everything found so far, and every failure, is forgotten (a sign-in or a quality change).
    pub fn forget_all(&self) {
        self.streams.lock().unwrap().clear();
        self.order.lock().unwrap().clear();
        self.failed.lock().unwrap().clear();
    }

    fn cached(&self, id: &str, part: Part) -> Option<Stream> {
        self.streams.lock().unwrap().get(&(id.to_string(), part)).filter(|s| fresh(s)).cloned()
    }

    fn keep(&self, id: &str, part: Part, s: Stream) {
        let key = (id.to_string(), part);
        let mut streams = self.streams.lock().unwrap();
        let mut order = self.order.lock().unwrap();
        order.retain(|x| *x != key);
        order.push_back(key.clone());
        streams.insert(key, s);
        while order.len() > KEEP {
            if let Some(old) = order.pop_front() {
                streams.remove(&old);
            }
        }
        // the read-ahead of the oldest streams goes first
        let mut total: usize = streams.values().filter_map(|s| s.ahead.as_ref()).map(|a| a.len()).sum();
        for old in order.iter() {
            if total <= MAX_AHEAD {
                break;
            }
            if let Some(a) = streams.get_mut(old).and_then(|s| s.ahead.take()) {
                total -= a.len();
            }
        }
    }

    fn forget(&self, id: &str, part: Part) {
        let key = (id.to_string(), part);
        self.streams.lock().unwrap().remove(&key);
        self.failed.lock().unwrap().remove(&key);
    }

    /// A stream, from what's kept or looked up now. A video is looked up once at a time: a second ask (mpv opening
    /// the song while it's being fetched ahead, or its sound while its picture is looked up) waits for the first.
    async fn stream(&self, app: &AppHandle, id: &str, part: Part) -> Result<Stream, String> {
        if let Some(s) = self.cached(id, part) {
            return Ok(s);
        }
        let lock = {
            let mut busy = self.busy.lock().unwrap();
            if busy.len() > 256 {
                busy.retain(|_, l| Arc::strong_count(l) > 1);
            }
            busy.entry(id.to_string()).or_default().clone()
        };
        let _one = lock.lock().await;
        if let Some(s) = self.cached(id, part) {
            return Ok(s);
        }
        let key = (id.to_string(), part);
        if let Some((_, why)) = self.failed.lock().unwrap().get(&key).filter(|(at, _)| at.elapsed() < FAILED_FOR) {
            return Err(why.clone());
        }
        match self.resolve(app, id, part).await {
            Ok(s) => {
                self.keep(id, part, s.clone());
                Ok(s)
            }
            Err(e) => {
                let mut failed = self.failed.lock().unwrap();
                failed.retain(|_, (at, _)| at.elapsed() < FAILED_FOR);
                failed.insert(key, (Instant::now(), e.clone()));
                Err(e)
            }
        }
    }

    /// Looks a stream up and fetches its first megabyte, unless that's already done.
    async fn warm(&self, app: &AppHandle, id: &str, part: Part) {
        let key = (id.to_string(), part);
        if self.cached(id, part).is_some_and(|s| s.ahead.is_some()) || !self.warming.lock().unwrap().insert(key.clone()) {
            return;
        }
        if let Ok(s) = self.stream(app, id, part).await {
            self.fetch_ahead(&key, &s).await;
        }
        self.warming.lock().unwrap().remove(&key);
    }

    /// The first megabyte of a stream, kept for when mpv asks. Stops as soon as mpv reads the stream itself: the two
    /// would share the connection's speed for the same bytes, just when the song should start.
    async fn fetch_ahead(&self, key: &Key, s: &Stream) {
        let taken = || self.playing.lock().unwrap().contains_key(key);
        if s.ahead.is_some() || taken() {
            return;
        }
        let end = s.len.map_or(AHEAD as u64, |n| n.min(AHEAD as u64)).saturating_sub(1);
        let Ok(Ok(mut r)) = open(s, 0, end).await else { return };
        let mut bytes = Vec::with_capacity(end as usize + 1);
        while bytes.len() <= end as usize {
            match r.chunk().await {
                _ if taken() => return,
                Ok(Some(c)) => bytes.extend_from_slice(&c),
                _ => return,
            }
        }
        bytes.truncate(end as usize + 1);
        if let Some(k) = self.streams.lock().unwrap().get_mut(key).filter(|k| k.url == s.url) {
            k.ahead = Some(Arc::new(bytes));
        }
    }

    /// What's known about a video already looked up.
    fn about(&self, id: &str) -> Arc<About> {
        self.cached(id, Part::Picture).or_else(|| self.cached(id, Part::Sound)).map(|s| s.about).unwrap_or_default()
    }

    fn url(&self, what: &str, id: &str) -> Option<String> {
        self.server.get().map(|(port, token)| format!("http://127.0.0.1:{port}/{token}/{what}/{id}"))
    }
}

/// Marks a stream as being read by mpv for as long as it lives.
struct Playing<'a>(&'a Engine, Key);

impl<'a> Playing<'a> {
    fn new(e: &'a Engine, key: Key) -> Self {
        *e.playing.lock().unwrap().entry(key.clone()).or_default() += 1;
        Self(e, key)
    }
}

impl Drop for Playing<'_> {
    fn drop(&mut self) {
        let mut playing = self.0.playing.lock().unwrap();
        if let Some(n) = playing.get_mut(&self.1) {
            *n -= 1;
            if *n == 0 {
                playing.remove(&self.1);
            }
        }
    }
}

/// The part asked for as yt-dlp finds it, with the user's sign-in, and a video's sound along with its picture.
async fn with_ytdlp(app: &AppHandle, id: &str, part: Part, want: &Want) -> Result<(Stream, Option<Stream>), String> {
    let found = crate::ytdlp::streams(app, id, &want.cookies, (part == Part::Picture).then_some(want.height)).await?;
    let about = Arc::new(About {
        title: found.title,
        channel: found.channel,
        duration: found.duration,
        captions: found.captions.into_iter().map(|(name, lang, url)| Caption { name, lang, url }).filter(|c| youtube_captions(&c.url)).collect(),
        chapters: found.chapters,
        loudness: None,
    });
    let stream = |a: crate::ytdlp::MediaStream| Stream {
        expires: expires(&a.url), itag: itag(&a.url), url: a.url, user_agent: a.user_agent.unwrap_or_else(|| "Mozilla/5.0".into()),
        mime: a.mime, len: a.len, engine: "yt-dlp", client: None, ahead: None, about: about.clone(),
    };
    Ok((stream(found.first), found.sound.map(stream)))
}

fn get(s: &Stream, start: u64, end: u64) -> Result<reqwest::RequestBuilder, String> {
    // (the tests stand in for YouTube on this machine)
    if !youtube_media(&s.url) && !(cfg!(test) && s.url.starts_with("http://127.0.0.1:")) {
        return Err("not YouTube's video host".into());
    }
    Ok(http().get(&s.url).header("User-Agent", &s.user_agent).header("Range", format!("bytes={start}-{end}")))
}

/// A two-byte read deep in the file (where a seek goes, and where some clients' addresses stop working): YouTube
/// serves this address to us all the way through. Err: the network failed, which says nothing about the address.
async fn probe(s: &Stream) -> Result<bool, String> {
    let at = s.len.map_or(0, |n| n.saturating_sub(2).min(PROBE_AT));
    Ok(fetch(s, at, at + 1).await?.is_ok())
}

/// YouTube's reply for bytes `start..=end` of a stream, or the status it answered with instead (a refusal, a
/// redirect it wasn't allowed to follow, or a reply that isn't that range).
async fn open(s: &Stream, start: u64, end: u64) -> Result<Result<reqwest::Response, u16>, String> {
    let r = get(s, start, end)?.send().await.map_err(|e| e.without_url().to_string())?;
    let status = r.status().as_u16();
    let ok = fits(status, r.headers().get("content-range").and_then(|v| v.to_str().ok()), start);
    Ok(if ok { Ok(r) } else { Err(status) })
}

async fn fetch(s: &Stream, start: u64, end: u64) -> Result<Result<Vec<u8>, u16>, String> {
    match open(s, start, end).await? {
        Ok(r) => Ok(Ok(r.bytes().await.map_err(|e| e.without_url().to_string())?.to_vec())),
        Err(status) => Ok(Err(status)),
    }
}

/// The total length from a `Content-Range: bytes a-b/total` reply.
async fn total_of(s: &Stream) -> Option<u64> {
    let r = get(s, 0, 0).ok()?.send().await.ok()?;
    r.headers().get("content-range")?.to_str().ok()?.rsplit('/').next()?.parse().ok()
}

/// How a piece of the stream went: the bytes passed on, YouTube's refusal, or a dropped connection.
enum Piece {
    Sent(u64),
    Refused(u16),
    Dropped(String),
}

/// Passes bytes `at..=to` from YouTube on to mpv as they arrive. Err: mpv went away (a seek, or the song ended).
async fn relay(stream: &Stream, mut out: &TcpStream, at: u64, to: u64) -> Result<Piece, String> {
    // (never bytes from anywhere but `at`: a whole file sent for a range would play as noise)
    let mut r = match open(stream, at, to).await {
        Ok(Ok(r)) => r,
        Ok(Err(status)) => return Ok(Piece::Refused(status)),
        Err(e) => return Ok(Piece::Dropped(e)),
    };
    let mut sent = 0u64;
    let want = to - at + 1;
    loop {
        match r.chunk().await {
            Ok(Some(c)) => {
                let c = &c[..c.len().min((want - sent) as usize)];
                out.write_all(c).map_err(|e| e.to_string())?;
                sent += c.len() as u64;
                if sent >= want {
                    return Ok(Piece::Sent(sent));
                }
            }
            Ok(None) if sent > 0 => return Ok(Piece::Sent(sent)),
            Ok(None) => return Ok(Piece::Dropped("empty reply".into())),
            Err(e) if sent > 0 => {
                log::debug!("stream read cut short: {e}");
                return Ok(Piece::Sent(sent));
            }
            Err(e) => return Ok(Piece::Dropped(e.to_string())),
        }
    }
}

// ---- the loopback server mpv plays from ----

/// What the server answers for a video.
#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Ask {
    Media(Part),
    /// its chapters as ffmetadata (mpv.rs with_sound)
    Chapters,
    /// its captions, by number
    Captions(usize),
}

/// What a path of this server asks for: yt/<id> (sound), ytv/<id> (picture), ytc/<id> (chapters), yts/<id>/<number>.
pub fn parse_ask(path: &str) -> Option<(Ask, &str)> {
    let (what, rest) = path.split_once('/')?;
    let (id, n) = rest.split_once('/').map_or((rest, None), |(id, n)| (id, Some(n)));
    let ask = match (what, n) {
        ("yt", None) => Ask::Media(Part::Sound),
        ("ytv", None) => Ask::Media(Part::Picture),
        ("ytc", None) => Ask::Chapters,
        ("yts", Some(n)) if n.len() <= 3 && n.bytes().all(|b| b.is_ascii_digit()) => Ask::Captions(n.parse().ok()?),
        _ => return None,
    };
    valid_id(id).then_some((ask, id))
}

/// One of this server's own addresses, as the page hands it to mpv (mpv.rs): (everything before the ask, the ask, id).
pub fn parse_url(url: &str) -> Option<(&str, Ask, &str)> {
    let rest = url.strip_prefix("http://127.0.0.1:")?;
    let (port, rest) = rest.split_once('/')?;
    let (token, path) = rest.split_once('/')?;
    let ok = port.parse::<u16>().is_ok() && token.len() == 32 && token.bytes().all(|b| b.is_ascii_hexdigit());
    let (ask, id) = parse_ask(path).filter(|_| ok)?;
    Some((&url[..url.len() - path.len()], ask, id))
}

/// A request for one of the server's paths, to 127.0.0.1:<port> itself: (what, id, HEAD?, Range header).
pub fn parse_stream_request(head: &str, port: u16, token: &str) -> Option<(Ask, String, bool, Option<String>)> {
    let mut lines = head.lines();
    let mut first = lines.next()?.split(' ');
    let method = first.next()?;
    let (ask, id) = parse_ask(first.next()?.strip_prefix('/')?.strip_prefix(token)?.strip_prefix('/')?)?;
    let headers: Vec<(String, String)> = lines.filter_map(|l| l.split_once(':')).map(|(k, v)| (k.trim().to_ascii_lowercase(), v.trim().to_string())).collect();
    let get = |k: &str| headers.iter().find(|(h, _)| h == k).map(|(_, v)| v.clone());
    (matches!(method, "GET" | "HEAD") && get("host")? == format!("127.0.0.1:{port}")).then(|| (ask, id.to_string(), method == "HEAD", get("range")))
}

fn start_server(app: &AppHandle, engine: &Engine) -> Result<(), String> {
    if engine.server.get().is_some() {
        return Ok(());
    }
    let listener = TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    let mut t = [0u8; 16];
    getrandom::fill(&mut t).map_err(|e| e.to_string())?;
    let token: String = t.iter().map(|b| format!("{b:02x}")).collect();
    if engine.server.set((port, token.clone())).is_err() {
        return Ok(()); // another call started it first; this listener just closes
    }
    let app = app.clone();
    std::thread::spawn(move || {
        for s in listener.incoming().flatten() {
            let (app, token) = (app.clone(), token.clone());
            std::thread::spawn(move || {
                let _ = s.set_read_timeout(Some(Duration::from_secs(20)));
                // the headers and the first bytes go out as they're written, not held back for a fuller packet
                let _ = s.set_nodelay(true);
                let mut buf = Vec::new();
                if let Some((ask, id, head, range)) = crate::session::read_head(&s, &mut buf).and_then(|h| parse_stream_request(&h, port, &token)) {
                    let done = match ask {
                        Ask::Media(part) => serve(&app, &s, &id, part, head, range.as_deref()),
                        Ask::Chapters => serve_text(&s, "text/plain", Ok(ffmetadata(&app.state::<Engine>().about(&id).chapters)), head),
                        Ask::Captions(n) => serve_text(&s, "text/vtt", rt(captions(&app.state::<Engine>().about(&id), n)), head),
                    };
                    if let Err(e) = done {
                        log::debug!("stream {id}: {e}");
                    }
                }
                let _ = s.shutdown(std::net::Shutdown::Both);
            });
        }
    });
    Ok(())
}

fn serve(app: &AppHandle, s: &TcpStream, id: &str, part: Part, head: bool, range: Option<&str>) -> Result<(), String> {
    let engine = app.state::<Engine>();
    let started = Instant::now();
    let _playing = Playing::new(&engine, (id.to_string(), part));
    let stream = match rt(engine.stream(app, id, part)) {
        Ok(st) => st,
        Err(e) => return fail(s, e),
    };
    if range.is_none_or(|r| r.starts_with("bytes=0-")) {
        log::info!("stream {id}: {part:?} ready for mpv after {} ms{}", started.elapsed().as_millis(), if stream.ahead.is_some() { " (fetched ahead)" } else { "" });
    }
    // a refused address: first a fresh one (it may just have expired); refused again, that client is set aside and
    // the others (then yt-dlp) are asked
    let mut asked = 0;
    respond(s, id, stream, head, range, |old| {
        asked += 1;
        engine.refused_midway(old, asked > 1);
        engine.forget(id, part);
        rt(engine.stream(app, id, part))
    })
}

/// A video's captions from YouTube, as WebVTT.
async fn captions(about: &About, n: usize) -> Result<String, String> {
    let c = about.captions.get(n).filter(|c| youtube_captions(&c.url)).ok_or("no such captions")?;
    let r = http().get(&c.url).timeout(Duration::from_secs(15)).header("User-Agent", CLIENTS[0].user_agent).send().await.map_err(|e| e.without_url().to_string())?;
    let r = r.error_for_status().map_err(|e| e.without_url().to_string())?;
    let text = r.text().await.map_err(|e| e.without_url().to_string())?;
    // YouTube answers a request it doesn't like with an empty page
    if text.trim_start().starts_with("WEBVTT") { Ok(text) } else { Err("YouTube sent no captions".into()) }
}

fn serve_text(mut s: &TcpStream, mime: &str, text: Result<String, String>, head: bool) -> Result<(), String> {
    let text = match text {
        Ok(t) => t,
        Err(e) => return fail(s, e),
    };
    let headers = format!("HTTP/1.1 200 OK\r\nContent-Type: {mime}; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\nCache-Control: no-store\r\n\r\n", text.len());
    s.write_all(headers.as_bytes()).and_then(|()| if head { Ok(()) } else { s.write_all(text.as_bytes()) }).map_err(|e| e.to_string())
}

fn fail(mut s: &TcpStream, why: String) -> Result<(), String> {
    let _ = s.write_all(b"HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
    Err(why)
}

/// Answers mpv's request for a stream: the range asked for (all of it without one), then the bytes.
fn respond(mut s: &TcpStream, id: &str, stream: Stream, head: bool, range: Option<&str>, renew: impl FnMut(&Stream) -> Result<Stream, String>) -> Result<(), String> {
    let total = match stream.len.or_else(|| rt(total_of(&stream))) {
        Some(n) if n > 0 => n,
        _ => return fail(s, "YouTube didn't say how long the stream is".into()),
    };
    let (start, end) = match crate::session::parse_range(range, total) {
        Ok(r) => r.unwrap_or((0, total - 1)),
        Err(()) => {
            return s.write_all(format!("HTTP/1.1 416 Range Not Satisfiable\r\nContent-Range: bytes */{total}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").as_bytes()).map_err(|e| e.to_string());
        }
    };
    let status = if range.is_some() { format!("206 Partial Content\r\nContent-Range: bytes {start}-{end}/{total}") } else { "200 OK".into() };
    s.write_all(format!("HTTP/1.1 {status}\r\nContent-Type: {}\r\nAccept-Ranges: bytes\r\nContent-Length: {}\r\nConnection: close\r\nCache-Control: no-store\r\n\r\n", stream.mime, end - start + 1).as_bytes())
        .map_err(|e| e.to_string())?;
    if head {
        return Ok(());
    }
    pump(s, id, stream, start, end, renew)
}

/// Sends bytes `at..=end` of a stream to mpv: what was fetched ahead at once, the rest from YouTube a megabyte per
/// request. A refused address is asked for again (`renew`, three times at most) and the song carries on only from
/// the same file; a dropped connection is tried again.
fn pump(out: &TcpStream, id: &str, mut stream: Stream, mut at: u64, end: u64, mut renew: impl FnMut(&Stream) -> Result<Stream, String>) -> Result<(), String> {
    if let Some(ahead) = stream.ahead.clone().filter(|a| (at as usize) < a.len()) {
        let to = (end as usize + 1).min(ahead.len());
        let mut o = out;
        o.write_all(&ahead[at as usize..to]).map_err(|e| e.to_string())?;
        at = to as u64;
    }
    let chunk = if stream.mime.starts_with("video/") { PICTURE_CHUNK } else { CHUNK };
    let (mut renewed, mut retried) = (0, 0);
    while at <= end {
        match rt(relay(&stream, out, at, (at + chunk - 1).min(end)))? {
            Piece::Sent(n) => {
                at += n;
                retried = 0;
            }
            // YouTube refused the address (expired, or no longer good for us): ask for a new one
            Piece::Refused(status) if renewed < 3 => {
                renewed += 1;
                log::info!("stream {id}: {} address refused ({status}) at byte {at}, asking again", stream.engine);
                let next = renew(&stream)?;
                if !same_file(&stream, &next) {
                    return Err(format!("the new address is another file ({} {:?}/{:?}), so the song can't carry on from byte {at}", next.engine, next.itag, next.len));
                }
                stream = next;
            }
            Piece::Refused(status) => return Err(format!("YouTube refused the stream ({status}) at byte {at}")),
            Piece::Dropped(e) if retried < 3 => {
                retried += 1;
                log::debug!("stream: {e}, trying again");
                std::thread::sleep(Duration::from_millis(300 * retried));
            }
            Piece::Dropped(e) => return Err(e),
        }
    }
    Ok(())
}

// ---- commands ----

/// The address mpv plays a YouTube song from, or with `picture` a YouTube video's picture (player.svelte.ts
/// loadTrack). It answers at once: the video is looked up when mpv asks, so a song lined up next costs nothing until
/// it's fetched ahead (ytstream_warm) or plays. A video no engine can open fails in mpv, and the page plays it
/// through mpv's ytdl hook instead (youtube.svelte.ts).
#[tauri::command]
pub fn ytstream_url(app: AppHandle, engine: State<'_, Engine>, id: String, picture: bool, want: Want) -> Result<String, String> {
    if !valid_id(&id) {
        return Err("Not a YouTube video.".into());
    }
    start_server(&app, &engine)?;
    engine.ask_with(want);
    engine.url(if picture { "ytv" } else { "yt" }, &id).ok_or("The stream server isn't running.".into())
}

/// Where a YouTube song's sound can be read from start to end, on this computer (stems.rs).
pub fn sound_url(app: &AppHandle, id: &str) -> Result<String, String> {
    let engine = app.state::<Engine>();
    if !valid_id(id) {
        return Err("Not a YouTube video.".into());
    }
    start_server(app, &engine)?;
    engine.url("yt", id).ok_or("The stream server isn't running.".into())
}

/// A video by its id, for a pasted link (ytdlp.rs youtube_list): its name comes with its streams, so it's also ready
/// to play.
pub async fn video(app: &AppHandle, id: &str) -> Result<crate::ytdlp::Video, String> {
    let engine = app.state::<Engine>();
    let a = engine.stream(app, id, Part::Sound).await?.about;
    if a.title.is_empty() {
        return Err("the video came without a title".into());
    }
    Ok(crate::ytdlp::Video { id: id.into(), title: a.title.clone(), channel: a.channel.clone(), duration: a.duration })
}

#[derive(Deserialize)]
pub struct Soon {
    id: String,
    picture: bool,
}

/// What will probably play soon (the next in the queue, the one under the pointer): looked up and its first megabyte
/// fetched, two at a time, so it starts at once. With nothing named, it only gets YouTube's visitor id, which also
/// opens the connection the first lookup uses.
#[tauri::command]
pub fn ytstream_warm(app: AppHandle, engine: State<'_, Engine>, soon: Vec<Soon>, want: Want) {
    engine.ask_with(want);
    if soon.is_empty() {
        tauri::async_runtime::spawn(async move { app.state::<Engine>().visitor().await });
        return;
    }
    for s in soon.into_iter().filter(|s| valid_id(&s.id)).take(2) {
        let app = app.clone();
        let part = if s.picture { Part::Picture } else { Part::Sound };
        tauri::async_runtime::spawn(async move { app.state::<Engine>().warm(&app, &s.id, part).await });
    }
}

/// A playing video's captions, for mpv's subtitle menu: each with the address mpv reads it from once it's chosen.
#[tauri::command]
pub fn ytstream_captions(engine: State<'_, Engine>, id: String) -> Vec<(String, Caption)> {
    let list = engine.about(&id).captions.clone();
    list.into_iter().take(100).enumerate().filter_map(|(i, c)| Some((format!("{}/{i}", engine.url("yts", &id)?), c))).collect()
}

/// Why the engine couldn't open a video just now, in YouTube's words when it said ("Video unavailable").
#[tauri::command]
pub fn ytstream_why(engine: State<'_, Engine>, id: String) -> Option<String> {
    let failed = engine.failed.lock().unwrap();
    [Part::Picture, Part::Sound].into_iter().find_map(|p| failed.get(&(id.clone(), p))).filter(|(at, _)| at.elapsed() < FAILED_FOR).map(|(_, why)| why.clone())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TestResult {
    engine: String,
    resolve_ms: u64,
    first_byte_ms: u64,
    /// the middle of the song was served too, as a seek would ask for it
    seek_ok: bool,
}

/// Settings › Streaming › Test: looks a known song up afresh, reads its start (timing both) and its middle.
#[tauri::command]
pub async fn ytstream_test(app: AppHandle, engine: State<'_, Engine>, want: Want) -> Result<TestResult, String> {
    const ID: &str = "dQw4w9WgXcQ"; // public, a few megabytes of sound, there for good
    engine.ask_with(want);
    engine.forget(ID, Part::Sound);
    // every client gets another chance: YouTube may serve one again it refused earlier
    *engine.trust.lock().unwrap() = Default::default();
    let started = Instant::now();
    let s = engine.resolve(&app, ID, Part::Sound).await?;
    let resolve_ms = started.elapsed().as_millis() as u64;
    let at = Instant::now();
    if let Err(status) = fetch(&s, 0, 64 * 1024 - 1).await? {
        return Err(format!("YouTube refused the stream ({status})"));
    }
    let first_byte_ms = at.elapsed().as_millis() as u64;
    let middle = s.len.unwrap_or(0) / 2;
    let seek_ok = matches!(fetch(&s, middle, middle + 64 * 1024 - 1).await, Ok(Ok(_)));
    log::info!("streaming test: {} found in {resolve_ms} ms, sound after {first_byte_ms} ms more, seeking {}", s.engine, if seek_ok { "works" } else { "refused" });
    Ok(TestResult { engine: s.engine.into(), resolve_ms, first_byte_ms, seek_ok })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reply(formats: Value) -> Value {
        json!({ "playabilityStatus": { "status": "OK" }, "streamingData": { "adaptiveFormats": formats } })
    }

    #[test]
    fn picks_the_best_plain_audio_stream() {
        let r = reply(json!([
            { "mimeType": "video/mp4; codecs=\"avc1\"", "bitrate": 900000, "url": "https://r1.googlevideo.com/v?expire=99" },
            { "mimeType": "audio/mp4; codecs=\"mp4a.40.2\"", "bitrate": 130000, "contentLength": "4000000", "url": "https://r1.googlevideo.com/a?expire=99&itag=140" },
            { "mimeType": "audio/webm; codecs=\"opus\"", "bitrate": 160000, "contentLength": "3500000", "url": "https://r1.googlevideo.com/a?expire=99&itag=251" },
            { "mimeType": "audio/webm; codecs=\"opus\"", "bitrate": 170000, "isDrc": true, "url": "https://r1.googlevideo.com/a?itag=251-drc" },
            { "mimeType": "audio/webm; codecs=\"opus\"", "bitrate": 999999, "signatureCipher": "s=x&url=https://r1.googlevideo.com/a" },
            { "mimeType": "audio/webm; codecs=\"opus\"", "bitrate": 500000, "url": "https://r1.googlevideo.com/dub", "audioTrack": { "audioIsDefault": false } },
        ]));
        let (url, mime, len) = pick_audio(&r).unwrap();
        assert_eq!((url.as_str(), mime, len), ("https://r1.googlevideo.com/a?expire=99&itag=251", "audio/webm", Some(3_500_000)));
        assert_eq!(expires(&url), 99);
    }

    #[test]
    fn says_why_when_there_is_nothing_to_play() {
        let blocked = json!({ "playabilityStatus": { "status": "LOGIN_REQUIRED", "reason": "Sign in to confirm your age" } });
        assert_eq!(pick_audio(&blocked).unwrap_err(), "YouTube: Sign in to confirm your age");
        // ciphered addresses only: this client can't be used, the next one is tried
        let ciphered = reply(json!([{ "mimeType": "audio/webm", "bitrate": 1, "signatureCipher": "s=x" }]));
        assert!(pick_audio(&ciphered).is_err());
        // an address off YouTube's video host is never taken
        let elsewhere = reply(json!([{ "mimeType": "audio/webm", "bitrate": 1, "url": "https://evil.example/a" }]));
        assert!(pick_audio(&elsewhere).is_err());
        assert!(pick_audio(&json!({})).is_err());
    }

    #[test]
    fn picks_a_picture_every_graphics_chip_decodes() {
        let v = |codec: &str, w: u32, h: u32, fps: u32, label: &str| json!({ "mimeType": format!("video/{}; codecs=\"{codec}\"", if codec.starts_with("vp") { "webm" } else { "mp4" }),
            "width": w, "height": h, "fps": fps, "qualityLabel": label, "bitrate": 1, "contentLength": "9", "url": format!("https://r1.googlevideo.com/v?c={codec}&h={h}&f={fps}") });
        let r = reply(json!([
            { "mimeType": "audio/webm; codecs=\"opus\"", "bitrate": 9_000_000, "url": "https://r1.googlevideo.com/a" },
            v("av01.0.08M.08", 1920, 1080, 30, "1080p"), v("avc1.640028", 1920, 1080, 30, "1080p"), v("vp9", 1920, 1080, 30, "1080p"),
            v("vp9.2", 1920, 1080, 60, "1080p60 HDR"), v("vp9", 3840, 2160, 30, "2160p"), v("avc1.4d401f", 1280, 720, 30, "720p"), v("vp9", 1280, 720, 60, "720p60"),
        ]));
        let at = |h| { let (url, mime, _) = pick_video(&r, h).unwrap(); (url.split_once('?').unwrap().1.to_string(), mime) };
        assert_eq!(at(1080), ("c=avc1.640028&h=1080&f=30".into(), "video/mp4"));
        assert_eq!(at(2160), ("c=vp9&h=2160&f=30".into(), "video/webm"));
        assert_eq!(at(720).0, "c=vp9&h=720&f=60", "smoother before the easier codec");
        assert_eq!(at(144).0, "c=vp9&h=720&f=60".replace("vp9", "avc1.4d401f").replace("f=60", "f=30"), "nothing that small: the smallest there is");
        // an upright 1080p video is 1920 lines high, and still 1080p
        let upright = reply(json!([v("avc1.640028", 1080, 1920, 30, "1080p"), v("avc1.4d401f", 720, 1280, 30, "720p")]));
        assert!(pick_video(&upright, 1080).unwrap().0.contains("h=1920"));
        assert!(pick_video(&reply(json!([])), 1080).is_err());
    }

    #[test]
    fn leaves_live_streams_to_mpvs_hook() {
        let mut r = reply(json!([{ "mimeType": "audio/mp4", "bitrate": 1, "url": "https://r1.googlevideo.com/a?live=1" }]));
        r["videoDetails"] = json!({ "isLive": true });
        assert_eq!(pick_audio(&r).unwrap_err(), LIVE);
        assert_eq!(pick_video(&r, 1080).unwrap_err(), LIVE);
    }

    #[test]
    fn reads_chapters_as_youtube_does() {
        let d = "My talk\n\n0:00 Intro\n▶ 1:05 - The first part\n(10:30) Questions = answers; #1\n1:02:03 End\nMore at 12:00 on my channel";
        let c = chapters_in(d);
        assert_eq!(c, [(0, "Intro".into()), (65, "The first part".into()), (630, "Questions = answers; #1".into()), (3723, "End".into())]);
        assert_eq!(ffmetadata(&c[..3]), ";FFMETADATA1\n[CHAPTER]\nTIMEBASE=1/1\nSTART=0\nEND=65\ntitle=Intro\n[CHAPTER]\nTIMEBASE=1/1\nSTART=65\nEND=630\ntitle=The first part\n[CHAPTER]\nTIMEBASE=1/1\nSTART=630\nEND=631\ntitle=Questions \\= answers\\; \\#1\n");
        for not in ["", "0:00 Only\n1:00 Two", "1:00 a\n2:00 b\n3:00 c", "0:00 a\n5:00 b\n3:00 c", "0:00\n1:00\n2:00"] {
            assert!(chapters_in(not).is_empty(), "{not}");
        }
    }

    #[test]
    fn lists_only_youtubes_own_captions() {
        let base = "https://www.youtube.com/api/timedtext?v=x&fmt=srv3&lang=en";
        let track = |url: &str, name: &str, kind: &str| json!({ "baseUrl": url, "name": { "simpleText": name }, "languageCode": "en", "kind": kind });
        let mut r = reply(json!([]));
        r["captions"]["playerCaptionsTracklistRenderer"]["captionTracks"] = json!([track(base, "English (auto-generated)", "asr"), track(base, "English", ""), track("https://evil.example/api/timedtext", "No", ""), track("http://www.youtube.com/api/timedtext", "No", "")]);
        let a = about(&r);
        assert_eq!(a.captions.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), ["English", "English (auto-generated)"]);
        assert_eq!(a.captions[0].url, "https://www.youtube.com/api/timedtext?v=x&lang=en&fmt=vtt");
    }

    #[test]
    fn levels_a_song_with_your_files() {
        let e = Engine::default();
        let song = |loud: Value| {
            let mut r = reply(json!([]));
            r["playerConfig"]["audioConfig"]["loudnessDb"] = loud;
            e.keep("dQw4w9WgXcQ", Part::Sound, Stream { about: Arc::new(about(&r)), ..fake("", None) });
            e.level("dQw4w9WgXcQ")
        };
        assert_eq!(song(json!(5.5)), Some(-9.5)); // 5.5 dB over YouTube's level, which is 4 dB over ReplayGain's
        assert_eq!(song(json!(-11.0)), Some(0.0)); // a quiet song isn't made louder: it could clip
        assert_eq!(song(json!(null)), None);
        assert_eq!(e.level("not-asked-yt"), None);
    }

    #[test]
    fn describes_the_client_and_the_song_only() {
        let b = body(&CLIENTS[0], "dQw4w9WgXcQ", Some("CgtWaXNpdG9y"));
        assert_eq!(b["videoId"], "dQw4w9WgXcQ");
        assert_eq!(b["context"]["client"]["clientName"], "VISIONOS");
        assert_eq!(b["context"]["client"]["osVersion"], "26.5.23O471");
        assert_eq!(b["context"]["client"]["visitorData"], "CgtWaXNpdG9y");
        assert!(body(&CLIENTS[1], "dQw4w9WgXcQ", None)["context"]["client"].get("visitorData").is_none());
    }

    #[test]
    fn finds_the_visitor_id_in_youtubes_reply() {
        let text = r#")]}'
[[["1",[[null,null,null,"x",null,null,null,null,null,null,null,null,null,"CgtSUVFfdWtHbW1kTSiAgqm7BjIKCgJVUxIEGgAgUg%3D%3D"]]]]]"#;
        assert_eq!(visitor_in(text).as_deref(), Some("CgtSUVFfdWtHbW1kTSiAgqm7BjIKCgJVUxIEGgAgUg%3D%3D"));
        assert_eq!(visitor_in(r#"["Cg", "Cg<script>alert(1)</script>xxxxxxxxxx"]"#), None);
    }

    #[test]
    fn serves_only_its_own_requests() {
        let ok = "GET /tok/yt/dQw4w9WgXcQ HTTP/1.1\r\nHost: 127.0.0.1:5000\r\nRange: bytes=0-";
        assert_eq!(parse_stream_request(ok, 5000, "tok"), Some((Ask::Media(Part::Sound), "dQw4w9WgXcQ".into(), false, Some("bytes=0-".into()))));
        for (path, ask) in [("ytv/dQw4w9WgXcQ", Ask::Media(Part::Picture)), ("ytc/dQw4w9WgXcQ", Ask::Chapters), ("yts/dQw4w9WgXcQ/12", Ask::Captions(12))] {
            assert_eq!(parse_ask(path), Some((ask, "dQw4w9WgXcQ")));
        }
        for bad in ["ytv/dQw4w9WgXcQ/1", "yts/dQw4w9WgXcQ", "yts/dQw4w9WgXcQ/-1", "yts/dQw4w9WgXcQ/1/2", "ytx/dQw4w9WgXcQ", "yt/short"] {
            assert_eq!(parse_ask(bad), None, "{bad}");
        }
        let token = "0123456789abcdef0123456789abcdef";
        let url = format!("http://127.0.0.1:5000/{token}/ytv/dQw4w9WgXcQ");
        assert_eq!(parse_url(&url), Some((&url[..url.len() - "ytv/dQw4w9WgXcQ".len()], Ask::Media(Part::Picture), "dQw4w9WgXcQ")));
        for bad in ["http://127.0.0.1:5000/tok/ytv/dQw4w9WgXcQ".to_string(), format!("http://127.0.0.1:x/{token}/ytv/dQw4w9WgXcQ"), format!("http://127.0.0.1.evil.example:5000/{token}/ytv/dQw4w9WgXcQ"), format!("https://127.0.0.1:5000/{token}/ytv/dQw4w9WgXcQ")] {
            assert_eq!(parse_url(&bad), None, "{bad}");
        }
        for bad in [
            "GET /tok/yt/dQw4w9WgXcQ HTTP/1.1\r\nHost: evil.example:5000",
            "GET /other/yt/dQw4w9WgXcQ HTTP/1.1\r\nHost: 127.0.0.1:5000",
            "GET /tok/yt/../../etc HTTP/1.1\r\nHost: 127.0.0.1:5000",
            "POST /tok/yt/dQw4w9WgXcQ HTTP/1.1\r\nHost: 127.0.0.1:5000",
            "GET /tok/yt/dQw4w9WgXcQ HTTP/1.1",
        ] {
            assert_eq!(parse_stream_request(bad, 5000, "tok"), None, "{bad}");
        }
        assert!(youtube_media("https://rr3---sn-a.googlevideo.com/videoplayback"));
        assert!(!youtube_media("http://rr3---sn-a.googlevideo.com/x") && !youtube_media("https://googlevideo.com.evil.example/x"));
    }

    #[test]
    fn keeps_recent_streams_and_drops_read_ahead_first() {
        let e = Engine::default();
        let s = |exp: u64, ahead: usize| Stream { ahead: Some(Arc::new(vec![0; ahead])), expires: exp, ..fake("https://r.googlevideo.com/a", None) };
        for i in 0..=KEEP {
            e.keep(&format!("id{i:09}"), Part::Sound, s(0, AHEAD));
        }
        let key = |id: &str| (id.to_string(), Part::Sound);
        let streams = e.streams.lock().unwrap();
        assert_eq!(streams.len(), KEEP);
        assert!(streams.contains_key(&key("id000000064")) && !streams.contains_key(&key("id000000000")));
        let total: usize = streams.values().filter_map(|s| s.ahead.as_ref()).map(|a| a.len()).sum();
        assert!(total <= MAX_AHEAD && streams[&key("id000000064")].ahead.is_some());
        drop(streams);
        // an address about to expire is looked up again
        e.keep("soon_expire", Part::Sound, s(now() + 60, 0));
        assert!(e.cached("soon_expire", Part::Sound).is_none());
        // a video's sound and picture are kept apart
        e.keep("dQw4w9WgXcQ", Part::Picture, s(0, 0));
        assert!(e.cached("dQw4w9WgXcQ", Part::Sound).is_none() && e.cached("dQw4w9WgXcQ", Part::Picture).is_some());
    }

    #[test]
    fn takes_only_the_range_it_asked_for() {
        assert_eq!(range_start("bytes 1048576-2097151/3500000"), Some(1_048_576));
        assert_eq!(range_start("bytes */3500000"), None);
        assert!(fits(206, Some("bytes 100-199/1000"), 100));
        assert!(!fits(206, Some("bytes 0-99/1000"), 100), "a range from elsewhere");
        assert!(!fits(206, None, 100));
        assert!(fits(200, None, 0) && !fits(200, None, 100), "the whole file only when the start was asked for");
        for refused in [302, 403, 404, 416, 500] {
            assert!(!fits(refused, Some("bytes 0-1/2"), 0));
        }
        assert_eq!(itag("https://r1.googlevideo.com/videoplayback?expire=9&itag=251&clen=4"), Some(251));
        let a = Stream { itag: Some(251), ..fake("https://r1.googlevideo.com/a", Some(100)) };
        assert!(same_file(&a, &Stream { url: "https://r9.googlevideo.com/b".into(), ..a.clone() }));
        assert!(!same_file(&a, &Stream { itag: Some(140), ..a.clone() }) && !same_file(&a, &Stream { len: Some(99), ..a.clone() }));
    }

    fn fake(url: &str, len: Option<u64>) -> Stream {
        Stream { url: url.into(), user_agent: "test".into(), mime: "audio/webm", len, expires: 0, engine: "test", client: None, itag: Some(251), ahead: None, about: Arc::default() }
    }

    /// Stands in for YouTube's video host, serving `body` by path:
    /// /new in ranges; /old refuses (an expired address); /whole answers every range with the whole file;
    /// /deep refuses ranges past 1 MiB (an address that stops mid-song); /hop sends ranges past 1 MiB on to
    /// `hop_to` (another of YouTube's servers); /flaky refuses the first range past 1 MiB, then serves.
    fn fake_youtube(body: Arc<Vec<u8>>, hop_to: Option<u16>) -> u16 {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        let refused_once = Arc::new(std::sync::atomic::AtomicBool::new(false));
        std::thread::spawn(move || {
            for mut c in l.incoming().flatten() {
                let mut buf = Vec::new();
                let Some(head) = crate::session::read_head(&c, &mut buf) else { continue };
                let range = head.lines().find_map(|l| l.strip_prefix("Range: bytes=").or_else(|| l.strip_prefix("range: bytes="))).unwrap();
                let (a, b) = range.split_once('-').unwrap();
                let (a, b): (usize, usize) = (a.parse().unwrap(), b.parse::<usize>().unwrap().min(body.len() - 1));
                let path = head.split(' ').nth(1).unwrap_or("");
                let deep = a >= 1 << 20;
                let refuse = path == "/old" || (path == "/deep" && deep) || (path == "/flaky" && deep && !refused_once.swap(true, SeqCst));
                if refuse {
                    let _ = c.write_all(b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
                } else if path == "/hop" && deep && hop_to.is_some() {
                    let _ = write!(c, "HTTP/1.1 302 Found\r\nLocation: http://127.0.0.1:{}/new\r\nContent-Length: 0\r\nConnection: close\r\n\r\n", hop_to.unwrap());
                } else if path == "/whole" {
                    let _ = write!(c, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
                    let _ = c.write_all(&body);
                } else {
                    let _ = write!(c, "HTTP/1.1 206 Partial Content\r\nContent-Range: bytes {a}-{b}/{}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len(), b - a + 1);
                    let _ = c.write_all(&body[a..=b]);
                }
            }
        });
        port
    }

    /// What mpv receives from `pump` for bytes at..=end, and how the stream ended.
    fn played(stream: Stream, at: u64, end: u64, renew: impl FnMut(&Stream) -> Result<Stream, String> + Send + 'static) -> (Vec<u8>, Result<(), String>) {
        use std::io::Read;
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let mut mpv = TcpStream::connect(l.local_addr().unwrap()).unwrap();
        let (out, _) = l.accept().unwrap();
        let sent = std::thread::spawn(move || {
            let r = pump(&out, "dQw4w9WgXcQ", stream, at, end, renew);
            drop(out);
            r
        });
        let mut got = Vec::new();
        let _ = mpv.read_to_end(&mut got);
        (got, sent.join().unwrap())
    }

    fn song() -> Arc<Vec<u8>> {
        Arc::new((0..(CHUNK as usize * 5 / 2)).map(|i| (i * 7 % 251) as u8).collect())
    }

    #[test]
    fn streams_in_ranges_and_asks_again_when_youtube_refuses_the_address() {
        let body = song();
        let port = fake_youtube(body.clone(), None);
        let at = |path: &str, ahead: Option<usize>| Stream { ahead: ahead.map(|n| Arc::new(body[..n].to_vec())), ..fake(&format!("http://127.0.0.1:{port}{path}"), Some(body.len() as u64)) };
        let end = body.len() as u64 - 1;
        // the start fetched ahead goes out first, then the refused address is renewed once and the rest follows
        let renewals = Arc::new(AtomicUsize::new(0));
        let (n, fresh) = (renewals.clone(), at("/new", None));
        let (got, how) = played(at("/old", Some(1000)), 0, end, move |_| {
            n.fetch_add(1, SeqCst);
            Ok(fresh.clone())
        });
        assert!(how.is_ok() && got == body[..], "the whole song arrives in order");
        assert_eq!(renewals.load(SeqCst), 1);
        // a seek: just the range asked for
        let (got, how) = played(at("/new", Some(1000)), 1_500_000, 1_600_000, |_| Err("not needed".into()));
        assert!(how.is_ok() && got == body[1_500_000..=1_600_000]);
        // an address that stays refused ends the stream with the reason
        let still = at("/old", None);
        assert_eq!(played(at("/old", None), 0, end, move |_| Ok(still.clone())).1.unwrap_err(), "YouTube refused the stream (403) at byte 0");
    }

    #[test]
    fn follows_youtube_on_to_another_of_its_servers() {
        let body = song();
        let other = fake_youtube(body.clone(), None);
        let first = fake_youtube(body.clone(), Some(other));
        let hop = fake(&format!("http://127.0.0.1:{first}/hop"), Some(body.len() as u64));
        let end = body.len() as u64 - 1;
        // past the first megabyte every range is redirected: playing through and seeking both carry on there
        let (got, how) = played(hop.clone(), 0, end, |_| Err("a redirect isn't a refusal".into()));
        assert!(how.is_ok() && got == body[..], "{how:?}");
        let (got, how) = played(hop.clone(), 1_500_000, end, |_| Err("a redirect isn't a refusal".into()));
        assert!(how.is_ok() && got == body[1_500_000..]);
        assert_eq!(rt(probe(&hop)), Ok(true), "the deep probe follows it too");
    }

    #[test]
    fn never_passes_on_bytes_from_the_wrong_place() {
        let body = song();
        let port = fake_youtube(body.clone(), None);
        // a server that answers every range with the whole file: the start is fine, a range from the middle isn't
        let whole = fake(&format!("http://127.0.0.1:{port}/whole"), Some(body.len() as u64));
        let w = whole.clone();
        let (got, how) = played(whole.clone(), 0, body.len() as u64 - 1, move |_| Ok(w.clone()));
        assert!(how.unwrap_err().contains("(200) at byte 1048576"));
        assert!(body.starts_with(&got) && got.len() == CHUNK as usize, "what arrived is the song's own start");
        let w = whole.clone();
        let (got, how) = played(whole, 1_500_000, 1_600_000, move |_| Ok(w.clone()));
        assert!(how.is_err() && got.is_empty());
    }

    #[test]
    fn tries_an_address_deep_in_the_file_before_using_it() {
        let body = song();
        let port = fake_youtube(body.clone(), None);
        let len = Some(body.len() as u64);
        assert_eq!(rt(probe(&fake(&format!("http://127.0.0.1:{port}/new"), len))), Ok(true));
        // serves the start, refuses past the first megabyte: rejected before a song plays from it
        assert_eq!(rt(probe(&fake(&format!("http://127.0.0.1:{port}/deep"), len))), Ok(false));
        assert_eq!(rt(probe(&fake(&format!("http://127.0.0.1:{port}/whole"), len))), Ok(false));
    }

    #[test]
    fn carries_a_song_on_only_from_the_same_file() {
        let body = song();
        let port = fake_youtube(body.clone(), None);
        let len = Some(body.len() as u64);
        let deep = fake(&format!("http://127.0.0.1:{port}/deep"), len);
        // the new address is another format: the song stops rather than play the wrong bytes
        let other = Stream { itag: Some(140), ..fake(&format!("http://127.0.0.1:{port}/new"), len) };
        let (got, how) = played(deep.clone(), 0, body.len() as u64 - 1, move |_| Ok(other.clone()));
        assert!(how.unwrap_err().contains("another file") && got == body[..CHUNK as usize]);
        // the same format from another address: it carries on
        let same = fake(&format!("http://127.0.0.1:{port}/new"), len);
        let (got, how) = played(deep, 0, body.len() as u64 - 1, move |_| Ok(same.clone()));
        assert!(how.is_ok() && got == body[..]);
    }

    /// The cause of slow starts in 0.6.0-beta.2: YouTube refused both guest clients' addresses, and every song asked
    /// and tried both again before yt-dlp got its turn.
    #[test]
    fn stops_asking_a_client_whose_addresses_youtube_refuses() {
        let body = song();
        let port = fake_youtube(body.clone(), None);
        let s = |path: &str| fake(&format!("http://127.0.0.1:{port}{path}"), Some(body.len() as u64));
        let e = Engine::default();
        assert_eq!(e.clients(), [0, 1]);
        assert_eq!(rt(e.usable(0, &s("/deep"))), Ok(false));
        assert_eq!(e.clients(), [0, 1], "once can be one video's own trouble");
        assert_eq!(rt(e.usable(0, &s("/deep"))), Ok(false));
        assert_eq!(e.clients(), [1], "twice in a row: set aside");
        // no network says nothing about the client
        let gone = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        for _ in 0..3 {
            assert!(rt(e.usable(1, &fake(&format!("http://127.0.0.1:{gone}/x"), Some(9)))).is_err());
        }
        assert_eq!(e.clients(), [1]);
    }

    #[test]
    fn tries_only_a_new_clients_address_before_using_it() {
        let body = song();
        let port = fake_youtube(body.clone(), None);
        let s = |path: &str| Stream { client: Some(0), ..fake(&format!("http://127.0.0.1:{port}{path}"), Some(body.len() as u64)) };
        let e = Engine::default();
        assert_eq!(rt(e.usable(0, &s("/new"))), Ok(true));
        assert_eq!(rt(e.usable(0, &s("/deep"))), Ok(true), "a client that worked isn't tried again for every song");
        // until YouTube refuses one of its addresses midway: the next one is tried first…
        e.refused_midway(&s("/deep"), false);
        assert_eq!(e.clients(), [0, 1]);
        assert_eq!(rt(e.usable(0, &s("/new"))), Ok(true));
        // …and a client whose fresh address is refused midway too is set aside
        e.refused_midway(&s("/deep"), true);
        assert_eq!(e.clients(), [1]);
        e.refused_midway(&fake("https://r.googlevideo.com/a", None), true); // yt-dlp's: nothing to set aside
        assert_eq!(e.clients(), [1]);
    }

    /// The other cause: a song's first megabyte was fetched twice at once, for mpv and ahead, sharing the connection.
    #[test]
    fn fetches_ahead_only_what_mpv_isnt_reading_itself() {
        let body = song();
        let port = fake_youtube(body.clone(), None);
        let e = Engine::default();
        let key = ("dQw4w9WgXcQ".to_string(), Part::Sound);
        let s = fake(&format!("http://127.0.0.1:{port}/new"), Some(body.len() as u64));
        e.keep(&key.0, key.1, s.clone());
        let ahead = || e.cached(&key.0, key.1).unwrap().ahead.map(|a| a.len());
        {
            let (_first, _second) = (Playing::new(&e, key.clone()), Playing::new(&e, key.clone()));
            drop(_second);
            rt(e.fetch_ahead(&key, &s));
            assert_eq!(ahead(), None, "mpv reads it itself");
        }
        rt(e.fetch_ahead(&key, &s));
        assert_eq!(ahead(), Some(AHEAD), "nothing reads it: the first megabyte is kept for later");
    }

    /// On a machine that reaches YouTube: `cargo test --lib real_youtube -- --ignored --nocapture`
    #[test]
    #[ignore = "needs YouTube"]
    fn real_youtube_guest_clients_give_a_playable_stream() {
        let e = Engine::default();
        let mut worked = 0;
        for (i, c) in CLIENTS.iter().enumerate() {
            let started = Instant::now();
            match rt(e.guest(i, "dQw4w9WgXcQ", Part::Sound, 1080)) {
                Ok((s, picture)) => {
                    let ok = rt(probe(&s)) == Ok(true) && picture.is_some_and(|p| rt(probe(&p)) == Ok(true));
                    println!("{}: {} itag {:?}, {:?} bytes, found in {} ms, serves deep in the file: {ok}", c.name, s.mime, s.itag, s.len, started.elapsed().as_millis());
                    worked += ok as usize;
                }
                Err(err) => println!("{}: {err}", c.name),
            }
        }
        assert!(worked > 0, "no guest client gave a stream YouTube serves");
    }

    /// mpv reads streams with ffmpeg's HTTP client: a real song through the server, start to end and from a seek,
    /// and, with the reconnect options mpv.rs gives it, on through a stream the server had to drop midway.
    /// `cargo test --lib ffmpeg_plays -- --ignored`
    #[test]
    #[ignore = "needs ffmpeg"]
    fn ffmpeg_plays_a_song_from_the_server_and_seeks_in_it() {
        let song = Arc::new(std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../test-media/tone_96k24.flac")).unwrap());
        assert!(song.len() > 1 << 20, "the song must reach past the first megabyte");
        // the server mpv plays from, in front of a fake YouTube at `path`; a refused address isn't renewed here
        let server = |path: &'static str| {
            let up = fake_youtube(song.clone(), None);
            let len = song.len() as u64;
            let l = TcpListener::bind("127.0.0.1:0").unwrap();
            let me = l.local_addr().unwrap().port();
            std::thread::spawn(move || {
                for c in l.incoming().flatten() {
                    std::thread::spawn(move || {
                        let mut buf = Vec::new();
                        let (_, _, head, range) = crate::session::read_head(&c, &mut buf).and_then(|h| parse_stream_request(&h, me, "tok")).unwrap();
                        let st = Stream { mime: "audio/flac", ..fake(&format!("http://127.0.0.1:{up}{path}"), Some(len)) };
                        let _ = respond(&c, "dQw4w9WgXcQ", st, head, range.as_deref(), |_| Err("no".into()));
                    });
                }
            });
            format!("http://127.0.0.1:{me}/tok/yt/dQw4w9WgXcQ")
        };
        // seconds of sound ffmpeg decodes (8 kHz mono 16-bit to its output), and what it said
        let ffmpeg = |args: &[&str]| {
            let out = std::process::Command::new("ffmpeg").args(["-v", "error", "-nostdin"]).args(args).args(["-ac", "1", "-ar", "8000", "-f", "s16le", "-"]).output().unwrap();
            (out.status.success(), out.stdout.len() as f64 / 16000.0, String::from_utf8_lossy(&out.stderr).into_owned())
        };
        let url = server("/new");
        let (ok, secs, said) = ffmpeg(&["-i", &url]);
        assert!(ok && (secs - 20.0).abs() < 0.1 && said.is_empty(), "start to end: {secs} s, {said}");
        let (ok, secs, said) = ffmpeg(&["-ss", "12", "-i", &url]);
        assert!(ok && (secs - 8.0).abs() < 0.1 && said.is_empty(), "from a seek to 12 s: {secs} s, {said}");
        // the server drops the stream once, past the first megabyte: without reconnecting, the song ends early…
        let (_, secs, said) = ffmpeg(&["-i", &server("/flaky")]);
        assert!(secs < 15.0 && said.contains("prematurely"), "the drop shows: {secs} s");
        // …and with mpv's reconnect options, ffmpeg asks again from where it stopped and plays to the end
        let (ok, secs, said) = ffmpeg(&["-reconnect", "1", "-reconnect_on_network_error", "1", "-reconnect_delay_max", "4", "-i", &server("/flaky")]);
        assert!(ok && (secs - 20.0).abs() < 0.1, "reconnected: {secs} s, {said}");
    }
}
