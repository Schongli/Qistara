// User data: playlists, ratings, Loved, play/skip counts and play history. A song is a library track (its id) or a
// YouTube song, which has no file (its ytdl:// path, kept in `streams` with what's needed to show it).
use rusqlite::{params, Connection, Result, Row};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Debug, PartialEq, Clone)]
#[serde(untagged)]
pub enum Item {
    Track(i64),
    Stream(String),
}

fn item(r: &Row, track: usize, stream: usize) -> Result<Item> {
    Ok(match r.get::<_, Option<i64>>(track)? {
        Some(id) => Item::Track(id),
        None => Item::Stream(r.get(stream)?),
    })
}

#[derive(Serialize, Deserialize, Debug, PartialEq, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub struct Stream {
    pub path: String,
    pub title: String,
    #[serde(default)]
    pub artist: String,
    #[serde(default)]
    pub album: String,
    #[serde(default)]
    pub duration: f64,
    #[serde(default)]
    pub art: Option<String>,
    #[serde(default)]
    pub plays: u32,
    #[serde(default)]
    pub last_played: Option<i64>,
}

/// A YouTube song, or one on your server by its name there (servers.rs): neither path holds a sign-in. Other streams
/// aren't songs.
fn is_song(path: &str) -> bool {
    path.strip_prefix("ytdl://https://www.youtube.com/watch?v=").is_some_and(crate::ytmusic::valid_video) || crate::servers::parse_path(path).is_some()
}

fn keep(c: &Connection, s: &Stream) -> Result<()> {
    c.prepare_cached(
        "INSERT INTO streams(path, title, artist, album, duration, art) VALUES (?1,?2,?3,?4,?5,?6)
         ON CONFLICT(path) DO UPDATE SET title=excluded.title, artist=excluded.artist, album=excluded.album,
           duration=excluded.duration, art=excluded.art",
    )?
    .execute(params![s.path, s.title, s.artist, s.album, s.duration, s.art])?;
    Ok(())
}

pub fn streams(c: &Connection) -> Result<Vec<Stream>> {
    let mut s = c.prepare(
        "SELECT s.path, title, artist, album, duration, art, COUNT(p.played_at), MAX(p.played_at)
         FROM streams s LEFT JOIN stream_plays p ON p.path = s.path GROUP BY s.path",
    )?;
    s.query_map([], |r| {
        Ok(Stream {
            path: r.get(0)?, title: r.get(1)?, artist: r.get(2)?, album: r.get(3)?, duration: r.get(4)?, art: r.get(5)?,
            plays: r.get(6)?, last_played: r.get(7)?,
        })
    })?
    .collect()
}

#[derive(Serialize, Debug, PartialEq)]
pub struct Playlist {
    pub id: i64,
    pub name: String,
    pub rules: Option<String>, // JSON smart rules; None = a manual playlist
    pub folder: String,
    pub items: Vec<Item>,
}

pub fn playlists(c: &Connection) -> Result<Vec<Playlist>> {
    let mut items = c.prepare("SELECT track_id, stream FROM playlist_items WHERE playlist_id = ?1 ORDER BY pos")?;
    let mut s = c.prepare("SELECT id, name, rules, folder FROM playlists ORDER BY pos, id")?;
    let rows = s.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?;
    rows.map(|row| {
        let (id, name, rules, folder) = row?;
        let items = items.query_map([id], |r| item(r, 0, 1))?.collect::<Result<_>>()?;
        Ok(Playlist { id, name, rules, folder, items })
    })
    .collect()
}

pub fn create(c: &Connection, name: &str, rules: Option<&str>, now: i64) -> Result<i64> {
    c.execute(
        "INSERT INTO playlists(name, rules, created_at, pos) VALUES (?1, ?2, ?3, (SELECT IFNULL(MAX(pos), -1) + 1 FROM playlists))",
        params![name, rules, now],
    )?;
    Ok(c.last_insert_rowid())
}

pub fn update(c: &Connection, id: i64, name: &str, rules: Option<&str>) -> Result<()> {
    c.execute("UPDATE playlists SET name = ?2, rules = ?3 WHERE id = ?1", params![id, name, rules])?;
    Ok(())
}

