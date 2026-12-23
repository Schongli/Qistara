// YT Music: home shelves, search, albums, artists, playlists, radio and (signed in) your library through YouTube
// Music's own web API (InnerTube, the WEB_REMIX client). Only what to show comes from here; the songs play from the
// streaming engine (ytstream.rs).
// One fixed endpoint; every id is checked before it goes into a request. As a guest: no cookies, and the visitor id
// YouTube hands out isn't kept. Signed in (account.rs): the account's cookies and SAPISIDHASH, to this API only.
// Replies are read by walking for the renderers YT Music draws with, wherever they're nested, so a new wrapper
// around a shelf doesn't break the page.
use crate::account::Signed;
use serde::Serialize;
use serde_json::{json, Value};
use std::sync::{Arc, OnceLock};
use std::time::Duration;
use tauri::AppHandle;
use tauri_plugin_http::reqwest::Client;

const BASE: &str = "https://music.youtube.com/youtubei/v1/";
/// The web client's version this was written against; YouTube accepts older ones for a long time.
const CLIENT_VERSION: &str = "1.20260707.12.00";

/// Search filters, as YT Music's own chips send them (fixed values).
const FILTERS: [(&str, &str); 4] = [
    ("songs", "EgWKAQIIAWoMEA4QChADEAQQCRAF"),
    ("albums", "EgWKAQIYAWoMEA4QChADEAQQCRAF"),
    ("artists", "EgWKAQIgAWoMEA4QChADEAQQCRAF"),
    ("playlists", "Eg-KAQwIABAAGAAgACgBMABqChAEEAMQCRAFEAo%3D"),
];

/// Thumbnails come only from these hosts (they're in the CSP's img-src).
const THUMB_HOSTS: [&str; 4] = ["lh3.googleusercontent.com", "yt3.ggpht.com", "yt3.googleusercontent.com", "i.ytimg.com"];

#[derive(Serialize, Debug, PartialEq, Clone)]
pub struct Ref {
    name: String,
    id: Option<String>,
}

/// One thing YT Music shows: a song (a video id to play) or an album, artist or playlist to open.
#[derive(Serialize, Debug, PartialEq, Clone)]
pub struct Item {
    kind: &'static str,
    id: String,
    title: String,
    subtitle: String,
    artists: Vec<Ref>,
    album: Option<Ref>,
    duration: Option<f64>,
    thumb: Option<String>,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct Shelf {
    title: String,
    items: Vec<Item>,
}

/// An album, playlist or artist page.
#[derive(Serialize, Debug, PartialEq, Default)]
pub struct Page {
    title: String,
    subtitle: String,
    artists: Vec<Ref>,
    thumb: Option<String>,
    /// the songs (an album's or playlist's tracks, an artist's top songs)
    tracks: Vec<Item>,
    /// everything else (an artist's albums, singles, similar artists…)
    shelves: Vec<Shelf>,
    /// a long playlist comes a hundred songs at a time: what to ask ytm_more for the rest with
    more: Option<String>,
}

/// What ytm_more brings: more of a playlist's songs or more shelves, and the token for what follows.
#[derive(Serialize, Debug, PartialEq, Default)]
pub struct More {
    tracks: Vec<Item>,
    shelves: Vec<Shelf>,
    more: Option<String>,
}

/// What YT Music suggests while you type: searches, and songs, albums or artists to go to at once.
#[derive(Serialize, Debug, PartialEq, Default)]
pub struct Suggestions {
    searches: Vec<String>,
    items: Vec<Item>,
}

// ---- ids: checked before they reach a request ----

fn chars(s: &str) -> bool {
    s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}
pub fn valid_video(id: &str) -> bool {
    id.len() == 11 && chars(id)
}
pub fn valid_album(id: &str) -> bool {
    id.strip_prefix("MPREb_").is_some_and(|r| (5..=40).contains(&r.len()) && chars(r))
}
pub fn valid_artist(id: &str) -> bool {
    id.strip_prefix("UC").is_some_and(|r| r.len() == 22 && chars(r))
}
/// A playlist as YT Music browses it: VL + PL…, OLAK5uy_… (an album's), RD… (a mix).
pub fn valid_playlist(id: &str) -> bool {
    let id = id.strip_prefix("VL").unwrap_or(id);
    ["PL", "OLAK5uy_", "RD"].iter().any(|p| id.strip_prefix(p).is_some_and(|r| (8..=80).contains(&r.len()) && chars(r)))
}

// ---- reading replies ----

pub fn text(runs: &Value) -> String {
    runs["runs"].as_array().map(|r| r.iter().filter_map(|x| x["text"].as_str()).collect::<String>()).unwrap_or_default().trim().to_string()
}

/// "3:45" or "1:02:03" → seconds.
pub fn seconds(s: &str) -> Option<f64> {
    let parts: Vec<&str> = s.trim().split(':').collect();
    if !(2..=3).contains(&parts.len()) || parts.iter().any(|p| p.is_empty() || !p.bytes().all(|b| b.is_ascii_digit()) || p.len() > 3) {
        return None;
    }
    Some(parts.iter().fold(0.0, |acc, p| acc * 60.0 + p.parse::<f64>().unwrap_or(0.0)))
}

/// Whether a cover URL is https on one of the thumbnail hosts (the same ones the CSP lets the page load).
pub fn thumb_host(url: &str) -> bool {
    url::Url::parse(url).is_ok_and(|u| u.scheme() == "https" && u.host_str().is_some_and(|h| THUMB_HOSTS.contains(&h)))
}

/// The best thumbnail (for square art, asked for at 544 px), from a host the page may load.
fn thumb(v: &Value) -> Option<String> {
    let list = find(v, "thumbnails")?.as_array()?;
    let best = list.iter().max_by_key(|t| t["width"].as_u64().unwrap_or(0))?;
    let url = best["url"].as_str()?;
    let u = url::Url::parse(url).ok()?;
    if u.scheme() != "https" || !u.host_str().is_some_and(|h| THUMB_HOSTS.contains(&h)) {
        return None;
    }
    // lh3/yt3 art takes its size from the URL's tail: ask for one sharp enough for a big header
    Some(match url.rfind("=w") {
        Some(i) if !url.contains("ytimg") => format!("{}=w544-h544-l90-rj", &url[..i]),
        _ => url.to_string(),
    })
}

/// The first value under `key` anywhere inside `v` (depth-first).
pub fn find<'a>(v: &'a Value, key: &str) -> Option<&'a Value> {
    match v {
        Value::Object(m) => m.get(key).or_else(|| m.values().find_map(|x| find(x, key))),
        Value::Array(a) => a.iter().find_map(|x| find(x, key)),
        _ => None,
    }
}

