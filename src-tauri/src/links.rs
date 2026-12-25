// The songs behind a playlist or album link someone shared, read from each service's own public page: Spotify's and
// Tidal's players for other sites, Apple Music's web page and Deezer's public API. No account and no developer app. Only
// names, lengths and a cover address come from there, never sound: the page matches them to your files and to YT Music
// (imports.svelte.ts). The page hands over a link; what's asked for is one of four fixed addresses with a checked id in it.
use crate::spotify::Track;
use serde::Serialize;
use serde_json::Value;
use tauri_plugin_http::reqwest;

#[derive(Debug, PartialEq)]
enum Link {
    Spotify { album: bool, id: String },
    /// `country`: the storefront the link is from, which decides what's in it
    Apple { country: String, album: bool, id: String },
    Tidal { album: bool, id: String },
    Deezer { album: bool, id: String },
}

#[derive(Serialize, Debug)]
pub struct Shared {
    /// names it among the imports, so the same link updates the same playlist
    id: String,
    service: &'static str,
    name: String,
    by: String,
    image: Option<String>,
    tracks: Vec<Track>,
    /// the service shows only this many songs of a longer playlist
    cut: bool,
}

fn parse(link: &str) -> Option<Link> {
    let link = link.trim();
    let digits = |s: &str| (1..=20).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_digit());
    let plain = |s: &str, max: usize| (1..=max).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b));
    // spotify:playlist:<id>, as its app copies it
    if let Some((kind, id)) = link.strip_prefix("spotify:").and_then(|r| r.split_once(':')) {
        return (matches!(kind, "playlist" | "album") && crate::spotify::valid_id(id)).then(|| Link::Spotify { album: kind == "album", id: id.into() });
    }
    let u = url::Url::parse(link).ok().filter(|u| u.scheme() == "https" || u.scheme() == "http")?;
    let path: Vec<&str> = u.path_segments()?.filter(|s| !s.is_empty()).collect();
    // what kind of thing the link names, and the parts after that
    let at = path.iter().position(|s| matches!(*s, "playlist" | "playlists" | "album" | "albums"))?;
    let (album, rest) = (path[at].starts_with("album"), &path[at + 1..]);
    let id = *rest.last()?;
    match u.host_str()? {
        "open.spotify.com" => crate::spotify::valid_id(id).then(|| Link::Spotify { album, id: id.into() }),
        "music.apple.com" => {
            let country = path[0];
            let ok = country.len() == 2 && country.bytes().all(|b| b.is_ascii_lowercase()) && if album { digits(id) } else { id.starts_with("pl.") && plain(id, 80) };
            ok.then(|| Link::Apple { country: country.into(), album, id: id.into() })
        }
        "tidal.com" | "www.tidal.com" | "listen.tidal.com" | "embed.tidal.com" => (if album { digits(id) } else { crate::tidal::valid_playlist(id) }).then(|| Link::Tidal { album, id: id.into() }),
        "deezer.com" | "www.deezer.com" => digits(id).then(|| Link::Deezer { album, id: id.into() }),
        _ => None,
    }
}

const GONE: &str = "That playlist is private, or it isn’t there any more. Its owner has to make it public first.";
const ODD: &str = "The service answered in a way Qistara doesn’t know. An update may fix it.";
/// Where the services keep their covers: the only hosts the page may load one from (tauri.conf.json › csp).
const PICTURES: [&str; 5] = [".scdn.co", ".spotifycdn.com", ".mzstatic.com", "resources.tidal.com", ".dzcdn.net"];
/// Far more than any of these pages; a redirect elsewhere can't fill the memory.
const MOST: usize = 12 << 20;

async fn page(url: String) -> Result<String, String> {
    let client = reqwest::Client::builder()
        .user_agent(crate::UA)
        .timeout(std::time::Duration::from_secs(20))
        // (an Apple link without the playlist's name in it, say) but never to another site
        .redirect(reqwest::redirect::Policy::custom(|a| {
            let same = a.previous().first().and_then(|p| p.host_str()) == a.url().host_str();
            if same && a.previous().len() < 5 { a.follow() } else { a.stop() }
        }))
        .build()
        .map_err(|e| e.to_string())?;
    let mut r = client.get(url).send().await.map_err(|_| "Couldn’t reach the service. Is this computer online?".to_string())?;
    if matches!(r.status().as_u16(), 404 | 410) {
        return Err(GONE.into());
    }
    if !r.status().is_success() {
        return Err(format!("The service answered {}. Try again later.", r.status().as_u16()));
    }
    let mut body = Vec::new();
    while let Some(c) = r.chunk().await.map_err(|e| e.without_url().to_string())? {
        body.extend_from_slice(&c);
        if body.len() > MOST {
            return Err(ODD.into());
        }
    }
    Ok(String::from_utf8_lossy(&body).into_owned())
}

