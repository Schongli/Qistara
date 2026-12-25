// Jellyfin, for servers.rs: signed in with your name and password (which the server trades for a token; the password isn't
// kept) or with Quick Connect. The token goes in the Authorization header, and in the address only where mpv fetches a
// song. Servers from 10.9 on, through 12, which no longer takes the older ways to sign a request.
use crate::servers::{client, lossless, plain, valid_id, Call, Card, Login, Page, Song, Sort, PAGE};
use serde_json::{json, Value};
use tauri_plugin_http::reqwest::{Method, StatusCode};

/// Jellyfin counts time in ten-millionths of a second.
const TICKS: f64 = 10_000_000.0;
const NOT: &str = "That address doesn't answer like a Jellyfin server.";

fn authorization(device: &str, token: Option<&str>) -> String {
    let token = token.map(|t| format!(", Token=\"{t}\"")).unwrap_or_default();
    format!("MediaBrowser Client=\"Qistara\", Device=\"Qistara\", DeviceId=\"{device}\", Version=\"{}\"{token}", env!("CARGO_PKG_VERSION"))
}

async fn send(method: Method, address: &str, path: &str, query: &[(&str, String)], auth: String, body: Option<Value>) -> Result<(StatusCode, Value), String> {
    let mut r = client().request(method, format!("{address}{path}")).query(query).header("Authorization", auth);
    if let Some(b) = body {
        r = r.header("Content-Type", "application/json").body(b.to_string());
    }
    let r = r.send().await.map_err(plain)?;
    let status = r.status();
    Ok((status, serde_json::from_str(&r.text().await.map_err(plain)?).unwrap_or_default()))
}

async fn ask(l: &Login, method: Method, path: &str, query: &[(&str, String)], body: Option<Value>) -> Result<Value, String> {
    match send(method, &l.server.address, path, query, authorization(&l.server.device, Some(&l.secret)), body).await? {
        (s, j) if s.is_success() => Ok(j),
        (StatusCode::UNAUTHORIZED, _) => Err("Sign in to this server again.".into()),
        (s, _) => Err(format!("The server answered {}.", s.as_u16())),
    }
}
async fn get(l: &Login, path: &str, query: &[(&str, String)]) -> Result<Value, String> {
    ask(l, Method::GET, path, query, None).await
}

/// What a Jellyfin server calls itself. None: it's something else.
pub async fn who(address: &str) -> Result<Option<String>, String> {
    let r = client().get(format!("{address}/System/Info/Public")).timeout(std::time::Duration::from_secs(8)).send().await.map_err(plain)?;
    let j: Value = serde_json::from_str(&r.text().await.map_err(plain)?).unwrap_or_default();
    Ok((j["ProductName"] == "Jellyfin Server").then(|| j["ServerName"].as_str().unwrap_or("Jellyfin").chars().take(60).collect()))
}

pub struct SignedIn {
    pub user: String,
    pub account: String,
    pub token: String,
}

fn signed_in(j: &Value) -> Result<SignedIn, String> {
    let s = |v: &Value| v.as_str().map(String::from);
    // (the token goes into a header and an address as it is)
    match (s(&j["User"]["Name"]), s(&j["User"]["Id"]).filter(|i| valid_id(i)), s(&j["AccessToken"]).filter(|t| valid_id(t))) {
        (Some(user), Some(account), Some(token)) => Ok(SignedIn { user, account, token }),
        _ => Err(NOT.into()),
    }
}

pub async fn sign_in(address: &str, user: &str, password: &str, device: &str) -> Result<SignedIn, String> {
    // (an account without a password is allowed there)
    let body = json!({ "Username": user, "Pw": password });
    match send(Method::POST, address, "/Users/AuthenticateByName", &[], authorization(device, None), Some(body)).await? {
        (s, j) if s.is_success() => signed_in(&j),
        (StatusCode::UNAUTHORIZED, _) => Err("Wrong user name or password.".into()),
        (s, _) => Err(format!("The server answered {}.", s.as_u16())),
    }
}