/// What a navigation endpoint points at: ("song", video id) or (kind, browse id).
fn target(nav: &Value) -> Option<(&'static str, String)> {
    if let Some(v) = nav["watchEndpoint"]["videoId"].as_str().filter(|v| valid_video(v)) {
        return Some(("song", v.to_string()));
    }
    let b = &nav["browseEndpoint"];
    let id = b["browseId"].as_str()?;
    let page = b["browseEndpointContextSupportedConfigs"]["browseEndpointContextMusicConfig"]["pageType"].as_str().unwrap_or("");
    let kind = match page {
        "MUSIC_PAGE_TYPE_ALBUM" | "MUSIC_PAGE_TYPE_AUDIOBOOK" => "album",
        "MUSIC_PAGE_TYPE_ARTIST" | "MUSIC_PAGE_TYPE_USER_CHANNEL" => "artist",
        "MUSIC_PAGE_TYPE_PLAYLIST" => "playlist",
        _ if valid_album(id) => "album",
        _ if valid_artist(id) => "artist",
        _ if valid_playlist(id) => "playlist",
        _ => return None,
    };
    let ok = match kind {
        "album" => valid_album(id),
        "artist" => valid_artist(id),
        _ => valid_playlist(id),
    };
    ok.then(|| (kind, id.to_string()))
}

/// Artists, album and duration from a subtitle's runs: "Song • Artist & Artist • Album • 3:45".
fn credits(runs: &[&Value]) -> (Vec<Ref>, Option<Ref>, Option<f64>) {
    let (mut artists, mut album, mut duration) = (Vec::new(), None, None);
    for r in runs {
        let name = r["text"].as_str().unwrap_or_default().trim();
        match target(&r["navigationEndpoint"]) {
            Some(("artist", id)) => artists.push(Ref { name: name.into(), id: Some(id) }),
            Some(("album", id)) => album = Some(Ref { name: name.into(), id: Some(id) }),
            _ => duration = duration.or_else(|| seconds(name)),
        }
    }
    (artists, album, duration)
}

const LABELS: [&str; 10] = ["Song", "Video", "Album", "Single", "EP", "Playlist", "Artist", "Episode", "Lagu", "Video musik"];

/// With no linked artist (often in search), the first plain part of the subtitle that isn't a label or a number.
fn unlinked_artist(subtitle: &str) -> Vec<Ref> {
    subtitle
        .split(" • ")
        .map(str::trim)
        .find(|p| !p.is_empty() && !LABELS.contains(p) && seconds(p).is_none() && !p.ends_with("views") && !p.ends_with("plays"))
        .map(|n| vec![Ref { name: n.into(), id: None }])
        .unwrap_or_default()
}

/// A row in a list (search results, an album's tracks, top songs).
fn list_item(r: &Value) -> Option<Item> {
    let cols: Vec<&Value> = r["flexColumns"].as_array()?.iter().map(|c| &c["musicResponsiveListItemFlexColumnRenderer"]["text"]).collect();
    let first = cols.first()?;
    let title = text(first);
    let video = r["playlistItemData"]["videoId"].as_str().filter(|v| valid_video(v)).map(str::to_owned).or_else(|| {
        first["runs"].as_array().and_then(|a| a.first()).and_then(|x| target(&x["navigationEndpoint"])).filter(|t| t.0 == "song").map(|t| t.1)
    });
    let (kind, id) = match video {
        Some(v) => ("song", v),
        None => target(&r["navigationEndpoint"])?,
    };
    let runs: Vec<&Value> = cols.iter().skip(1).filter_map(|c| c["runs"].as_array()).flatten().collect();
    let subtitle = runs.iter().filter_map(|x| x["text"].as_str()).collect::<String>().trim().to_string();
    let (mut artists, album, mut duration) = credits(&runs);
    if let Some(fixed) = r["fixedColumns"].as_array().and_then(|f| f.first()) {
        duration = duration.or_else(|| seconds(&text(&fixed["musicResponsiveListItemFixedColumnRenderer"]["text"])));
    }
    if artists.is_empty() && kind == "song" {
        artists = unlinked_artist(&subtitle);
    }
    Some(Item { kind, id, title, subtitle, artists, album, duration, thumb: r.get("thumbnail").and_then(thumb) })
}