fn between<'a>(s: &'a str, from: &str, to: &str) -> Option<&'a str> {
    let s = &s[s.find(from)? + from.len()..];
    Some(&s[..s.find(to)?])
}
fn text(v: &Value) -> String {
    v.as_str().unwrap_or_default().trim().to_string()
}
fn list(v: &Value) -> impl Iterator<Item = &Value> {
    v.as_array().into_iter().flatten()
}

fn spotify(html: &str, album: bool) -> Result<Shared, String> {
    let j: Value = between(html, "<script id=\"__NEXT_DATA__\" type=\"application/json\">", "</script>").and_then(|s| serde_json::from_str(s).ok()).ok_or(ODD)?;
    let props = &j["props"]["pageProps"];
    if props["status"] == 404 {
        return Err(GONE.into());
    }
    let e = &props["state"]["data"]["entity"];
    let name = text(&e["name"]);
    let tracks: Vec<Track> = list(&e["trackList"])
        .filter(|t| t["entityType"] == "track")
        .map(|t| Track {
            title: text(&t["title"]),
            // "Pitbull,\u{a0}Sensato": the space after a comma that separates artists doesn't break
            artists: text(&t["subtitle"]).split(",\u{a0}").map(String::from).collect(),
            album: if album { name.clone() } else { String::new() },
            duration: t["duration"].as_f64().unwrap_or(0.0) / 1000.0,
            isrc: None,
        })
        .collect();
    let image = list(&e["coverArt"]["sources"]).chain(list(&e["visualIdentity"]["image"])).find_map(|i| i["url"].as_str()).map(String::from);
    Ok(Shared { id: String::new(), service: "Spotify", by: text(&e["subtitle"]), cut: !album && tracks.len() == 100, name, image, tracks })
}

fn apple(html: &str, album: bool) -> Result<Shared, String> {
    let j: Value = between(html, "id=\"serialized-server-data\">", "</script>").and_then(|s| serde_json::from_str(s).ok()).ok_or(ODD)?;
    let sections = &j["data"][0]["data"]["sections"];
    let head = list(sections).find(|s| s["itemKind"] == "containerDetailHeaderLockup").map_or(&Value::Null, |s| &s["items"][0]);
    let titles = |v: &Value| list(v).map(|l| text(&l["title"])).filter(|t| !t.is_empty()).collect::<Vec<_>>();
    let (name, by) = (text(&head["title"]), titles(&head["subtitleLinks"]));
    // the first list of songs is the playlist; others are what Apple suggests
    let tracks: Vec<Track> = list(sections)
        .find(|s| s["itemKind"] == "trackLockup")
        .map(|s| list(&s["items"]))
        .into_iter()
        .flatten()
        .map(|t| {
            let mut artists = titles(&t["subtitleLinks"]);
            if artists.is_empty() {
                artists = if t["artistName"].is_string() { vec![text(&t["artistName"])] } else { by.clone() };
            }
            let on = titles(&t["tertiaryLinks"]).into_iter().next().unwrap_or_default();
            // Apple adds what kind of release it is to the album's name; files don't have that
            let on = on.trim_end_matches(" - Single").trim_end_matches(" - EP").to_string();
            Track { title: text(&t["title"]), artists, album: if album { name.clone() } else { on }, duration: t["duration"].as_f64().unwrap_or(0.0) / 1000.0, isrc: None }
        })
        .collect();
    let image = head["artwork"]["dictionary"]["url"].as_str().map(|u| u.replace("{w}", "600").replace("{h}", "600").replace("{f}", "jpg"));
    Ok(Shared { id: String::new(), service: "Apple Music", by: by.join(", "), name, image, cut: false, tracks })
}

