// Navidrome, Gonic, Airsonic, Ampache and anything else that speaks the Subsonic API, for servers.rs. Every request signs
// with a fresh salt (t = md5(password + salt)), as the API asks, and calls one of a fixed set of methods.
use crate::servers::{client, lossless, plain, random, Call, Card, Login, Page, Song, Sort, PAGE};
use serde_json::Value;

/// A signed address for `method` on the server (JSON replies).
fn signed(address: &str, user: &str, password: &str, method: &str, params: &[(&str, String)], salt: &str) -> Result<url::Url, String> {
    let mut u = url::Url::parse(&format!("{address}/rest/{method}")).map_err(|e| e.to_string())?;
    let token = format!("{:x}", md5::compute(format!("{password}{salt}")));
    u.query_pairs_mut()
        .append_pair("u", user)
        .append_pair("t", &token)
        .append_pair("s", salt)
        .append_pair("v", "1.16.1")
        .append_pair("c", "Qistara")
        .append_pair("f", "json")
        .extend_pairs(params.iter().map(|(k, v)| (*k, v.as_str())));
    Ok(u)
}

fn address(l: &Login, method: &str, params: &[(&str, String)]) -> Result<url::Url, String> {
    signed(&l.server.address, &l.server.user, &l.secret, method, params, &random(12)?)
}

/// The `subsonic-response` body, or the server's own error message.
fn unwrap(j: Value) -> Result<Value, String> {
    let r = j.get("subsonic-response").cloned().ok_or("That address doesn't answer like a Subsonic server.")?;
    if r["status"] == "ok" {
        return Ok(r);
    }
    Err(match r["error"]["code"].as_i64() {
        Some(40) => "Wrong user name or password.".into(),
        _ => r["error"]["message"].as_str().unwrap_or("The server refused the request.").to_string(),
    })
}

async fn send(u: url::Url) -> Result<Value, String> {
    let r = client().get(u).send().await.map_err(plain)?;
    let status = r.status();
    let body = r.text().await.map_err(plain)?;
    if !status.is_success() {
        return Err(format!("The server answered {}.", status.as_u16()));
    }
    unwrap(serde_json::from_str(&body).map_err(|_| "That address doesn't answer like a Subsonic server.")?)
}

async fn get(l: &Login, method: &str, params: &[(&str, String)]) -> Result<Value, String> {
    send(address(l, method, params)?).await
}

/// What a Subsonic server calls itself, asked without a sign-in: it refuses, but in its own format. None: it's
/// something else.
pub async fn who(address: &str) -> Result<Option<String>, String> {
    let u = format!("{address}/rest/ping?v=1.16.1&c=Qistara&f=json");
    let r = client().get(u).timeout(std::time::Duration::from_secs(8)).send().await.map_err(plain)?;
    let j: Value = serde_json::from_str(&r.text().await.map_err(plain)?).unwrap_or_default();
    Ok(j.get("subsonic-response").map(|r| {
        // "navidrome", "gonic": as people write it
        let kind = r["type"].as_str().unwrap_or("Subsonic").chars().take(40).collect::<String>();
        kind.char_indices().map(|(i, c)| if i == 0 { c.to_ascii_uppercase() } else { c }).collect()
    }))
}

pub async fn sign_in(address: &str, user: &str, password: &str) -> Result<(), String> {
    if password.is_empty() {
        return Err("Enter your password.".into());
    }
    send(signed(address, user, password, "ping", &[], &random(12)?)?).await.map(drop)
}

fn text(v: &Value) -> String {
    v.as_str().unwrap_or_default().trim().to_string()
}
/// An id, whichever way the server writes it (some give numbers).
fn id(v: &Value) -> Option<String> {
    v.as_str().map(String::from).or_else(|| v.as_i64().map(|n| n.to_string())).filter(|i| crate::servers::valid_id(i))
}
fn list(v: &Value) -> impl Iterator<Item = &Value> {
    v.as_array().into_iter().flatten()
}
fn num(v: &Value) -> Option<u32> {
    v.as_u64().and_then(|n| u32::try_from(n).ok()).filter(|n| *n > 0)
}