/// A card in a shelf (home, an artist's albums).
fn card(r: &Value) -> Option<Item> {
    let (kind, id) = target(&r["navigationEndpoint"]).or_else(|| target(&r["title"]["runs"][0]["navigationEndpoint"]))?;
    let runs: Vec<&Value> = r["subtitle"]["runs"].as_array().map(|a| a.iter().collect()).unwrap_or_default();
    let subtitle = text(&r["subtitle"]);
    let (mut artists, album, duration) = credits(&runs);
    if artists.is_empty() && kind != "artist" {
        artists = unlinked_artist(&subtitle);
    }
    Some(Item { kind, id, title: text(&r["title"]), subtitle, artists, album, duration, thumb: r.get("thumbnailRenderer").and_then(thumb) })
}

/// The "Top result" card in search.
fn top_card(r: &Value) -> Option<Item> {
    let (kind, id) = target(&r["title"]["runs"][0]["navigationEndpoint"]).or_else(|| target(&r["onTap"]))?;
    let runs: Vec<&Value> = r["subtitle"]["runs"].as_array().map(|a| a.iter().collect()).unwrap_or_default();
    let (artists, album, duration) = credits(&runs);
    Some(Item { kind, id, title: text(&r["title"]), subtitle: text(&r["subtitle"]), artists, album, duration, thumb: r.get("thumbnail").and_then(thumb) })
}

/// A song in a radio / up-next queue.
fn panel_item(r: &Value) -> Option<Item> {
    let id = r["videoId"].as_str().filter(|v| valid_video(v))?.to_string();
    let runs: Vec<&Value> = r["longBylineText"]["runs"].as_array().map(|a| a.iter().collect()).unwrap_or_default();
    let subtitle = text(&r["longBylineText"]);
    let (mut artists, album, _) = credits(&runs);
    if artists.is_empty() {
        artists = unlinked_artist(&subtitle);
    }
    Some(Item { kind: "song", id, title: text(&r["title"]), subtitle, artists, album, duration: seconds(&text(&r["lengthText"])), thumb: thumb(&r["thumbnail"]) })
}

fn items_of(list: &Value) -> Vec<Item> {
    list.as_array()
        .into_iter()
        .flatten()
        .filter_map(|x| {
            x.get("musicResponsiveListItemRenderer").and_then(list_item).or_else(|| x.get("musicTwoRowItemRenderer").and_then(card)).or_else(|| {
                let p = x.get("playlistPanelVideoRenderer").or_else(|| x["playlistPanelVideoWrapperRenderer"]["primaryRenderer"].get("playlistPanelVideoRenderer"));
                p.and_then(panel_item)
            })
        })
        .collect()
}

const SHELVES: [&str; 5] = ["musicShelfRenderer", "musicCarouselShelfRenderer", "musicPlaylistShelfRenderer", "gridRenderer", "musicCardShelfRenderer"];

/// Every shelf in a reply, in order, with its title.
fn shelves(v: &Value, out: &mut Vec<Shelf>) {
    match v {
        Value::Object(m) => {
            for (k, x) in m {
                if !SHELVES.contains(&k.as_str()) {
                    shelves(x, out);
                    continue;
                }
                let title = [&x["title"], &x["header"]["musicCarouselShelfBasicHeaderRenderer"]["title"], &x["header"]["gridHeaderRenderer"]["title"]]
                    .into_iter()
                    .map(text)
                    .find(|t| !t.is_empty())
                    .unwrap_or_default();
                let items = if k == "musicCardShelfRenderer" {
                    let mut it: Vec<Item> = top_card(x).into_iter().collect();
                    it.extend(items_of(&x["contents"]));
                    it
                } else {
                    items_of(if x["contents"].is_array() { &x["contents"] } else { &x["items"] })
                };
                if !items.is_empty() {
                    out.push(Shelf { title: if k == "musicCardShelfRenderer" { "Top result".into() } else { title }, items });
                }
            }
        }
        Value::Array(a) => a.iter().for_each(|x| shelves(x, out)),
        _ => {}
    }
}

pub fn parse_shelves(v: &Value) -> Vec<Shelf> {
    let mut out = Vec::new();
    shelves(v, &mut out);
    out
}

const HEADERS: [&str; 5] = ["musicResponsiveHeaderRenderer", "musicDetailHeaderRenderer", "musicImmersiveHeaderRenderer", "musicVisualHeaderRenderer", "musicEditablePlaylistDetailHeaderRenderer"];