/// A Quick Connect code to type in where you're signed in already, and the secret that goes with it.
pub async fn quick_begin(address: &str, device: &str) -> Result<(String, String), String> {
    let (s, j) = send(Method::POST, address, "/QuickConnect/Initiate", &[], authorization(device, None), None).await?;
    if s == StatusCode::UNAUTHORIZED {
        return Err("Quick Connect is turned off on this server. Sign in with your password.".into());
    }
    let hex = |v: &Value| v.as_str().filter(|t| valid_id(t)).map(String::from);
    hex(&j["Code"]).zip(hex(&j["Secret"])).ok_or_else(|| NOT.into())
}

/// None until the code has been typed in.
pub async fn quick_check(address: &str, secret: &str, device: &str) -> Result<Option<SignedIn>, String> {
    let (s, j) = send(Method::GET, address, "/QuickConnect/Connect", &[("secret", secret.into())], authorization(device, None), None).await?;
    if !s.is_success() {
        return Err("The code has run out. Ask for a new one.".into());
    }
    if j["Authenticated"] != true {
        return Ok(None);
    }
    let (s, j) = send(Method::POST, address, "/Users/AuthenticateWithQuickConnect", &[], authorization(device, None), Some(json!({ "Secret": secret }))).await?;
    if s.is_success() { signed_in(&j).map(Some) } else { Err(format!("The server answered {}.", s.as_u16())) }
}

/// Best effort: the token is deleted here either way.
pub async fn sign_out(l: &Login) {
    let _ = ask(l, Method::POST, "/Sessions/Logout", &[], None).await;
}

fn text(v: &Value) -> String {
    v.as_str().unwrap_or_default().trim().to_string()
}
fn id(v: &Value) -> Option<String> {
    v.as_str().filter(|i| valid_id(i)).map(String::from)
}
fn list(v: &Value) -> impl Iterator<Item = &Value> {
    v.as_array().into_iter().flatten()
}
fn num(v: &Value) -> Option<u32> {
    v.as_u64().and_then(|n| u32::try_from(n).ok()).filter(|n| *n > 0)
}
fn names(v: &Value) -> String {
    list(v).filter_map(Value::as_str).collect::<Vec<_>>().join(", ")
}

/// A picture is named by its item and the tag that changes with it. A song's is its own or its album's.
fn cover_of(i: &Value) -> Option<String> {
    let own = id(&i["Id"]).zip(id(&i["ImageTags"]["Primary"]));
    let (item, tag) = own.or_else(|| id(&i["AlbumId"]).zip(id(&i["AlbumPrimaryImageTag"])))?;
    Some(format!("{item}.{tag}"))
}

fn song(s: &Value) -> Option<Song> {
    let stream = list(&s["MediaSources"][0]["MediaStreams"]).find(|m| m["Type"] == "Audio").unwrap_or(&Value::Null);
    let codec = text(&stream["Codec"]);
    let codec = if codec.is_empty() { text(&s["Container"]) } else { codec };
    let artists = names(&s["Artists"]);
    Some(Song {
        id: id(&s["Id"])?,
        title: text(&s["Name"]),
        artist: if artists.is_empty() { text(&s["AlbumArtist"]) } else { artists },
        artist_id: id(&s["ArtistItems"][0]["Id"]).or_else(|| id(&s["AlbumArtists"][0]["Id"])),
        album: text(&s["Album"]),
        album_id: id(&s["AlbumId"]),
        track: num(&s["IndexNumber"]),
        disc: num(&s["ParentIndexNumber"]),
        duration: s["RunTimeTicks"].as_f64().unwrap_or(0.0) / TICKS,
        year: num(&s["ProductionYear"]).map(|y| y as i32),
        genre: text(&s["Genres"][0]),
        lossless: lossless(&codec),
        codec: codec.to_uppercase(),
        bitrate: num(&stream["BitRate"]).map(|b| b / 1000),
        sample_rate: num(&stream["SampleRate"]),
        bit_depth: num(&stream["BitDepth"]).and_then(|b| u8::try_from(b).ok()),
        channels: num(&stream["Channels"]).and_then(|c| u8::try_from(c).ok()),
        cover: cover_of(s),
        loved: s["UserData"]["IsFavorite"] == true,
    })
}

