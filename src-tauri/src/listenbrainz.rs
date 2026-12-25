// ListenBrainz: listens go to api.listenbrainz.org with your user token, which stays in the OS secret store. What can't
// be sent (offline) waits in the database and goes along with the next listen.
use crate::lastfm::Scrobble;
use serde_json::{json, Value};

const API: &str = "https://api.listenbrainz.org/1/";
const SERVICE: &str = "Qistara ListenBrainz";
const WAITING: &str = "listenbrainz.queue";
/// ListenBrainz takes up to a thousand listens in one request.
const AT_ONCE: usize = 1000;
/// The oldest listens beyond this are let go: months offline.
const KEEP: usize = 5000;

#[derive(serde::Serialize, serde::Deserialize, Clone)]
struct Creds {
    token: String,
    user: String,
}

fn load() -> Option<Creds> {
    crate::keys::load(SERVICE)
}

/// A user token is a UUID; nothing else goes into the header.
fn valid_token(t: &str) -> bool {
    t.len() == 36 && t.bytes().enumerate().all(|(i, b)| if [8, 13, 18, 23].contains(&i) { b == b'-' } else { b.is_ascii_hexdigit() })
}

/// Why ListenBrainz took nothing. `bad`: what was sent is wrong and never will be taken (HTTP 400).
struct Refused {
    why: String,
    bad: bool,
}
impl From<Refused> for String {
    fn from(r: Refused) -> String {
        r.why
    }
}

async fn call(path: &str, token: &str, body: Option<Value>) -> Result<Value, Refused> {
    let no = |why: String| Refused { why, bad: false };
    let client = tauri_plugin_http::reqwest::Client::builder()
        .user_agent(crate::UA)
        .timeout(std::time::Duration::from_secs(20))
        .build()
        .map_err(|e| no(e.to_string()))?;
    let r = match body {
        Some(b) => client.post(format!("{API}{path}")).header("Content-Type", "application/json").body(b.to_string()),
        None => client.get(format!("{API}{path}")),
    };
    let r = r.header("Authorization", format!("Token {token}")).send().await.map_err(|e| no(format!("Couldn't reach ListenBrainz: {e}")))?;
    let status = r.status();
    let j: Value = serde_json::from_str(&r.text().await.map_err(|e| no(e.to_string()))?).unwrap_or_default();
    if status.is_success() {
        return Ok(j);
    }
    let why = match status.as_u16() {
        401 => "ListenBrainz doesn't accept this token any more. Connect again in Settings › Integrations.".into(),
        _ => format!("ListenBrainz answered {status}: {}", j["error"].as_str().unwrap_or("no reason given")),
    };
    Err(Refused { why, bad: status.as_u16() == 400 })
}

/// A song as ListenBrainz wants it; `at` is left out for the one playing now.
fn listen(s: &Scrobble, at: Option<i64>) -> Value {
    let mut info = json!({ "media_player": "Qistara", "submission_client": "Qistara", "submission_client_version": env!("CARGO_PKG_VERSION") });
    if s.duration > 0 {
        info["duration_ms"] = json!(s.duration as u64 * 1000);
    }
    let mut meta = json!({ "artist_name": s.artist, "track_name": s.track, "additional_info": info });
    if !s.album.is_empty() {
        meta["release_name"] = json!(s.album);
    }
    match at {
        Some(at) => json!({ "listened_at": at, "track_metadata": meta }),
        None => json!({ "track_metadata": meta }),
    }
}

#[tauri::command]
pub fn listenbrainz_status() -> Option<String> {
    load().map(|c| c.user)
}

/// Checks a token and keeps it: the user's name.
#[tauri::command]
pub async fn listenbrainz_connect(token: String) -> Result<String, String> {
    let token = token.trim().to_string();
    if !valid_token(&token) {
        return Err("That isn't a ListenBrainz user token. Copy it from your ListenBrainz settings.".into());
    }
    let j = call("validate-token", &token, None).await?;
    let user = j["user_name"].as_str().filter(|_| j["valid"] == true).ok_or("ListenBrainz doesn't know this token.")?.to_string();
    crate::keys::store(SERVICE, &Creds { token, user: user.clone() })?;
    Ok(user)
}

#[tauri::command]
pub fn listenbrainz_logout(lib: tauri::State<crate::Lib>) -> Result<(), String> {
    crate::keys::forget(SERVICE)?;
    lib.kv_set(WAITING, "[]")
}

#[tauri::command]
pub async fn listenbrainz_now(s: Scrobble) -> Result<(), String> {
    let Some(c) = load() else { return Ok(()) };
    Ok(call("submit-listens", &c.token, Some(json!({ "listen_type": "playing_now", "payload": [listen(&s, None)] }))).await.map(drop)?)
}

