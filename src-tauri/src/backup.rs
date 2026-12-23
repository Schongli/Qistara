// Settings › General › Backup: the library database as one file. It holds your playlists, ratings, favourites, play
// history, settings and saved YouTube songs; no music, and no sign-ins (those are in the OS secret store). A restore is
// checked and set down beside the database, and takes its place at the next start (`apply`), before anything opens it.
use crate::db;
use rusqlite::{Connection, OpenFlags};
use std::path::Path;
use tauri::{AppHandle, Manager, State};

const EXT: &str = "qistara";
const WAITING: &str = "library.db.restore";
/// The database a restore replaced, kept until the next one.
const BEFORE: &str = "library.db.before-restore";

fn save(c: &Connection, to: &Path) -> Result<(), String> {
    if to.extension().and_then(|e| e.to_str()).is_none_or(|e| !e.eq_ignore_ascii_case(EXT)) {
        return Err(format!("Backups are saved as .{EXT} files."));
    }
    // written whole beside it first: a full disk doesn't cost you the backup that was there
    let tmp = to.with_extension("qistara-part");
    let _ = std::fs::remove_file(&tmp);
    let done = c.execute("VACUUM INTO ?1", [tmp.to_string_lossy()]).map_err(|e| e.to_string());
    done.and_then(|_| std::fs::rename(&tmp, to).map_err(|e| e.to_string())).inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })
}

/// Checks that a file is a Qistara backup this version can read: how many playlists and songs it has.
fn check(from: &Path) -> Result<(i64, i64), String> {
    const NOT: &str = "This isn't a Qistara backup.";
    let c = Connection::open_with_flags(from, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX).map_err(|_| NOT)?;
    let one = |sql: &str| c.query_row(sql, [], |r| r.get::<_, i64>(0)).map_err(|_| NOT.to_string());
    let version = one("PRAGMA user_version")?;
    // nothing in the file may run by itself
    if version < 1 || one("SELECT COUNT(*) FROM sqlite_master WHERE type IN ('trigger', 'view')")? != 0 {
        return Err(NOT.into());
    }
    if version > db::VERSION {
        return Err("This backup is from a newer Qistara. Update Qistara first.".into());
    }
    if c.query_row("PRAGMA quick_check", [], |r| r.get::<_, String>(0)).ok().as_deref() != Some("ok") {
        return Err("This backup is damaged.".into());
    }
    one("SELECT COUNT(*) FROM kv")?;
    Ok((one("SELECT COUNT(*) FROM playlists")?, one("SELECT COUNT(*) FROM tracks")?))
}

fn prepare(from: &Path, dir: &Path) -> Result<(), String> {
    check(from)?;
    let tmp = dir.join("library.db.restore-part");
    std::fs::copy(from, &tmp).map_err(|e| e.to_string())?;
    // every file is read again: its cover may not be in this computer's cache
    let c = Connection::open(&tmp).map_err(|e| e.to_string())?;
    c.execute("UPDATE tracks SET mtime = 0", []).map_err(|e| e.to_string())?;
    c.close().map_err(|(_, e)| e.to_string())?;
    std::fs::rename(&tmp, dir.join(WAITING)).map_err(|e| e.to_string())
}

/// At the start, before the database is opened: a restore that is waiting takes its place.
pub fn apply(dir: &Path) -> std::io::Result<bool> {
    let waiting = dir.join(WAITING);
    if !waiting.exists() {
        return Ok(false);
    }
    // with its write-ahead log, which has the last changes
    for tail in ["-wal", "-shm", ""] {
        let (now, before) = (dir.join(format!("library.db{tail}")), dir.join(format!("{BEFORE}{tail}")));
        let _ = std::fs::remove_file(&before);
        if now.exists() {
            std::fs::rename(now, before)?;
        }
    }
    std::fs::rename(waiting, dir.join("library.db"))?;
    Ok(true)
}

#[tauri::command(async)]
pub fn backup_save(lib: State<crate::Lib>, path: String) -> Result<(), String> {
    save(&lib.db.lock().unwrap(), Path::new(&path))
}

/// What a backup has in it, to ask before restoring it: (playlists, songs).
#[tauri::command(async)]
pub fn backup_check(path: String) -> Result<(i64, i64), String> {
    check(Path::new(&path))
}

/// Restarts Qistara with a backup's database.
#[tauri::command(async)]
pub fn backup_restore(app: AppHandle, lib: State<crate::Lib>, path: String) -> Result<(), String> {
    prepare(Path::new(&path), &app.path().app_local_data_dir().map_err(|e| e.to_string())?)?;
    // let go of the database: Windows won't move a file that's open, and this process may still be ending
    *lib.db.lock().unwrap() = Connection::open_in_memory().map_err(|e| e.to_string())?;
    app.restart()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_backup_comes_back_whole_and_the_old_library_is_kept() {
        let d = tempfile::tempdir().unwrap();
        let (dir, file) = (d.path(), d.path().join("mine.qistara"));
        let c = db::open(&dir.join("library.db")).unwrap();
        db::kv_set(&c, "settings", "{\"zoom\":1.25}").unwrap();
        db::upsert(&c, &db::Track { path: "a.flac".into(), title: "A".into(), kind: "audio".into(), mtime: 7, ..Default::default() }).unwrap();
        let list = crate::user::create(&c, "Mix", None, 1).unwrap();
        save(&c, &file).unwrap();
        save(&c, &file).unwrap(); // over an earlier one
        assert_eq!(check(&file).unwrap(), (1, 1));

        crate::user::delete(&c, list).unwrap();
        prepare(&file, dir).unwrap();
        drop(c);
        assert!(apply(dir).unwrap());
        assert!(!apply(dir).unwrap()); // once
        let c = db::open(&dir.join("library.db")).unwrap();
        assert_eq!(db::kv_get(&c, "settings").unwrap().as_deref(), Some("{\"zoom\":1.25}"));
        assert_eq!(crate::user::playlists(&c).unwrap().len(), 1);
        assert_eq!(db::tracks(&c).unwrap()[0].mtime, 0);
        assert!(crate::user::playlists(&db::open(&dir.join(BEFORE)).unwrap()).unwrap().is_empty());
    }

    #[test]
    fn only_a_backup_is_restored() {
        let d = tempfile::tempdir().unwrap();
        let f = |n: &str| d.path().join(n);
        std::fs::write(f("song.qistara"), b"fLaC....").unwrap();
        assert_eq!(check(&f("song.qistara")).unwrap_err(), "This isn't a Qistara backup.");
        assert!(check(&f("gone.qistara")).is_err());
        let c = db::open(&f("other.db")).unwrap();
        assert!(save(&c, &f("notes.txt")).is_err());
        c.execute_batch("CREATE TRIGGER t AFTER INSERT ON kv BEGIN DELETE FROM playlists; END").unwrap();
        assert!(check(&f("other.db")).is_err());
        c.execute_batch("DROP TRIGGER t; PRAGMA user_version = 99").unwrap();
        assert!(check(&f("other.db")).unwrap_err().contains("newer"));
        assert!(prepare(&f("other.db"), d.path()).is_err() && !f(WAITING).exists());
    }
}