fn card(i: &Value) -> Option<Card> {
    let kind = match i["Type"].as_str()? {
        "MusicAlbum" => "album",
        "MusicArtist" => "artist",
        "Playlist" => "playlist",
        _ => return None,
    };
    let by = text(&i["AlbumArtist"]);
    Some(Card {
        kind,
        id: id(&i["Id"])?,
        title: text(&i["Name"]),
        by: if by.is_empty() { names(&i["Artists"]) } else { by },
        by_id: id(&i["AlbumArtists"][0]["Id"]),
        year: num(&i["ProductionYear"]).filter(|_| kind == "album").map(|y| y as i32),
        count: num(&i["ChildCount"]).or_else(|| num(&i["AlbumCount"])),
        cover: cover_of(i),
        loved: i["UserData"]["IsFavorite"] == true,
    })
}

/// The album a song is on, as a card.
fn album_of(s: &Value) -> Option<Card> {
    let cover = id(&s["AlbumId"]).zip(id(&s["AlbumPrimaryImageTag"])).map(|(a, tag)| format!("{a}.{tag}"));
    Some(Card { kind: "album", id: id(&s["AlbumId"])?, title: text(&s["Album"]), by: text(&s["AlbumArtist"]), by_id: id(&s["AlbumArtists"][0]["Id"]), cover, ..Default::default() })
}

const SONG_FIELDS: &str = "MediaSources,Genres";