/// "&amp;" and the other few that stand in these pages' names.
fn unescape(s: &str) -> String {
    s.replace("&quot;", "\"").replace("&#39;", "'").replace("&#x27;", "'").replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&").trim().to_string()
}

fn tidal(html: &str) -> Result<Shared, String> {
    // names by song id, in the page's own script; the list gives the order and the lengths
    let names: Value = between(html, "window.tidalMediaSessionMetadata=", "\n").and_then(|s| serde_json::Deserializer::from_str(s).into_iter().next()?.ok()).ok_or(ODD)?;
    let title = between(html, "<h1 class=\"media-album\" title=\"", "\"").map(unescape).unwrap_or_default();
    let name = title.strip_prefix("Album: ").unwrap_or(&title).to_string();
    let mut image = None;
    let tracks = html
        .split("<list-item ")
        .skip(1)
        .filter_map(|row| {
            let song = &names[between(row, "product-id=\"", "\"")?];
            image = image.take().or_else(|| list(&song["artwork"]).last().and_then(|a| a["src"].as_str()).map(String::from));
            let long = between(row, "slot=\"duration\">", "<").unwrap_or_default().trim().split(':').try_fold(0.0, |all, part| part.parse::<f64>().ok().map(|n| all * 60.0 + n)).unwrap_or(0.0);
            Some(Track { title: song["title"].as_str()?.trim().to_string(), artists: text(&song["artist"]).split(", ").map(String::from).collect(), album: text(&song["album"]), duration: long, isrc: None })
        })
        .collect::<Vec<_>>();
    Ok(Shared { id: String::new(), service: "Tidal", by: String::new(), name, image, cut: false, tracks })
}

fn deezer_songs(j: &Value, album: &str) -> Vec<Track> {
    list(&j["data"])
        .map(|t| Track {
            title: text(&t["title"]),
            artists: vec![text(&t["artist"]["name"])],
            album: t["album"]["title"].as_str().unwrap_or(album).to_string(),
            duration: t["duration"].as_f64().unwrap_or(0.0),
            isrc: t["isrc"].as_str().map(String::from),
        })
        .collect()
}

async fn deezer(album: bool, id: &str) -> Result<Shared, String> {
    let kind = if album { "album" } else { "playlist" };
    let json = async |path: String| -> Result<Value, String> {
        let j: Value = serde_json::from_str(&page(format!("https://api.deezer.com/{kind}/{id}{path}")).await?).map_err(|_| ODD)?;
        // it answers 200 with an error inside
        if j["error"].is_object() { Err(if j["error"]["code"] == 4 { "Deezer is busy. Try again in a moment.".into() } else { GONE.into() }) } else { Ok(j) }
    };
    let about = json(String::new()).await?;
    let name = text(&about["title"]);
    let mut tracks = Vec::new();
    // a hundred songs at a time
    for from in (0..2000).step_by(100) {
        let j = json(format!("/tracks?limit=100&index={from}")).await?;
        tracks.extend(deezer_songs(&j, &name));
        if !j["next"].is_string() {
            break;
        }
    }
    let by = [&about["artist"]["name"], &about["creator"]["name"]].into_iter().map(text).find(|t| !t.is_empty()).unwrap_or_default();
    let image = [&about["picture_big"], &about["cover_big"]].into_iter().find_map(|v| v.as_str()).map(String::from);
    Ok(Shared { id: String::new(), service: "Deezer", by, image, cut: false, name, tracks })
}

/// Whether a text is a link `link_tracks` can read: which service's.
#[tauri::command]
pub fn link_service(link: String) -> Option<&'static str> {
    Some(match parse(&link)? {
        Link::Spotify { .. } => "Spotify",
        Link::Apple { .. } => "Apple Music",
        Link::Tidal { .. } => "Tidal",
        Link::Deezer { .. } => "Deezer",
    })
}

