// SponsorBlock (sponsor.ajay.app): the parts of a YouTube video that aren't the song, marked by its community, so they can
// be skipped. Off until turned on. The service never learns which video plays: it's asked for every video whose id's
// SHA-256 starts with the same four digits (some ninety of them), and the right one is picked out here.
use serde_json::Value;
use sha2::{Digest, Sha256};
use tauri_plugin_http::reqwest;

const API: &str = "https://sponsor.ajay.app/api/skipSegments/";
/// What isn't the song: talking and sketches in a music video, and what's there to sell something or ask for likes.
const KINDS: &str = r#"["music_offtopic","sponsor","selfpromo","interaction"]"#;

fn prefix(id: &str) -> String {
    Sha256::digest(id.as_bytes()).iter().take(2).map(|b| format!("{b:02x}")).collect()
}

/// The parts of `id` to skip, in seconds, in order; ones that touch or overlap are one.
fn parts(reply: &Value, id: &str) -> Vec<(f64, f64)> {
    let mut all: Vec<(f64, f64)> = reply
        .as_array()
        .into_iter()
        .flatten()
        .filter(|v| v["videoID"] == id)
        .flat_map(|v| v["segments"].as_array().into_iter().flatten())
        .filter(|s| s["actionType"] == "skip")
        .filter_map(|s| Some((s["segment"][0].as_f64()?.max(0.0), s["segment"][1].as_f64()?)))
        .filter(|(a, b)| b - a >= 1.0)
        .collect();
    all.sort_by(|x, y| x.0.total_cmp(&y.0));
    let mut out: Vec<(f64, f64)> = Vec::new();
    for (a, b) in all {
        match out.last_mut() {
            Some(last) if a <= last.1 + 0.5 => last.1 = last.1.max(b),
            _ => out.push((a, b)),
        }
    }
    out
}

#[tauri::command]
pub async fn skip_parts(id: String) -> Result<Vec<(f64, f64)>, String> {
    if !crate::ytdlp::valid_video_id(&id) {
        return Err("Not a YouTube video.".into());
    }
    let client = reqwest::Client::builder().user_agent(crate::UA).timeout(std::time::Duration::from_secs(10)).build().map_err(|e| e.to_string())?;
    let r = client.get(format!("{API}{}", prefix(&id))).query(&[("categories", KINDS), ("service", "YouTube")]).send().await.map_err(|e| format!("SponsorBlock: {e}"))?;
    match r.status().as_u16() {
        // none of them has any
        404 => Ok(vec![]),
        200 => Ok(parts(&serde_json::from_str(&r.text().await.map_err(|e| e.to_string())?).map_err(|e| e.to_string())?, &id)),
        s => Err(format!("SponsorBlock answered {s}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asks_by_prefix_and_picks_its_own_video_out() {
        assert_eq!(prefix("dQw4w9WgXcQ"), "5f6b");
        let s = |a: f64, b: f64, how: &str| serde_json::json!({ "actionType": how, "segment": [a, b] });
        let j = serde_json::json!([
            { "videoID": "other000000", "segments": [s(0.0, 99.0, "skip")] },
            { "videoID": "kJQP7kiw5Fk", "segments": [s(249.4, 281.5, "skip"), s(0.0, 21.8, "skip"), s(20.0, 23.0, "skip"), s(60.0, 60.4, "skip"), s(90.0, 95.0, "mute")] },
        ]);
        assert_eq!(parts(&j, "kJQP7kiw5Fk"), [(0.0, 23.0), (249.4, 281.5)]);
        assert!(parts(&j, "nothing0000").is_empty() && parts(&serde_json::json!({}), "x").is_empty());
    }

    #[test]
    #[ignore = "asks SponsorBlock"]
    fn real_parts() {
        let p = tauri::async_runtime::block_on(skip_parts("kJQP7kiw5Fk".into())).unwrap();
        println!("{p:?}");
        assert!(p.len() >= 2 && p[0].0 < 1.0 && p[0].1 > 10.0);
    }
}