fn song(s: &Value) -> Option<Song> {
    // (a folder, in the directories of older servers)
    if s["isDir"] == true || s["isVideo"] == true {
        return None;
    }
    let codec = text(&s["suffix"]).to_uppercase();
    Some(Song {
        id: id(&s["id"])?,
        title: text(&s["title"]),
        artist: [&s["displayArtist"], &s["artist"]].into_iter().map(text).find(|t| !t.is_empty()).unwrap_or_default(),
        artist_id: id(&s["artistId"]),
        album: text(&s["album"]),
        album_id: id(&s["albumId"]),
        track: num(&s["track"]),
        disc: num(&s["discNumber"]),
        duration: s["duration"].as_f64().unwrap_or(0.0),
        year: num(&s["year"]).map(|y| y as i32),
        genre: text(&s["genre"]),
        lossless: lossless(&codec),
        codec,
        bitrate: num(&s["bitRate"]),
        sample_rate: num(&s["samplingRate"]),
        bit_depth: num(&s["bitDepth"]).and_then(|b| u8::try_from(b).ok()),
        channels: num(&s["channelCount"]).and_then(|c| u8::try_from(c).ok()),
        cover: id(&s["coverArt"]),
        loved: s["starred"].is_string(),
    })
}

fn album(a: &Value) -> Option<Card> {
    Some(Card {
        kind: "album",
        id: id(&a["id"])?,
        title: [&a["name"], &a["title"], &a["album"]].into_iter().map(text).find(|t| !t.is_empty()).unwrap_or_default(),
        by: [&a["displayArtist"], &a["artist"]].into_iter().map(text).find(|t| !t.is_empty()).unwrap_or_default(),
        by_id: id(&a["artistId"]),
        year: num(&a["year"]).map(|y| y as i32),
        count: num(&a["songCount"]),
        cover: id(&a["coverArt"]),
        loved: a["starred"].is_string(),
    })
}

fn artist(a: &Value) -> Option<Card> {
    Some(Card {
        kind: "artist",
        id: id(&a["id"])?,
        title: text(&a["name"]),
        count: num(&a["albumCount"]),
        cover: id(&a["coverArt"]),
        loved: a["starred"].is_string(),
        ..Default::default()
    })
}

fn playlist(p: &Value) -> Option<Card> {
    Some(Card { kind: "playlist", id: id(&p["id"])?, title: text(&p["name"]), count: num(&p["songCount"]), cover: id(&p["coverArt"]), ..Default::default() })
}

fn found(r: &Value) -> Page {
    let cards = list(&r["artist"]).filter_map(artist).chain(list(&r["album"]).filter_map(album)).collect();
    Page { songs: list(&r["song"]).filter_map(song).collect(), cards, ..Default::default() }
}

pub async fn call(l: &Login, call: &Call) -> Result<Page, String> {
    let one = |id: &String| vec![("id", id.clone())];
    Ok(match call {
        Call::Albums { sort, offset } => {
            let kind = match sort {
                Sort::Newest => "newest",
                Sort::Name => "alphabeticalByName",
                Sort::Played => "frequent",
                Sort::Recent => "recent",
                Sort::Loved => "starred",
            };
            let r = get(l, "getAlbumList2", &[("type", kind.into()), ("size", PAGE.to_string()), ("offset", offset.to_string())]).await?;
            let cards: Vec<Card> = list(&r["albumList2"]["album"]).filter_map(album).collect();
            Page { more: cards.len() == PAGE as usize, cards, ..Default::default() }
        }
        Call::Artists => {
            let r = get(l, "getArtists", &[]).await?;
            Page { cards: list(&r["artists"]["index"]).flat_map(|i| list(&i["artist"])).filter_map(artist).collect(), ..Default::default() }
        }
        Call::Playlists => {
            let r = get(l, "getPlaylists", &[]).await?;
            Page { cards: list(&r["playlists"]["playlist"]).filter_map(playlist).collect(), ..Default::default() }
        }
        Call::Album { id } => {
            let r = get(l, "getAlbum", &one(id)).await?;
            Page { about: album(&r["album"]), songs: list(&r["album"]["song"]).filter_map(song).collect(), ..Default::default() }
        }
        Call::Artist { id } => {
            let r = get(l, "getArtist", &one(id)).await?;
            let mut cards: Vec<Card> = list(&r["artist"]["album"]).filter_map(album).collect();
            cards.sort_by_key(|a| std::cmp::Reverse(a.year));
            Page { about: artist(&r["artist"]), cards, ..Default::default() }
        }
        Call::Playlist { id } => {
            let r = get(l, "getPlaylist", &one(id)).await?;
            Page { about: playlist(&r["playlist"]), songs: list(&r["playlist"]["entry"]).filter_map(song).collect(), ..Default::default() }
        }
        Call::Search { query } => {
            let r = get(l, "search3", &[("query", query.clone()), ("artistCount", "12".into()), ("albumCount", "24".into()), ("songCount", "60".into())]).await?;
            found(&r["searchResult3"])
        }
        Call::Loved => found(&get(l, "getStarred2", &[]).await?["starred2"]),
        Call::Like { id } => {
            // by what the server knows of similar artists; one that knows none has more of the genre at least
            let r = get(l, "getSimilarSongs", &[("id", id.clone()), ("count", "50".into())]).await.unwrap_or_default();
            let songs: Vec<Song> = list(&r["similarSongs"]["song"]).filter_map(song).collect();
            if songs.len() > 1 {
                return Ok(Page { songs, ..Default::default() });
            }
            let genre = text(&get(l, "getSong", &one(id)).await?["song"]["genre"]);
            let mut ask = vec![("size", "50".to_string())];
            if !genre.is_empty() {
                ask.push(("genre", genre));
            }
            let r = get(l, "getRandomSongs", &ask).await?;
            Page { songs: list(&r["randomSongs"]["song"]).filter_map(song).collect(), ..Default::default() }
        }
        Call::Random => {
            let r = get(l, "getRandomSongs", &[("size", "200".into())]).await?;
            Page { songs: list(&r["randomSongs"]["song"]).filter_map(song).collect(), ..Default::default() }
        }
    })
}