/// An album, playlist or artist page: its header, its songs, its other shelves.
pub fn parse_page(v: &Value) -> Page {
    let header = HEADERS.iter().find_map(|h| find(v, h)).cloned().unwrap_or(Value::Null);
    // an editable playlist wraps the real header
    let header = find(&header, "musicResponsiveHeaderRenderer").cloned().unwrap_or(header);
    let strap: Vec<&Value> = header["straplineTextOne"]["runs"].as_array().map(|a| a.iter().collect()).unwrap_or_default();
    let sub: Vec<&Value> = header["subtitle"]["runs"].as_array().map(|a| a.iter().collect()).unwrap_or_default();
    let mut artists = credits(&strap).0;
    if artists.is_empty() {
        artists = credits(&sub).0;
    }
    if artists.is_empty() {
        artists = strap.iter().filter_map(|r| r["text"].as_str()).map(str::trim).filter(|t| !t.is_empty() && *t != "•").take(1).map(|n| Ref { name: n.into(), id: None }).collect();
    }
    let thumb_of = header.get("thumbnail").or_else(|| header.get("foregroundThumbnail")).and_then(thumb);
    let mut page = Page { title: text(&header["title"]), subtitle: text(&header["subtitle"]), artists, thumb: thumb_of, ..Default::default() };
    for shelf in parse_shelves(v) {
        let songs = shelf.items.iter().all(|i| i.kind == "song");
        if songs && page.tracks.is_empty() {
            page.tracks = shelf.items;
        } else {
            page.shelves.push(shelf);
        }
    }
    page.more = find(v, "musicPlaylistShelfRenderer").and_then(token);
    // album tracks carry neither the artist nor the art: they're the album's
    for t in &mut page.tracks {
        if t.artists.is_empty() {
            t.artists = page.artists.clone();
        }
        if t.thumb.is_none() {
            t.thumb = page.thumb.clone();
        }
    }
    page
}

/// The token YouTube hands out for what comes next. It goes back to YouTube in a request's body, as it came.
fn token(v: &Value) -> Option<String> {
    let t = find(v, "nextContinuationData").map(|c| &c["continuation"]).or_else(|| find(find(v, "continuationItemRenderer")?, "token"))?.as_str()?;
    valid_token(t).then(|| t.to_string())
}

fn valid_token(t: &str) -> bool {
    (1..=8192).contains(&t.len()) && t.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_%=.".contains(&b))
}

pub fn parse_more(v: &Value) -> More {
    let rows = find(v, "continuationItems").or_else(|| find(v, "musicPlaylistShelfContinuation").map(|s| &s["contents"]));
    let tracks = rows.map(items_of).unwrap_or_default();
    More { shelves: if tracks.is_empty() { parse_shelves(v) } else { vec![] }, tracks, more: token(v) }
}

pub fn parse_suggestions(v: &Value) -> Suggestions {
    let rows = v["contents"].as_array().into_iter().flatten().filter_map(|s| s["searchSuggestionsSectionRenderer"]["contents"].as_array()).flatten();
    let mut out = Suggestions::default();
    for r in rows {
        if let Some(i) = r.get("musicResponsiveListItemRenderer").and_then(list_item) {
            out.items.push(i);
        } else if let Some(q) = find(r, "searchEndpoint").and_then(|e| e["query"].as_str()) {
            out.searches.push(q.to_string());
        }
    }
    out
}

pub fn parse_radio(v: &Value) -> Vec<Item> {
    find(v, "playlistPanelRenderer").map(|p| items_of(&p["contents"])).unwrap_or_default()
}

// ---- requests ----

/// "en" or "id": the language YT Music answers in (titles of shelves, "Song", "Album").
fn language(hl: &str) -> &'static str {
    if hl == "id" { "id" } else { "en" }
}

async fn call(endpoint: &str, hl: &str, extra: Value) -> Result<Value, String> {
    call_as(None, endpoint, hl, extra).await
}

const ORIGIN: &str = "https://music.youtube.com";

/// One client for the whole run, so a page or a search reuses the open connection instead of making a new one.
pub fn http() -> &'static Client {
    static HTTP: OnceLock<Client> = OnceLock::new();
    HTTP.get_or_init(|| Client::builder().user_agent(crate::UA).timeout(Duration::from_secs(15)).build().unwrap_or_default())
}

