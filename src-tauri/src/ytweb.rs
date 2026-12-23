// The YouTube view's search and playlists, through YouTube's own web API (InnerTube, the WEB client): an answer takes
// a fraction of a second, where starting yt-dlp takes a few. yt-dlp stays the fallback (ytdlp.rs) and does what this
// doesn't: channels, Liked Music, private playlists.
// Fixed endpoints, no cookies, no visitor id; only the search text or a checked playlist id goes to YouTube.
use crate::ytdlp::Video;
use crate::ytmusic::{find, http, seconds, text, valid_video};
use serde_json::{json, Value};

const BASE: &str = "https://www.youtube.com/youtubei/v1/";
const CLIENT_VERSION: &str = "2.20260708.00.00";
/// YouTube's own "Videos" search filter.
const VIDEOS_ONLY: &str = "EgIQAQ==";
/// A long playlist's songs, as many as yt-dlp is asked for.
const MOST: usize = 500;

/// A playlist of YouTube's, public or by link (not the signed-in ones: Liked Music, Watch Later).
pub fn valid_playlist(id: &str) -> bool {
    ["PL", "OLAK5uy_", "UU", "FL"].iter().any(|p| id.strip_prefix(p).is_some_and(|r| (8..=80).contains(&r.len()) && r.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')))
}

/// A video as a search result or an older playlist page draws it.
fn row(r: &Value) -> Option<Video> {
    let id = r["videoId"].as_str().filter(|v| valid_video(v))?;
    let channel = [&r["ownerText"], &r["shortBylineText"], &r["longBylineText"]].into_iter().map(text).find(|t| !t.is_empty()).unwrap_or_default();
    Some(Video { id: id.into(), title: text(&r["title"]), channel, duration: r["lengthText"]["simpleText"].as_str().and_then(seconds) })
}

/// A video as today's playlist pages draw it.
fn lockup(r: &Value) -> Option<Video> {
    let id = r["contentId"].as_str().filter(|v| r["contentType"] == "LOCKUP_CONTENT_TYPE_VIDEO" && valid_video(v))?;
    let about = &r["metadata"]["lockupMetadataViewModel"];
    let channel = find(&about["metadata"], "metadataParts").and_then(|p| p[0]["text"]["content"].as_str()).unwrap_or_default();
    let length = find(&r["contentImage"], "thumbnailBadgeViewModel").and_then(|b| b["text"].as_str()).and_then(seconds);
    let title = about["title"]["content"].as_str().unwrap_or_default().trim().into();
    Some(Video { id: id.into(), title, channel: channel.trim().into(), duration: length })
}

/// Every video in a reply, in order, wherever it's nested.
pub fn videos(v: &Value) -> Vec<Video> {
    fn walk(v: &Value, out: &mut Vec<Video>) {
        match v {
            Value::Object(m) => m.iter().for_each(|(k, x)| match k.as_str() {
                "videoRenderer" | "playlistVideoRenderer" => out.extend(row(x)),
                "lockupViewModel" => out.extend(lockup(x)),
                _ => walk(x, out),
            }),
            Value::Array(a) => a.iter().for_each(|x| walk(x, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    walk(v, &mut out);
    out
}

/// The token for a list's next page.
fn next_page(v: &Value) -> Option<String> {
    let more = find(v, "continuationItemRenderer").or_else(|| find(v, "continuationItemViewModel"))?;
    find(more, "token")?.as_str().map(str::to_owned)
}

async fn call(endpoint: &str, extra: Value) -> Result<Value, String> {
    let mut body = json!({ "context": { "client": { "clientName": "WEB", "clientVersion": CLIENT_VERSION, "hl": "en" } } });
    if let (Some(b), Some(e)) = (body.as_object_mut(), extra.as_object()) {
        b.extend(e.clone());
    }
    let req = http().post(format!("{BASE}{endpoint}?prettyPrint=false")).header("Content-Type", "application/json").header("Origin", "https://www.youtube.com");
    let r = req.body(body.to_string()).send().await.map_err(|e| format!("network: {}", e.without_url()))?;
    if !r.status().is_success() {
        return Err(format!("YouTube answered {}", r.status().as_u16()));
    }
    serde_json::from_str(&r.text().await.map_err(|e| e.without_url().to_string())?).map_err(|_| "unexpected reply".to_string())
}

/// Videos found for `query`; Err also when there are none, so yt-dlp gets to look too.
pub async fn search(query: &str) -> Result<Vec<Video>, String> {
    let found = videos(&call("search", json!({ "query": query, "params": VIDEOS_ONLY })).await?["contents"]);
    if found.is_empty() { Err("no videos in YouTube's reply".into()) } else { Ok(found) }
}

/// A playlist's videos, page after page.
pub async fn playlist(id: &str) -> Result<Vec<Video>, String> {
    if !valid_playlist(id) {
        return Err("not a public playlist".into());
    }
    let mut reply = call("browse", json!({ "browseId": format!("VL{id}") })).await?["contents"].take();
    let mut found = videos(&reply);
    while let Some(token) = next_page(&reply).filter(|_| found.len() < MOST) {
        // a page that can't be fetched or adds nothing ends the list: what's there still plays
        let Ok(mut next) = call("browse", json!({ "continuation": token })).await else { break };
        reply = next["onResponseReceivedActions"].take();
        let more = videos(&reply);
        if more.is_empty() {
            break;
        }
        found.extend(more);
    }
    found.truncate(MOST);
    if found.is_empty() { Err("no videos in YouTube's reply".into()) } else { Ok(found) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(name: &str) -> Value {
        serde_json::from_str(&std::fs::read_to_string(format!("{}/tests/fixtures/ytweb/{name}.json", env!("CARGO_MANIFEST_DIR"))).unwrap()).unwrap()
    }

    #[test]
    fn reads_search_results_and_playlists() {
        let s = videos(&fixture("search"));
        assert_eq!(s[0], Video { id: "d33C8IE7WnQ".into(), title: "Tame Impala - InnerSpeaker (Live From Wave House)".into(), channel: "Tame Impala".into(), duration: Some(3726.0) });
        assert_eq!(s.len(), 3);
        let p = fixture("playlist");
        let v = videos(&p);
        assert_eq!((v.len(), v[0].id.as_str(), v[0].duration), (2, "fOT0BUpITw8", Some(235.0)));
        assert!(v.iter().all(|v| !v.title.is_empty() && !v.channel.is_empty()));
        assert!(next_page(&p).is_some_and(|t| t.len() > 40));
        assert!(next_page(&fixture("search")["contents"][0]).is_none() && videos(&json!({})).is_empty());
    }

    #[test]
    fn asks_only_for_playlists_anyone_can_open() {
        for ok in ["PLFgquLnL59alCl_2TQvOiD5Vgm1hCaGSI", "OLAK5uy_kabcdefghijklmnop", "UUdI8MAC5HoPJSJ4zrgDDI-Q"] {
            assert!(valid_playlist(ok), "{ok}");
        }
        for bad in ["LM", "WL", "PL", "PLshort", "PLabcdefgh&x=1", "RDdQw4w9WgXcQ", "../PLabcdefghijk"] {
            assert!(!valid_playlist(bad), "{bad}");
        }
    }
}