pub fn stream(l: &Login, song: &str) -> Result<String, String> {
    Ok(address(l, "stream", &[("id", song.into()), ("format", "raw".into())])?.to_string())
}

pub fn cover(l: &Login, cover: &str, size: u32) -> Result<String, String> {
    Ok(address(l, "getCoverArt", &[("id", cover.into()), ("size", size.to_string())])?.to_string())
}

pub async fn love(l: &Login, song: &str, on: bool) -> Result<(), String> {
    get(l, if on { "star" } else { "unstar" }, &[("id", song.into())]).await.map(drop)
}

pub async fn heard(l: &Login, song: &str) -> Result<(), String> {
    get(l, "scrobble", &[("id", song.into()), ("submission", "true".into())]).await.map(drop)
}

/// OpenSubsonic's timed lyrics when the server has them, else the classic getLyrics text.
pub async fn lyrics(l: &Login, song: &str, artist: &str, title: &str) -> Result<String, String> {
    match get(l, "getLyricsBySongId", &[("id", song.into())]).await {
        Ok(r) => {
            let text = structured_to_lrc(&r["lyricsList"]["structuredLyrics"]);
            if !text.is_empty() {
                return Ok(text);
            }
        }
        // can't reach the server: try again later rather than record "none"
        Err(e) if e.starts_with("Can't reach") || e.starts_with("The server took") => return Err(e),
        Err(_) => {} // not an OpenSubsonic server: the classic call below
    }
    let r = get(l, "getLyrics", &[("artist", artist.into()), ("title", title.into())]).await?;
    Ok(text(&r["lyrics"]["value"]))
}