pub async fn call(l: &Login, call: &Call) -> Result<Page, String> {
    let me = ("userId", l.server.account.clone());
    let of = |kind: &str| ("includeItemTypes", kind.to_string());
    let everywhere = ("recursive", "true".to_string());
    let songs = |j: &Value| list(&j["Items"]).filter_map(song).collect::<Vec<_>>();
    let cards = |j: &Value| list(&j["Items"]).filter_map(card).collect::<Vec<_>>();
    let about = async |id: &String| get(l, &format!("/Items/{id}"), std::slice::from_ref(&me)).await.map(|j| card(&j));
    Ok(match call {
        // Jellyfin keeps plays with the songs: an album counts as played only once all of it was. So the albums of the
        // songs played last, or most
        Call::Albums { sort: sort @ (Sort::Played | Sort::Recent), .. } => {
            let by = if *sort == Sort::Recent { "DatePlayed" } else { "PlayCount" };
            let q = [me, of("Audio"), everywhere, ("filters", "IsPlayed".into()), ("sortBy", format!("{by},SortName")), ("sortOrder", "Descending".into()), ("limit", "300".into())];
            let mut seen = std::collections::HashSet::new();
            let cards = list(&get(l, "/Items", &q).await?["Items"]).filter_map(album_of).filter(|a| seen.insert(a.id.clone())).take(PAGE as usize).collect();
            Page { cards, ..Default::default() }
        }
        Call::Albums { sort, offset } => {
            let (by, order) = if *sort == Sort::Newest { ("DateCreated,SortName", "Descending") } else { ("SortName", "Ascending") };
            let mut q = vec![me, of("MusicAlbum"), everywhere, ("sortBy", by.into()), ("sortOrder", order.into())];
            q.extend([("limit", PAGE.to_string()), ("startIndex", offset.to_string()), ("fields", "ChildCount".into())]);
            if *sort == Sort::Loved {
                q.push(("filters", "IsFavorite".into()));
            }
            let j = get(l, "/Items", &q).await?;
            let cards = cards(&j);
            Page { more: u64::from(*offset) + (cards.len() as u64) < j["TotalRecordCount"].as_u64().unwrap_or(0), cards, ..Default::default() }
        }
        Call::Artists => Page { cards: cards(&get(l, "/Artists/AlbumArtists", &[me, ("sortBy", "SortName".into())]).await?), ..Default::default() },
        Call::Playlists => Page { cards: cards(&get(l, "/Items", &[me, of("Playlist"), everywhere, ("mediaTypes", "Audio".into()), ("sortBy", "SortName".into()), ("fields", "ChildCount".into())]).await?), ..Default::default() },
        Call::Album { id } => {
            let q = [me.clone(), ("parentId", id.clone()), of("Audio"), everywhere, ("sortBy", "ParentIndexNumber,IndexNumber,SortName".into()), ("fields", SONG_FIELDS.into())];
            Page { about: about(id).await?, songs: songs(&get(l, "/Items", &q).await?), ..Default::default() }
        }
        Call::Artist { id } => {
            let q = [me.clone(), of("MusicAlbum"), everywhere, ("albumArtistIds", id.clone()), ("sortBy", "ProductionYear,SortName".into()), ("sortOrder", "Descending".into()), ("fields", "ChildCount".into())];
            let albums = get(l, "/Items", &q).await?;
            // what's played most first
            let q = [me.clone(), of("Audio"), ("recursive", "true".into()), ("artistIds", id.clone()), ("sortBy", "PlayCount,SortName".into()), ("sortOrder", "Descending".into()), ("limit", "10".into()), ("fields", SONG_FIELDS.into())];
            Page { about: about(id).await?, songs: songs(&get(l, "/Items", &q).await?), cards: cards(&albums), ..Default::default() }
        }
        Call::Playlist { id } => Page {
            about: about(id).await?,
            songs: songs(&get(l, &format!("/Playlists/{id}/Items"), &[me.clone(), ("fields", SONG_FIELDS.into())]).await?),
            ..Default::default()
        },
        Call::Search { query } => {
            let q = |kind: &str, n: u32| [me.clone(), ("searchTerm", query.clone()), of(kind), ("recursive", "true".into()), ("limit", n.to_string()), ("fields", if kind == "Audio" { SONG_FIELDS } else { "ChildCount" }.into())];
            let mut found = cards(&get(l, "/Items", &q("MusicArtist", 12)).await?);
            found.extend(cards(&get(l, "/Items", &q("MusicAlbum", 24)).await?));
            Page { songs: songs(&get(l, "/Items", &q("Audio", 60)).await?), cards: found, ..Default::default() }
        }
        Call::Loved => {
            let q = [me, of("Audio"), everywhere, ("filters", "IsFavorite".into()), ("sortBy", "DateCreated".into()), ("sortOrder", "Descending".into()), ("limit", "500".into()), ("fields", SONG_FIELDS.into())];
            Page { songs: songs(&get(l, "/Items", &q).await?), ..Default::default() }
        }
        Call::Like { id } => Page { songs: songs(&get(l, &format!("/Items/{id}/InstantMix"), &[me, ("limit", "50".into()), ("fields", SONG_FIELDS.into())]).await?), ..Default::default() },
        Call::Random => {
            let q = [me, of("Audio"), everywhere, ("sortBy", "Random".into()), ("limit", "200".into()), ("fields", SONG_FIELDS.into())];
            Page { songs: songs(&get(l, "/Items", &q).await?), ..Default::default() }
        }
    })
}

/// static=true: the file as it's stored, never converted.
pub fn stream(l: &Login, song: &str) -> Result<String, String> {
    Ok(format!("{}/Audio/{song}/stream?static=true&ApiKey={}", l.server.address, l.secret))
}

pub fn cover(l: &Login, cover: &str, size: u32) -> Option<String> {
    let (item, tag) = cover.split_once('.')?;
    Some(format!("{}/Items/{item}/Images/Primary?maxWidth={size}&maxHeight={size}&quality=90&tag={tag}", l.server.address))
}

pub async fn love(l: &Login, song: &str, on: bool) -> Result<(), String> {
    let how = if on { Method::POST } else { Method::DELETE };
    ask(l, how, &format!("/UserFavoriteItems/{song}"), &[("userId", l.server.account.clone())], None).await.map(drop)
}

/// Jellyfin counts a play when one starts: it's told of the start and the end together, once the song was really heard.
pub async fn heard(l: &Login, song: &str) -> Result<(), String> {
    let body = json!({ "ItemId": song, "CanSeek": true, "PlayMethod": "DirectStream" });
    ask(l, Method::POST, "/Sessions/Playing", &[], Some(body)).await?;
    ask(l, Method::POST, "/Sessions/Playing/Stopped", &[], Some(json!({ "ItemId": song }))).await.map(drop)
}