/// An InnerTube request, as a guest or (signed in, account.rs) with the account's cookies and the SAPISIDHASH
/// YouTube's web player sends: those go to music.youtube.com's own API only.
async fn call_as(account: Option<&Signed>, endpoint: &str, hl: &str, extra: Value) -> Result<Value, String> {
    let mut body = json!({ "context": { "client": { "clientName": "WEB_REMIX", "clientVersion": CLIENT_VERSION, "hl": language(hl) } } });
    if let (Some(b), Some(e)) = (body.as_object_mut(), extra.as_object()) {
        b.extend(e.clone());
    }
    let mut req = http()
        .post(format!("{BASE}{endpoint}?prettyPrint=false"))
        .header("Content-Type", "application/json")
        .header("Origin", ORIGIN);
    if let Some((a, auth)) = account.and_then(|a| a.authorization(ORIGIN).map(|h| (a, h))) {
        req = req.header("Cookie", a.header()).header("Authorization", auth).header("X-Origin", ORIGIN).header("X-Goog-AuthUser", "0");
    }
    let r = req
        .body(body.to_string())
        .send()
        .await
        .map_err(|_| "YT Music didn't answer. Check your connection.".to_string())?;
    if !r.status().is_success() {
        return Err(match r.status().as_u16() {
            401 | 403 if account.is_some() => "YouTube no longer accepts this sign-in. Sign in again in Providers.".to_string(),
            n => format!("YT Music refused the request ({n})."),
        });
    }
    let text = r.text().await.map_err(|_| "YT Music's reply was cut off.".to_string())?;
    serde_json::from_str(&text).map_err(|_| "Unexpected reply from YT Music.".to_string())
}

/// The signed-in account, if there is one: YT Music is then yours (Home, your playlists, Liked Music).
fn me(app: &AppHandle) -> Option<Arc<Signed>> {
    crate::account::signed(app)
}

/// The name and picture of a freshly signed-in account (account.rs).
pub async fn account_info(a: &Signed) -> Result<crate::account::Info, String> {
    crate::account::parse_account_menu(&call_as(Some(a), "account/account_menu", "en", json!({})).await?).ok_or_else(|| "no account in YouTube's reply".into())
}

#[tauri::command]
pub async fn ytm_home(app: AppHandle, hl: String) -> Result<More, String> {
    let v = call_as(me(&app).as_deref(), "browse", &hl, json!({ "browseId": "FEmusic_home" })).await?;
    Ok(More { tracks: vec![], shelves: parse_shelves(&v), more: token(&v) })
}

/// The next songs of a long playlist, or the next shelves of Home.
#[tauri::command]
pub async fn ytm_more(app: AppHandle, more: String, hl: String) -> Result<More, String> {
    if !valid_token(&more) {
        return Err("bad continuation".into());
    }
    Ok(parse_more(&call_as(me(&app).as_deref(), "browse", &hl, json!({ "continuation": more })).await?))
}

/// Suggestions while you type in YT Music's search. Always asked as a guest.
#[tauri::command]
pub async fn ytm_suggest(query: String, hl: String) -> Result<Suggestions, String> {
    let q: String = query.chars().filter(|c| !c.is_control()).take(200).collect();
    if q.trim().is_empty() {
        return Ok(Suggestions::default());
    }
    Ok(parse_suggestions(&call("music/get_search_suggestions", &hl, json!({ "input": q })).await?))
}

#[tauri::command]
pub async fn ytm_search(app: AppHandle, query: String, filter: Option<String>, hl: String) -> Result<Vec<Shelf>, String> {
    let q: String = query.chars().filter(|c| !c.is_control()).collect();
    let q = q.trim();
    if q.is_empty() || q.chars().count() > 200 {
        return Err("Type what to search for.".into());
    }
    let mut extra = json!({ "query": q });
    if let Some(f) = filter.as_deref() {
        let params = FILTERS.iter().find(|(n, _)| *n == f).ok_or("Unknown search filter.")?.1;
        extra["params"] = json!(params);
    }
    Ok(parse_shelves(&call_as(me(&app).as_deref(), "search", &hl, extra).await?))
}

#[tauri::command]
pub async fn ytm_album(app: AppHandle, id: String, hl: String) -> Result<Page, String> {
    if !valid_album(&id) {
        return Err("bad album id".into());
    }
    Ok(parse_page(&call_as(me(&app).as_deref(), "browse", &hl, json!({ "browseId": id })).await?))
}

#[tauri::command]
pub async fn ytm_artist(app: AppHandle, id: String, hl: String) -> Result<Page, String> {
    if !valid_artist(&id) {
        return Err("bad artist id".into());
    }
    Ok(parse_page(&call_as(me(&app).as_deref(), "browse", &hl, json!({ "browseId": id })).await?))
}

#[tauri::command]
pub async fn ytm_playlist(app: AppHandle, id: String, hl: String) -> Result<Page, String> {
    let account = me(&app);
    // your Liked Music: only when signed in
    if !(valid_playlist(&id) || (id == LIKED && account.is_some())) {
        return Err("bad playlist id".into());
    }
    let id = if id.starts_with("VL") { id } else { format!("VL{id}") };
    let mut page = parse_page(&call_as(account.as_deref(), "browse", &hl, json!({ "browseId": id })).await?);
    if id == format!("VL{LIKED}") && page.title.is_empty() {
        page.title = "Liked Music".into();
    }
    Ok(page)
}