/// The sidebar's order and folders: every playlist, as it should be listed.
pub fn arrange(c: &mut Connection, order: &[(i64, String)]) -> Result<()> {
    let tx = c.transaction()?;
    for (pos, (id, folder)) in order.iter().enumerate() {
        tx.execute("UPDATE playlists SET pos = ?2, folder = ?3 WHERE id = ?1", params![id, pos as i64, folder.trim()])?;
    }
    tx.commit()
}

pub fn delete(c: &Connection, id: i64) -> Result<()> {
    c.execute("DELETE FROM playlists WHERE id = ?1", [id])?;
    Ok(())
}

/// Replaces a manual playlist's order in one transaction (add, remove and reorder all use this). `streams`: what the
/// list's YouTube songs are, for those not known yet; one that isn't known by then is left out, as is a deleted track.
pub fn set_items(c: &mut Connection, id: i64, items: &[Item], streams: &[Stream]) -> Result<()> {
    let tx = c.transaction()?;
    for s in streams.iter().filter(|s| is_song(&s.path)) {
        keep(&tx, s)?;
    }
    tx.execute("DELETE FROM playlist_items WHERE playlist_id = ?1", [id])?;
    {
        let mut track = tx.prepare("INSERT INTO playlist_items(playlist_id, pos, track_id) SELECT ?1, ?2, id FROM tracks WHERE id = ?3")?;
        let mut stream = tx.prepare("INSERT INTO playlist_items(playlist_id, pos, stream) SELECT ?1, ?2, path FROM streams WHERE path = ?3")?;
        for (pos, it) in items.iter().enumerate() {
            match it {
                Item::Track(t) => track.execute(params![id, pos as i64, t])?,
                Item::Stream(p) => stream.execute(params![id, pos as i64, p])?,
            };
        }
    }
    tx.commit()
}

pub fn rate(c: &Connection, id: i64, rating: u8) -> Result<()> {
    c.execute("UPDATE tracks SET rating = ?2 WHERE id = ?1", params![id, rating.min(5)])?;
    Ok(())
}

pub fn love(c: &Connection, id: i64, loved: bool) -> Result<()> {
    c.execute("UPDATE tracks SET loved = ?2 WHERE id = ?1", params![id, loved])?;
    Ok(())
}

pub fn played(c: &Connection, id: i64, at: i64) -> Result<()> {
    c.execute("UPDATE tracks SET play_count = play_count + 1, last_played = ?2 WHERE id = ?1", params![id, at])?;
    c.execute("INSERT INTO plays(track_id, played_at) VALUES (?1, ?2)", params![id, at])?;
    Ok(())
}

pub fn skipped(c: &Connection, id: i64) -> Result<()> {
    c.execute("UPDATE tracks SET skip_count = skip_count + 1 WHERE id = ?1", [id])?;
    Ok(())
}

/// A YouTube song was heard.
pub fn stream_played(c: &mut Connection, s: &Stream, at: i64) -> Result<bool> {
    if !is_song(&s.path) {
        return Ok(false);
    }
    let tx = c.transaction()?;
    keep(&tx, s)?;
    tx.execute("INSERT INTO stream_plays(path, played_at) VALUES (?1, ?2)", params![s.path, at])?;
    tx.commit()?;
    Ok(true)
}

/// Every play, library and YouTube alike: which song, how long it is, when.
const PLAYS: &str = "SELECT track_id, NULL AS stream, t.duration AS secs, played_at AS at FROM plays JOIN tracks t ON t.id = track_id
  UNION ALL SELECT NULL, s.path, s.duration, played_at FROM stream_plays JOIN streams s USING (path)";

/// Most-played songs since `since` (unix seconds), for "Your Top".
pub fn top(c: &Connection, since: i64) -> Result<Vec<(Item, i64)>> {
    let mut s = c.prepare(&format!(
        "SELECT track_id, stream, COUNT(*) AS n FROM ({PLAYS}) WHERE at >= ?1 GROUP BY track_id, stream ORDER BY n DESC, MAX(at) DESC LIMIT 500"
    ))?;
    s.query_map([since], |r| Ok((item(r, 0, 1)?, r.get(2)?)))?.collect()
}

/// When you listen: plays and seconds for each day there were any (local dates, oldest first), and plays in each hour
/// of the day since `since`. A play counts as the whole song.
#[derive(Serialize, Debug, PartialEq)]
pub struct When {
    pub days: Vec<(String, i64, f64)>,
    pub hours: Vec<i64>,
}