pub async fn lyrics(l: &Login, song: &str) -> Result<String, String> {
    let (s, j) = send(Method::GET, &l.server.address, &format!("/Audio/{song}/Lyrics"), &[], authorization(&l.server.device, Some(&l.secret)), None).await?;
    match s {
        StatusCode::NOT_FOUND => Ok(String::new()),
        s if s.is_success() => Ok(to_lrc(&j)),
        s => Err(format!("The server answered {}.", s.as_u16())),
    }
}

fn to_lrc(j: &Value) -> String {
    let mut out = String::new();
    for line in list(&j["Lyrics"]) {
        // one line per entry: a break inside a text would start a timed line of its own
        let said = line["Text"].as_str().unwrap_or_default().replace(['\r', '\n'], " ");
        if let Some(ms) = line["Start"].as_i64().map(|t| t.max(0) / 10_000) {
            out.push_str(&format!("[{:02}:{:02}.{:03}]", ms / 60_000, ms / 1000 % 60, ms % 1000));
        }
        out.push_str(&said);
        out.push('\n');
    }
    if out.trim().is_empty() { String::new() } else { out }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_songs_and_cards_as_jellyfin_writes_them() {
        let j = json!({ "Name": "Paper Lanterns", "Id": "f7f7", "Container": "flac", "RunTimeTicks": 70000000, "ProductionYear": 2024, "IndexNumber": 1, "ParentIndexNumber": 1,
            "Artists": ["Marlow", "Sena Ito"], "ArtistItems": [{ "Id": "6cc2" }], "Album": "Nightfall", "AlbumId": "830d", "AlbumPrimaryImageTag": "ac17", "ImageTags": {}, "Genres": ["Ambient"],
            "UserData": { "IsFavorite": true }, "MediaSources": [{ "MediaStreams": [{ "Type": "Audio", "Codec": "flac", "BitRate": 2_900_000, "SampleRate": 96000, "BitDepth": 24, "Channels": 2 }] }] });
        let s = song(&j).unwrap();
        assert_eq!((s.artist.as_str(), s.codec.as_str(), s.duration, s.bitrate), ("Marlow, Sena Ito", "FLAC", 7.0, Some(2900)));
        assert!(s.lossless && s.loved);
        // its album's picture, when it has none of its own
        assert_eq!(s.cover.as_deref(), Some("830d.ac17"));
        let a = card(&json!({ "Name": "Nightfall", "Id": "830d", "Type": "MusicAlbum", "AlbumArtist": "Marlow", "AlbumArtists": [{ "Id": "6cc2" }], "ProductionYear": 2024, "ChildCount": 3, "ImageTags": { "Primary": "ff8e" } })).unwrap();
        assert_eq!((a.kind, a.by.as_str(), a.count, a.cover.as_deref()), ("album", "Marlow", Some(3), Some("830d.ff8e")));
        assert!(card(&json!({ "Id": "1", "Type": "Movie" })).is_none() && song(&json!({ "Id": "../x" })).is_none());
    }

    #[test]
    fn turns_its_lyrics_into_lrc() {
        assert_eq!(to_lrc(&json!({ "Lyrics": [{ "Text": "First\nline", "Start": 5_000_000 }, { "Text": "Second", "Start": 622_500_000 }] })), "[00:00.500]First line\n[01:02.250]Second\n");
        assert_eq!(to_lrc(&json!({ "Lyrics": [{ "Text": "a" }, { "Text": "b" }] })), "a\nb\n");
        assert_eq!(to_lrc(&json!({})), "");
    }

    #[test]
    fn a_token_that_isnt_one_is_refused() {
        let j = |t: &str| json!({ "User": { "Name": "a", "Id": "29fc" }, "AccessToken": t });
        assert!(signed_in(&j("5195d314")).is_ok() && signed_in(&j("x\", Device=\"y")).is_err() && signed_in(&json!({ "html": 1 })).is_err());
    }
}