/// The browse id of a song's lyrics page (MPLY…) in its "next" reply, if YT Music has lyrics for it.
pub fn lyrics_page(v: &Value) -> Option<String> {
    match v {
        Value::Object(m) => m
            .get("browseId")
            .and_then(Value::as_str)
            .filter(|b| b.starts_with("MPLY") && b.len() <= 64 && b.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'))
            .map(str::to_owned)
            .or_else(|| m.values().find_map(lyrics_page)),
        Value::Array(a) => a.iter().find_map(lyrics_page),
        _ => None,
    }
}

/// The lyrics on a lyrics page: plain lines (the web client has no timings); not the "Source: …" footer.
pub fn parse_lyrics(v: &Value) -> Option<String> {
    let shelf = find(v, "musicDescriptionShelfRenderer")?;
    let text: String = shelf["description"]["runs"].as_array()?.iter().filter_map(|r| r["text"].as_str()).collect();
    let text = text.replace("\r\n", "\n");
    (!text.trim().is_empty()).then_some(text)
}

/// A YouTube song's lyrics from YT Music (Settings › Lyrics › YT Music): only the video id is sent.
pub async fn lyrics(id: &str) -> Result<String, String> {
    if !valid_video(id) {
        return Err("bad video id".into());
    }
    let next = call("next", "en", json!({ "videoId": id, "isAudioOnly": true })).await?;
    let Some(page) = lyrics_page(&next) else { return Ok(String::new()) };
    Ok(parse_lyrics(&call("browse", "en", json!({ "browseId": page })).await?).unwrap_or_default())
}

/// Songs that follow on from one: YT Music's own radio for it.
#[tauri::command]
pub async fn ytm_radio(app: AppHandle, id: String, hl: String) -> Result<Vec<Item>, String> {
    if !valid_video(&id) {
        return Err("bad video id".into());
    }
    let r = call_as(me(&app).as_deref(), "next", &hl, json!({ "videoId": id, "playlistId": format!("RDAMVM{id}"), "isAudioOnly": true })).await?;
    Ok(parse_radio(&r).into_iter().filter(|i| i.id != id).collect())
}

/// Liked Music, the playlist of songs you liked.
const LIKED: &str = "LM";
/// Your library's pages: the playlists, albums and artists you saved or follow.
const LIBRARY: [(&str, &str); 3] = [("FEmusic_liked_playlists", "Playlists"), ("FEmusic_liked_albums", "Albums"), ("FEmusic_library_corpus_artists", "Artists")];

/// Your library's shelves, Liked Music first, from what each library page holds.
pub fn library_shelves(pages: Vec<(&str, Value)>) -> Vec<Shelf> {
    let liked = Item { kind: "playlist", id: LIKED.into(), title: "Liked Music".into(), subtitle: "Songs you liked".into(), artists: vec![], album: None, duration: None, thumb: None };
    let mut out = vec![];
    for (title, v) in pages {
        let mut items: Vec<Item> = parse_shelves(&v).into_iter().flat_map(|s| s.items).collect();
        if title == "Playlists" {
            items.retain(|i| i.id != LIKED);
            items.insert(0, liked.clone());
        }
        if !items.is_empty() {
            out.push(Shelf { title: title.into(), items });
        }
    }
    out
}

/// Your YT Music library (signed in only).
#[tauri::command]
pub async fn ytm_library(app: AppHandle, hl: String) -> Result<Vec<Shelf>, String> {
    let account = me(&app).ok_or("Sign in to YouTube in Providers to see your library.")?;
    let asks: Vec<_> = LIBRARY
        .iter()
        .map(|(id, title)| {
            let (a, hl) = (account.clone(), hl.clone());
            (*title, tauri::async_runtime::spawn(async move { call_as(Some(&a), "browse", &hl, json!({ "browseId": id })).await }))
        })
        .collect();
    let mut pages = vec![];
    for (title, ask) in asks {
        pages.push((title, ask.await.map_err(|e| e.to_string())??));
    }
    Ok(library_shelves(pages))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_a_songs_lyrics_page_and_reads_its_lines() {
        let next = serde_json::json!({ "contents": { "tabs": [
            { "tabRenderer": { "endpoint": { "browseEndpoint": { "browseId": "MPTRt_upnext" } } } },
            { "tabRenderer": { "endpoint": { "browseEndpoint": { "browseId": "MPLYt_abc123-_X" } } } },
        ] } });
        assert_eq!(lyrics_page(&next).as_deref(), Some("MPLYt_abc123-_X"));
        assert_eq!(lyrics_page(&serde_json::json!({ "browseId": "MPLYt/../x" })), None);
        assert_eq!(lyrics_page(&serde_json::json!({ "browseId": "FEmusic_home" })), None);
        let page = serde_json::json!({ "contents": { "sectionListRenderer": { "contents": [{ "musicDescriptionShelfRenderer": {
            "description": { "runs": [{ "text": "first line\r\nsecond line" }] },
            "footer": { "runs": [{ "text": "Source: LyricFind" }] } } }] } } });
        assert_eq!(parse_lyrics(&page).as_deref(), Some("first line\nsecond line"));
        assert_eq!(parse_lyrics(&serde_json::json!({})), None);
    }

    #[test]
    fn only_thumbnail_hosts_count_as_covers_to_fetch() {
        assert!(thumb_host("https://i.ytimg.com/vi/abcdefghijk/mqdefault.jpg"));
        assert!(thumb_host("https://lh3.googleusercontent.com/x=w544-h544"));
        for bad in ["http://i.ytimg.com/vi/x.jpg", "https://evil.example/i.ytimg.com", "https://i.ytimg.com.evil.example/x", "file:///etc/passwd", "stream:abc.jpg", ""] {
            assert!(!thumb_host(bad), "{bad}");
        }
    }

    fn fixture(name: &str) -> Value {
        let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/ytm").join(name);
        serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
    }

    #[test]
    fn checks_every_id_before_it_reaches_a_request() {
        assert!(valid_video("dQw4w9WgXcQ") && !valid_video("dQw4w9WgXc") && !valid_video("dQw4w9WgX/Q"));
        assert!(valid_album("MPREb_4pL8gzRtw1p") && !valid_album("MPREb_../../x") && !valid_album("PL123"));
        assert!(valid_artist("UCuAXFkgsw1L7xaCfnd5JJOw") && !valid_artist("UCshort") && !valid_artist("UCuAXFkgsw1L7xaCfnd5JJO?"));
        for ok in ["VLPLx0sYbCqOb8TBPRdmBHs5Iftvv9TPboYG", "OLAK5uy_kIIM2ZZxUw0PyXpG9N11HNeH2nVRYTRWk", "RDCLAK5uy_kmPRjHDECIcuVwnKsx2Ng7fyNgFKWNJFs"] {
            assert!(valid_playlist(ok), "{ok}");
        }
        for bad in ["VLLM", "PL", "XX123456789", "PLabc def123", "PL/../../browse"] {
            assert!(!valid_playlist(bad), "{bad}");
        }
    }

    #[test]
    fn reads_home_shelves() {
        let s = parse_shelves(&fixture("home.json"));
        assert_eq!(s.iter().map(|s| s.title.as_str()).collect::<Vec<_>>(), ["Quick picks", "Albums for you"]);
        let song = &s[0].items[0];
        assert_eq!((song.kind, song.id.as_str(), song.title.as_str()), ("song", "dQw4w9WgXcQ", "Never Gonna Give You Up"));
        assert_eq!(song.artists, [Ref { name: "Rick Astley".into(), id: Some("UCuAXFkgsw1L7xaCfnd5JJOw".into()) }]);
        assert_eq!(song.album.as_ref().map(|a| a.name.as_str()), Some("Whenever You Need Somebody"));
        // square art is asked for at a size fit for a header
        assert_eq!(song.thumb.as_deref(), Some("https://lh3.googleusercontent.com/abc=w544-h544-l90-rj"));
        let album = &s[1].items[0];
        assert_eq!((album.kind, album.id.as_str(), album.subtitle.as_str()), ("album", "MPREb_4pL8gzRtw1p", "Album • Rick Astley"));
        // a card pointing somewhere odd, and a thumbnail from another host, are dropped
        assert_eq!(s[1].items.len(), 1);
        assert_eq!(s[1].items[0].thumb, None);
    }

    #[test]
    fn reads_search_results_with_a_top_result() {
        let s = parse_shelves(&fixture("search.json"));
        assert_eq!(s[0].title, "Top result");
        assert_eq!((s[0].items[0].kind, s[0].items[0].id.as_str()), ("artist", "UCuAXFkgsw1L7xaCfnd5JJOw"));
        let songs = &s[1];
        assert_eq!(songs.title, "Songs");
        let t = &songs.items[0];
        assert_eq!((t.kind, t.duration, t.artists[0].name.as_str()), ("song", Some(213.0), "Rick Astley"));
        // no linked artist: the subtitle's first plain part, not the "Song" label
        assert_eq!(songs.items[1].artists, [Ref { name: "Various".into(), id: None }]);
    }

    #[test]
    fn reads_an_album_page_and_gives_tracks_its_artist_and_art() {
        let p = parse_page(&fixture("album.json"));
        assert_eq!((p.title.as_str(), p.subtitle.as_str()), ("Whenever You Need Somebody", "Album • 1987"));
        assert_eq!(p.artists[0].id.as_deref(), Some("UCuAXFkgsw1L7xaCfnd5JJOw"));
        assert_eq!(p.tracks.len(), 2);
        assert_eq!((p.tracks[1].title.as_str(), p.tracks[1].duration), ("Whenever You Need Somebody", Some(234.0)));
        assert_eq!(p.tracks[1].artists, p.artists);
        assert_eq!(p.tracks[1].thumb, p.thumb);
    }

    #[test]
    fn reads_a_long_playlist_page_by_page() {
        let f = fixture("playlist_more.json");
        let first = parse_page(&f["first"]);
        assert_eq!(first.tracks.len(), 1);
        assert!(first.more.as_deref().is_some_and(|t| t.starts_with("4qmFsg")));
        let next = parse_more(&f["next"]);
        assert_eq!((next.tracks.len(), next.shelves.len(), next.more), (2, 0, None));
        assert!(next.tracks.iter().all(|t| t.kind == "song" && !t.title.is_empty() && t.duration.is_some()));
        // Home's next shelves come wrapped another way
        let home = json!({ "continuationContents": fixture("home.json"), "continuations": [{ "nextContinuationData": { "continuation": "4qmFsgKhAR%3D" } }] });
        let more = parse_more(&home);
        assert_eq!((more.tracks.len(), more.shelves.len(), more.more.as_deref()), (0, 2, Some("4qmFsgKhAR%3D")));
        for bad in ["", "a b", "x\"y", &"a".repeat(9000)] {
            assert!(!valid_token(bad));
        }
    }

    #[test]
    fn reads_suggestions_and_things_to_go_to() {
        let s = parse_suggestions(&fixture("suggest.json"));
        assert_eq!(s.searches, ["tame impala", "tame impala loser", "tame impala dracula"]);
        assert_eq!(s.items.len(), 3);
        assert!(s.items.iter().any(|i| i.kind == "artist") && s.items.iter().any(|i| i.kind == "song"), "{:?}", s.items);
    }

    #[test]
    fn reads_an_artist_page() {
        let p = parse_page(&fixture("artist.json"));
        assert_eq!(p.title, "Rick Astley");
        assert_eq!(p.tracks[0].id, "dQw4w9WgXcQ");
        assert_eq!(p.shelves.iter().map(|s| s.title.as_str()).collect::<Vec<_>>(), ["Albums"]);
    }

    #[test]
    fn reads_a_radio_queue() {
        let r = parse_radio(&fixture("radio.json"));
        assert_eq!(r.iter().map(|i| i.id.as_str()).collect::<Vec<_>>(), ["dQw4w9WgXcQ", "yPYZpwSpKmA"]);
        assert_eq!((r[1].duration, r[1].artists[0].name.as_str()), (Some(201.0), "Rick Astley"));
    }

    #[test]
    fn fuzz_odd_replies_never_panic() {
        let all = ["home.json", "search.json", "album.json", "artist.json", "radio.json", "suggest.json", "playlist_more.json"].map(fixture);
        let mut x = 0x1234_5678u32;
        for _ in 0..400 {
            for f in &all {
                let mut v = f.clone();
                // knock out or replace random parts
                fn walk(v: &mut Value, x: &mut u32) {
                    *x ^= *x << 13;
                    *x ^= *x >> 17;
                    *x ^= *x << 5;
                    match v {
                        Value::Object(m) => {
                            if (*x).is_multiple_of(7)
                                && let Some(k) = m.keys().next().cloned() {
                                    m.insert(k, json!(null));
                                }
                            m.values_mut().for_each(|c| walk(c, x));
                        }
                        Value::Array(a) => a.iter_mut().for_each(|c| walk(c, x)),
                        Value::String(s) if (*x).is_multiple_of(11) => *s = "1:2:3:4".into(),
                        _ => {}
                    }
                }
                walk(&mut v, &mut x);
                let _ = (parse_shelves(&v), parse_page(&v), parse_radio(&v), parse_more(&v), parse_suggestions(&v), crate::ytweb::videos(&v));
            }
        }
    }

    #[test]
    #[ignore = "network: run on purpose to see YT Music still answers in the shapes this reads"]
    fn live_guest_api_answers() {
        use tauri::async_runtime::block_on;
        let home = parse_shelves(&block_on(call("browse", "en", json!({ "browseId": "FEmusic_home" }))).unwrap());
        assert!(!home.is_empty());
        let found = parse_shelves(&block_on(call("search", "en", json!({ "query": "Rick Astley", "params": FILTERS[0].1 }))).unwrap());
        let song = found.iter().flat_map(|s| &s.items).find(|i| i.kind == "song").unwrap().clone();
        let radio = block_on(call("next", "en", json!({ "videoId": song.id, "playlistId": format!("RDAMVM{}", song.id), "isAudioOnly": true }))).unwrap();
        assert!(!parse_radio(&radio).is_empty());
    }

    #[test]
    fn shows_your_library_with_liked_music_first() {
        let playlists = json!({ "gridRenderer": { "items": [
            { "musicTwoRowItemRenderer": { "title": { "runs": [{ "text": "Liked Music" }] }, "navigationEndpoint": { "browseEndpoint": { "browseId": "VLLM" } } } },
            { "musicTwoRowItemRenderer": { "title": { "runs": [{ "text": "Road trip" }] }, "subtitle": { "runs": [{ "text": "Playlist" }] },
              "navigationEndpoint": { "browseEndpoint": { "browseId": "VLPLx0sYbCqOb8TBPRdmBHs5Iftvv9TPboYG",
                "browseEndpointContextSupportedConfigs": { "browseEndpointContextMusicConfig": { "pageType": "MUSIC_PAGE_TYPE_PLAYLIST" } } } } } },
        ] } });
        let shelves = library_shelves(vec![("Playlists", playlists), ("Albums", json!({})), ("Artists", json!({}))]);
        assert_eq!(shelves.len(), 1, "empty pages make no shelf");
        let ids: Vec<&str> = shelves[0].items.iter().map(|i| i.id.as_str()).collect();
        assert_eq!(ids, [LIKED, "VLPLx0sYbCqOb8TBPRdmBHs5Iftvv9TPboYG"]);
        // even a library without playlists of its own has Liked Music
        assert_eq!(library_shelves(vec![("Playlists", json!({}))])[0].items[0].title, "Liked Music");
    }
}