/// One submission at a time, so two never read and rewrite what is waiting at once.
static ONE: tauri::async_runtime::Mutex<()> = tauri::async_runtime::Mutex::const_new(());

/// After ListenBrainz answered for the `n` oldest listens: takes them out, or has fewer tried next (`many`). Some(why): it
/// stops here, and what's left waits for the next time.
fn settle(waiting: &mut Vec<Scrobble>, many: &mut usize, n: usize, answer: Result<(), Refused>) -> Option<String> {
    match answer {
        Ok(()) => drop(waiting.drain(..n)),
        // one listen it won't take turns down all that came with it: fewer at a time find it, and it's left out
        Err(e) if e.bad && n > 1 => *many = n / 2,
        Err(e) if e.bad => {
            log::warn!("{} (a listen ListenBrainz won't take is left out)", e.why);
            waiting.remove(0);
            *many = AT_ONCE;
        }
        Err(e) => return Some(e.why),
    }
    None
}

/// Sends a listen, and first those that couldn't be sent before: how many are still waiting.
#[tauri::command]
pub async fn listenbrainz_listen(lib: tauri::State<'_, crate::Lib>, s: Scrobble) -> Result<usize, String> {
    let _one = ONE.lock().await;
    let Some(c) = load() else { return Ok(0) };
    let mut waiting: Vec<Scrobble> = lib.kv_get(WAITING)?.and_then(|v| serde_json::from_str(&v).ok()).unwrap_or_default();
    waiting.push(s);
    let (mut refused, mut many) = (None, AT_ONCE);
    while !waiting.is_empty() && refused.is_none() {
        let part: Vec<Value> = waiting.iter().take(many).map(|s| listen(s, Some(s.timestamp))).collect();
        let n = part.len();
        let kind = if n == 1 { "single" } else { "import" };
        let answer = call("submit-listens", &c.token, Some(json!({ "listen_type": kind, "payload": part }))).await.map(drop);
        refused = settle(&mut waiting, &mut many, n, answer);
    }
    waiting.drain(..waiting.len().saturating_sub(KEEP));
    lib.kv_set(WAITING, &serde_json::to_string(&waiting).map_err(|e| e.to_string())?)?;
    match refused {
        Some(e) => {
            log::warn!("ListenBrainz: {e} ({} waiting)", waiting.len());
            Ok(waiting.len())
        }
        None => Ok(0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_bad_listen_holds_up_nothing() {
        let some = |n: i64| (0..n).map(|i| Scrobble { artist: "A".into(), track: "T".into(), album: "".into(), duration: 1, timestamp: i }).collect::<Vec<_>>();
        let (mut waiting, mut many, mut sent) = (some(9), AT_ONCE, Vec::<i64>::new());
        while !waiting.is_empty() {
            let part: Vec<i64> = waiting.iter().take(many).map(|s| s.timestamp).collect();
            let answer = if part.contains(&5) { Err(Refused { why: "400".into(), bad: true }) } else { Ok(()) };
            if answer.is_ok() {
                sent.extend(&part);
            }
            assert_eq!(settle(&mut waiting, &mut many, part.len(), answer), None);
        }
        assert_eq!(sent, [0, 1, 2, 3, 4, 6, 7, 8]);
        // no connection: all of it waits for the next time
        let (mut waiting, mut many) = (some(3), AT_ONCE);
        assert_eq!(settle(&mut waiting, &mut many, 3, Err(Refused { why: "offline".into(), bad: false })).as_deref(), Some("offline"));
        assert_eq!(waiting.len(), 3);
    }

    #[test]
    fn describes_a_listen() {
        let s = Scrobble { artist: "TUYU".into(), track: "Under Kids".into(), album: "".into(), duration: 204, timestamp: 42 };
        let l = listen(&s, Some(s.timestamp));
        assert_eq!((l["listened_at"].as_i64(), l["track_metadata"]["artist_name"].as_str()), (Some(42), Some("TUYU")));
        assert_eq!(l["track_metadata"]["additional_info"]["duration_ms"], 204_000);
        assert!(l["track_metadata"].get("release_name").is_none());
        // the song playing now has no time yet
        assert!(listen(&s, None).get("listened_at").is_none());
    }

    #[test]
    fn only_a_token_goes_in_the_header() {
        assert!(valid_token("0f1e2d3c-4b5a-6978-8796-a5b4c3d2e1f0"));
        for bad in ["", "abc", "0f1e2d3c-4b5a-6978-8796-a5b4c3d2e1f\n", "0f1e2d3c44b5a469784879644a5b4c3d2e1f"] {
            assert!(!valid_token(bad), "{bad:?}");
        }
    }
}