#[tauri::command]
pub async fn link_tracks(link: String) -> Result<Shared, String> {
    let kind = |album: bool| if album { "album" } else { "playlist" };
    let l = parse(&link).ok_or("Paste a link to a playlist or album on Spotify, Apple Music, Tidal or Deezer.")?;
    let (mut s, id) = match &l {
        Link::Spotify { album, id } => (spotify(&page(format!("https://open.spotify.com/embed/{}/{id}", kind(*album))).await?, *album)?, id),
        Link::Apple { country, album, id } => (apple(&page(format!("https://music.apple.com/{country}/{}/{id}", kind(*album))).await?, *album)?, id),
        Link::Tidal { album, id } => (tidal(&page(format!("https://embed.tidal.com/{}s/{id}", kind(*album))).await?)?, id),
        Link::Deezer { album, id } => (deezer(*album, id).await?, id),
    };
    s.tracks.retain(|t| !t.title.is_empty());
    if s.tracks.is_empty() {
        return Err("There are no songs in it.".into());
    }
    if s.name.is_empty() {
        s.name = s.service.into();
    }
    s.id = format!("{}:{id}", s.service);
    s.image = s.image.filter(|u| url::Url::parse(u).is_ok_and(|u| u.scheme() == "https" && u.host_str().is_some_and(|h| PICTURES.iter().any(|p| h.ends_with(p)))));
    Ok(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_links_people_share() {
        let sp = "37i9dQZF1DXcBWIGoYBM5M";
        for l in [format!("https://open.spotify.com/playlist/{sp}?si=abc"), format!("https://open.spotify.com/intl-id/playlist/{sp}"), format!("spotify:playlist:{sp}"), format!(" https://open.spotify.com/embed/playlist/{sp} ")] {
            assert_eq!(parse(&l), Some(Link::Spotify { album: false, id: sp.into() }), "{l}");
        }
        assert_eq!(parse("https://music.apple.com/id/playlist/todays-hits/pl.f4d106fed2bd41149aaacabb233eb5eb"), Some(Link::Apple { country: "id".into(), album: false, id: "pl.f4d106fed2bd41149aaacabb233eb5eb".into() }));
        assert_eq!(parse("https://music.apple.com/us/album/midnights/1650841512?i=1650841513"), Some(Link::Apple { country: "us".into(), album: true, id: "1650841512".into() }));
        let td = "36ea71a8-445e-41a4-82ab-6628c581535d";
        for l in [format!("https://tidal.com/playlist/{td}"), format!("https://tidal.com/browse/playlist/{td}/u"), format!("https://listen.tidal.com/playlist/{td}")] {
            let want = (!l.ends_with("/u")).then(|| Link::Tidal { album: false, id: td.into() });
            assert_eq!(parse(&l), want, "{l}");
        }
        assert_eq!(parse("https://www.deezer.com/en/playlist/908622995"), Some(Link::Deezer { album: false, id: "908622995".into() }));
    }

    #[test]
    fn the_page_may_load_every_cover() {
        let conf: Value = serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        let csp = conf["app"]["security"]["csp"].as_str().unwrap().split(';').find(|d| d.trim().starts_with("img-src")).unwrap().to_string();
        for p in PICTURES {
            assert!(csp.contains(&if p.starts_with('.') { format!("https://*{p}") } else { format!("https://{p}") }), "{p}");
        }
    }

    #[test]
    fn asks_nowhere_else() {
        for l in [
            "https://evil.example/playlist/37i9dQZF1DXcBWIGoYBM5M", "https://open.spotify.com.evil.example/playlist/37i9dQZF1DXcBWIGoYBM5M", "https://open.spotify.com/playlist/../../x",
            "file:///playlist/908622995", "https://music.apple.com/us/playlist/x/pl.%2e%2e", "https://music.apple.com/USA/album/x/1", "https://www.deezer.com/playlist/12a", "https://tidal.com/playlist/nope",
            "https://open.spotify.com/track/37i9dQZF1DXcBWIGoYBM5M", "spotify:track:37i9dQZF1DXcBWIGoYBM5M", "not a link", "",
        ] {
            assert_eq!(parse(l), None, "{l}");
        }
    }

    #[test]
    fn reads_each_services_page() {
        let sp = r#"<script id="__NEXT_DATA__" type="application/json">{"props":{"pageProps":{"state":{"data":{"entity":{"name":"Mix","subtitle":"Someone","coverArt":{"sources":[{"url":"https://i.scdn.co/a"}]},
            "trackList":[{"entityType":"track","title":"One (feat. B)","subtitle":"A,\u00a0B","duration":85400},{"entityType":"episode","title":"Talk","subtitle":"C","duration":1}]}}}}}}</script>"#;
        let s = spotify(sp, false).unwrap();
        assert_eq!((s.name.as_str(), s.tracks.len(), s.tracks[0].artists.join("|"), s.tracks[0].duration), ("Mix", 1, "A|B".into(), 85.4));
        assert_eq!(spotify(r#"<script id="__NEXT_DATA__" type="application/json">{"props":{"pageProps":{"status":404}}}</script>"#, false).unwrap_err(), GONE);
        let am = r#"<script type="application/json" id="serialized-server-data">{"data":[{"data":{"sections":[{"itemKind":"containerDetailHeaderLockup","items":[{"title":"Hits","subtitleLinks":[{"title":"Curator"}],"artwork":{"dictionary":{"url":"https://x/{w}x{h}bb.{f}"}}}]},
            {"itemKind":"trackLockup","items":[{"title":"One","duration":208810,"subtitleLinks":[{"title":"A"},{"title":"B"}],"tertiaryLinks":[{"title":"One - Single"}]},{"title":"Two","duration":1000,"artistName":"C","subtitleLinks":null}]},{"itemKind":"trackLockup","items":[{"title":"Suggested"}]}]}}]}</script>"#;
        let s = apple(am, false).unwrap();
        assert_eq!((s.tracks.len(), s.tracks[0].album.as_str(), s.tracks[0].artists.len(), s.tracks[1].artists[0].as_str(), s.image.as_deref()), (2, "One", 2, "C", Some("https://x/600x600bb.jpg")));
        let td = "window.tidalMediaSessionMetadata={\"9\":{\"album\":\"L\",\"artist\":\"A, B\",\"title\":\"Nine\",\"artwork\":[{\"src\":\"https://r/1.jpg\"}]},\"10\":{\"album\":\"M\",\"artist\":\"C\",\"title\":\"Ten\"}};\n<h1 class=\"media-album\" title=\"Album: Rock &amp; Roll\">\
            <list-item tabindex=\"1\" product-id=\"10\" ><time slot=\"duration\">1:02:03</time></list-item><list-item product-id=\"9\" ><time slot=\"duration\">3:29</time></list-item>";
        let s = tidal(td).unwrap();
        // in the list's order, not the script's
        assert_eq!((s.name.as_str(), s.tracks[0].title.as_str(), s.tracks[0].duration, s.tracks[1].artists.len(), s.tracks[1].duration), ("Rock & Roll", "Ten", 3723.0, 2, 209.0));
        for f in [|h: &str| spotify(h, false), |h: &str| apple(h, true), tidal] {
            assert!(f("<html>something else</html>").is_err());
        }
    }

    /// The four services as they are today: `cargo test real_links -- --ignored --nocapture`
    #[test]
    #[ignore = "asks the services"]
    fn real_links() {
        for l in [
            "https://open.spotify.com/playlist/37i9dQZF1DXcBWIGoYBM5M", "https://open.spotify.com/album/4aawyAB9vmqN3uQ7FjRGTy",
            "https://music.apple.com/us/playlist/todays-hits/pl.f4d106fed2bd41149aaacabb233eb5eb", "https://music.apple.com/id/album/midnights-3am-edition/1650841512",
            "https://tidal.com/browse/playlist/36ea71a8-445e-41a4-82ab-6628c581535d", "https://tidal.com/album/440421391", "https://www.deezer.com/en/playlist/908622995", "https://www.deezer.com/album/302127",
        ] {
            let s = tauri::async_runtime::block_on(link_tracks(l.into())).unwrap();
            let t = &s.tracks[0];
            println!("{}: {} by {:?}, {} songs; {} | {:?} | {} | {}s | {:?}", s.service, s.name, s.by, s.tracks.len(), t.title, t.artists, t.album, t.duration, s.image);
            assert!(s.tracks.iter().all(|t| t.duration > 20.0 && !t.artists[0].is_empty()) && s.image.is_some(), "{l}");
        }
        assert_eq!(tauri::async_runtime::block_on(link_tracks("https://open.spotify.com/playlist/37i9dQZF1DXcBWIGoYBM9Z".into())).unwrap_err(), GONE);
        assert_eq!(tauri::async_runtime::block_on(link_tracks("https://www.deezer.com/playlist/9086229951234".into())).unwrap_err(), GONE);
    }
}