/// OpenSubsonic structuredLyrics → LRC (the timed set if there is one; its offset kept as [offset:]).
fn structured_to_lrc(list: &serde_json::Value) -> String {
    let all = list.as_array().map(Vec::as_slice).unwrap_or_default();
    let Some(l) = all.iter().find(|l| l["synced"] == true).or(all.first()) else { return String::new() };
    let lines = l["line"].as_array().map(Vec::as_slice).unwrap_or_default();
    // one line per entry: a break inside a value would start a timed line of its own
    let value = |x: &serde_json::Value| x["value"].as_str().unwrap_or_default().replace(['\r', '\n'], " ");
    let mut out = String::new();
    if l["synced"] == true {
        if let Some(o) = l["offset"].as_i64().filter(|o| *o != 0) {
            out.push_str(&format!("[offset:{o}]\n"));
        }
        for x in lines {
            let ms = x["start"].as_i64().unwrap_or(0).max(0);
            out.push_str(&format!("[{:02}:{:02}.{:03}]{}\n", ms / 60000, ms / 1000 % 60, ms % 1000, value(x)));
        }
    } else {
        for x in lines {
            out.push_str(&value(x));
            out.push('\n');
        }
    }
    if out.trim().is_empty() { String::new() } else { out }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::servers::{Kind, Server};

    fn login(address: String) -> Login {
        let server = Server { id: "0a1b2c3d".into(), kind: Kind::Subsonic, address, user: "someone".into(), name: String::new(), account: String::new(), device: String::new() };
        Login { server, secret: "sesame".into() }
    }

    #[test]
    fn fuzz_structured_lyrics_from_a_server_never_panic() {
        use serde_json::json;
        let mut x = 7u32;
        let mut next = || {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            x
        };
        let pick = |n: u32| [json!(null), json!(true), json!(-5), json!(1e300), json!("x\n[00:01.00]y"), json!([]), json!({}), json!(i64::MAX)][n as usize % 8].clone();
        for _ in 0..5000 {
            let line = json!({ "start": pick(next()), "value": pick(next()) });
            let doc = json!([{ "synced": pick(next()), "offset": pick(next()), "line": [line.clone(), line, pick(next())] }, pick(next())]);
            let lrc = structured_to_lrc(&doc);
            // a value with a line break must not start a line of its own: one line per entry
            let entries = doc[0]["line"].as_array().unwrap().len() + usize::from(doc[0]["synced"] == true && doc[0]["offset"].as_i64().is_some_and(|o| o != 0));
            assert!(lrc.is_empty() || lrc.lines().count() == entries || doc[0]["synced"] != true && doc[1]["line"].is_null(), "{lrc:?}");
            assert!(!lrc.contains("\n[00:01.00]y"), "{lrc:?}");
        }
    }

    #[test]
    fn errors_never_show_the_sign_in() {
        let ask = |port: u16| tauri::async_runtime::block_on(get(&login(format!("http://127.0.0.1:{port}")), "ping", &[])).unwrap_err();
        // one that hangs up on every request
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        std::thread::spawn(move || l.incoming().flatten().for_each(|mut s| drop(std::io::Read::read(&mut s, &mut [0; 1024]))));
        let e = ask(port);
        assert!(e.starts_with("Can't reach the server") && !e.contains("someone") && !e.contains("t="), "{e}");
        // a port nothing listens on
        let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        assert!(ask(port).starts_with("The server isn't answering."));
    }

    #[test]
    fn signs_each_request_with_its_salt() {
        let u = signed("https://m.example.com", "me", "sesame", "ping", &[], "c19b2d").unwrap();
        let q: std::collections::HashMap<_, _> = u.query_pairs().into_owned().collect();
        // the Subsonic API's own example: md5("sesame" + "c19b2d")
        assert_eq!(q["t"], "26719a1196d2a940705a59634eb18eab");
        assert_eq!((q["u"].as_str(), q["s"].as_str(), q["f"].as_str()), ("me", "c19b2d", "json"));
        assert!(u.as_str().starts_with("https://m.example.com/rest/ping?") && !u.as_str().contains("sesame"));
        // the file as it is stored, never converted
        assert!(stream(&login("https://m.example.com".into()), "tr-1").unwrap().contains("&id=tr-1&format=raw"));
    }

    #[test]
    fn reads_songs_and_albums_as_servers_write_them() {
        let j = serde_json::json!({ "id": 42, "title": " Low Tide ", "artist": "Sena Ito", "displayArtist": "Sena Ito & Rei", "albumId": "al-6", "album": "うみべ", "coverArt": "al-6",
            "track": 2, "discNumber": 1, "duration": 12, "suffix": "flac", "bitRate": 900, "samplingRate": 96000, "bitDepth": 24, "channelCount": 2, "starred": "2026-01-01T00:00:00Z" });
        let s = song(&j).unwrap();
        assert_eq!((s.id.as_str(), s.title.as_str(), s.artist.as_str(), s.codec.as_str()), ("42", "Low Tide", "Sena Ito & Rei", "FLAC"));
        assert!(s.lossless && s.loved && s.bit_depth == Some(24) && s.artist_id.is_none());
        assert!(song(&serde_json::json!({ "id": "1", "isDir": true })).is_none() && song(&serde_json::json!({ "id": "../x" })).is_none());
        assert_eq!(album(&serde_json::json!({ "id": "a1", "title": "Old", "year": 0 })).unwrap().title, "Old");
    }

    #[test]
    fn turns_structured_lyrics_into_lrc() {
        let list = serde_json::json!([
            {"lang": "eng", "synced": false, "line": [{"value": "plain"}]},
            {"lang": "eng", "synced": true, "offset": -100, "line": [{"start": 1500, "value": "Hello"}, {"start": 62250, "value": "world"}]}
        ]);
        assert_eq!(structured_to_lrc(&list), "[offset:-100]\n[00:01.500]Hello\n[01:02.250]world\n");
        assert_eq!(structured_to_lrc(&serde_json::json!([{"synced": false, "line": [{"value": "a"}, {"value": "b"}]}])), "a\nb\n");
        assert_eq!(structured_to_lrc(&serde_json::json!(null)), "");
    }

    #[test]
    fn reports_the_servers_own_errors() {
        let ok = serde_json::json!({"subsonic-response": {"status": "ok", "version": "1.16.1"}});
        assert!(unwrap(ok).is_ok());
        let bad = serde_json::json!({"subsonic-response": {"status": "failed", "error": {"code": 40, "message": "Wrong username or password"}}});
        assert_eq!(unwrap(bad).unwrap_err(), "Wrong user name or password.");
        assert!(unwrap(serde_json::json!({"html": 1})).is_err());
    }
}