pub fn when(c: &Connection, since: i64) -> Result<When> {
    let mut s = c.prepare(&format!("SELECT date(at, 'unixepoch', 'localtime') AS day, COUNT(*), SUM(secs) FROM ({PLAYS}) GROUP BY day ORDER BY day"))?;
    let days = s.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<Result<_>>()?;
    let mut hours = vec![0; 24];
    let mut s = c.prepare(&format!("SELECT CAST(strftime('%H', at, 'unixepoch', 'localtime') AS INTEGER) AS h, COUNT(*) FROM ({PLAYS}) WHERE at >= ?1 GROUP BY h"))?;
    for row in s.query_map([since], |r| Ok((r.get::<_, i64>(0)?, r.get(1)?)))? {
        let (h, n) = row?;
        hours[h.clamp(0, 23) as usize] = n;
    }
    Ok(When { days, hours })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;

    fn setup() -> (tempfile::TempDir, Connection) {
        let d = tempfile::tempdir().unwrap();
        let c = db::open(&d.path().join("t.db")).unwrap();
        for (i, p) in ["a", "b", "c"].iter().enumerate() {
            db::upsert(&c, &db::Track { path: p.to_string(), title: p.to_string(), kind: "audio".into(), added_at: i as i64, ..Default::default() }).unwrap();
        }
        (d, c)
    }

    #[test]
    fn playlists_keep_order_and_drop_deleted_tracks() {
        let (_d, mut c) = setup();
        let id = create(&c, "Mix", None, 1).unwrap();
        let ids = |v: &[i64]| v.iter().map(|&i| Item::Track(i)).collect::<Vec<_>>();
        set_items(&mut c, id, &ids(&[3, 1, 2, 1]), &[]).unwrap();
        assert_eq!(playlists(&c).unwrap()[0].items, ids(&[3, 1, 2, 1]));
        c.execute("DELETE FROM tracks WHERE id = 1", []).unwrap();
        assert_eq!(playlists(&c).unwrap()[0].items, ids(&[3, 2]));
        update(&c, id, "Renamed", Some(r#"{"match":"all","rules":[]}"#)).unwrap();
        let p = &playlists(&c).unwrap()[0];
        assert_eq!((p.name.as_str(), p.rules.is_some()), ("Renamed", true));
        delete(&c, id).unwrap();
        assert!(playlists(&c).unwrap().is_empty());
    }

    fn song(id: &str) -> Stream {
        Stream { path: format!("ytdl://https://www.youtube.com/watch?v={id}"), title: id.into(), duration: 60.0, ..Default::default() }
    }

    #[test]
    fn a_playlist_mixes_files_and_youtube_songs() {
        let (_d, mut c) = setup();
        let id = create(&c, "Mix", None, 1).unwrap();
        let (yt, server) = (song("dQw4w9WgXcQ"), Stream { path: "https://music.example/rest/stream?id=1&t=secret".into(), ..Default::default() });
        let mix = [Item::Track(2), Item::Stream(yt.path.clone()), Item::Stream(server.path.clone()), Item::Track(99)];
        set_items(&mut c, id, &mix, &[yt.clone(), server]).unwrap();
        // the server's address (it carries a sign-in) and a track that's gone are left out
        assert_eq!(playlists(&c).unwrap()[0].items, mix[..2]);
        // the song stays known, so later edits needn't describe it again
        set_items(&mut c, id, &[Item::Stream(yt.path.clone()), Item::Track(2)], &[]).unwrap();
        assert_eq!(playlists(&c).unwrap()[0].items, [Item::Stream(yt.path.clone()), Item::Track(2)]);
        assert_eq!(streams(&c).unwrap(), [yt]);
        assert_eq!(serde_json::to_string(&mix[..2]).unwrap(), r#"[2,"ytdl://https://www.youtube.com/watch?v=dQw4w9WgXcQ"]"#);
    }

    #[test]
    fn playlists_are_listed_as_arranged() {
        let (_d, mut c) = setup();
        let ids: Vec<i64> = ["A", "B", "C"].iter().map(|n| create(&c, n, None, 1).unwrap()).collect();
        arrange(&mut c, &[(ids[2], String::new()), (ids[0], " Gym ".into()), (ids[1], "Gym".into())]).unwrap();
        create(&c, "D", None, 1).unwrap(); // a new one goes last
        let got: Vec<_> = playlists(&c).unwrap().into_iter().map(|p| (p.name, p.folder)).collect();
        assert_eq!(got, [("C", ""), ("A", "Gym"), ("B", "Gym"), ("D", "")].map(|(a, b)| (a.to_string(), b.to_string())));
    }

    #[test]
    fn earlier_playlists_survive_the_move_to_mixed_ones() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("old.db");
        db::open_at(&f, 3).unwrap().execute_batch(
            "INSERT INTO tracks(id, path, mtime, size, kind, title, added_at) VALUES (7, 'a', 0, 0, 'audio', 'a', 0), (8, 'b', 0, 0, 'audio', 'b', 0);
             INSERT INTO playlists(id, name, created_at) VALUES (5, 'newer', 20), (6, 'older', 10);
             INSERT INTO playlist_items VALUES (5, 0, 8), (5, 1, 7), (6, 0, 7);",
        ).unwrap();
        let c = db::open(&f).unwrap();
        let got: Vec<_> = playlists(&c).unwrap().into_iter().map(|p| (p.id, p.items)).collect();
        assert_eq!(got, [(6, vec![Item::Track(7)]), (5, vec![Item::Track(8), Item::Track(7)])]);
    }

    #[test]
    fn removing_a_song_looks_its_plays_and_playlists_up() {
        let (_d, c) = setup();
        for sql in ["SELECT 1 FROM plays WHERE track_id = 1", "SELECT 1 FROM playlist_items WHERE track_id = 1", "SELECT 1 FROM stream_plays WHERE path = 'x'", "SELECT 1 FROM playlist_items WHERE stream = 'x'", "SELECT 1 FROM playlist_items WHERE playlist_id = 1 ORDER BY pos"] {
            let plan: String = c.query_row(&format!("EXPLAIN QUERY PLAN {sql}"), [], |r| r.get(3)).unwrap();
            assert!(plan.starts_with("SEARCH"), "{sql}: {plan}");
        }
    }

    #[test]
    fn kv_store_upserts() {
        let (_d, c) = setup();
        assert_eq!(db::kv_get(&c, "settings").unwrap(), None);
        db::kv_set(&c, "settings", "{\"a\":1}").unwrap();
        db::kv_set(&c, "settings", "{\"a\":2}").unwrap();
        assert_eq!(db::kv_get(&c, "settings").unwrap().as_deref(), Some("{\"a\":2}"));
    }

    #[test]
    fn counts_plays_skips_and_tops() {
        let (_d, mut c) = setup();
        played(&c, 2, 100).unwrap();
        played(&c, 2, 200).unwrap();
        played(&c, 3, 300).unwrap();
        skipped(&c, 1).unwrap();
        rate(&c, 3, 9).unwrap();
        love(&c, 3, true).unwrap();
        let t = db::tracks(&c).unwrap();
        let by = |id: i64| t.iter().find(|x| x.id == id).unwrap();
        assert_eq!((by(2).plays, by(2).last_played, by(1).skips), (2, Some(200), 1));
        assert_eq!((by(3).rating, by(3).loved), (5, true)); // rating is capped at 5 stars
        assert_eq!(top(&c, 0).unwrap(), [(Item::Track(2), 2), (Item::Track(3), 1)]);
        assert_eq!(top(&c, 250).unwrap(), [(Item::Track(3), 1)]);
        // YouTube songs count with the rest
        let yt = song("dQw4w9WgXcQ");
        for at in [400, 500, 600] {
            assert!(stream_played(&mut c, &yt, at).unwrap());
        }
        assert!(!stream_played(&mut c, &Stream { path: "http://radio.example/live".into(), ..Default::default() }, 700).unwrap());
        assert_eq!(top(&c, 0).unwrap()[0], (Item::Stream(yt.path.clone()), 3));
        let known = &streams(&c).unwrap()[0];
        assert_eq!((known.plays, known.last_played), (3, Some(600)));
        let w = when(&c, 250).unwrap();
        assert_eq!((w.days.iter().map(|d| d.1).sum::<i64>(), w.hours.iter().sum::<i64>()), (6, 4));
        assert_eq!(w.days.iter().map(|d| d.2).sum::<f64>(), 180.0);
    }
}
