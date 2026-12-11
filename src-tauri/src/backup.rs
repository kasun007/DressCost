//! Backups: a copy of the whole database (workspaces, items, materials,
//! settings and user accounts) saved as one `.dresscost` file in the backup
//! folder, e.g. "DressCost Backup 24 Nov 2026 at 11.23.dresscost".
//!
//! Only the latest backup is kept: each new one replaces the one before. A
//! backup is made once a day when the app opens, and before anything that
//! replaces all the data (restoring, loading the demo data or deleting it all).

use crate::db;
use crate::error::{AppError, AppResult};
use rusqlite::{Connection, OpenFlags, MAIN_DB};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// The file extension of a backup.
pub const EXTENSION: &str = "dresscost";

/// A backup is made on start when the latest one is older than this.
const AUTOMATIC_EVERY: Duration = Duration::from_secs(20 * 60 * 60);

fn folder_error(folder: &Path, error: std::io::Error) -> AppError {
    AppError::Rule(format!("Could not use the backup folder {}: {error}", folder.display()))
}

/// A backup's file name, e.g. "DressCost Backup 24 Nov 2026 at 11.23".
fn file_name(time: chrono::DateTime<chrono::Local>, copy: u32) -> String {
    let stamp = time.format("%-d %b %Y at %H.%M");
    match copy {
        1 => format!("DressCost Backup {stamp}.{EXTENSION}"),
        n => format!("DressCost Backup {stamp} ({n}).{EXTENSION}"),
    }
}

/// Save a backup in `folder` without removing older ones.
fn save(db: &Connection, folder: &Path) -> AppResult<PathBuf> {
    std::fs::create_dir_all(folder).map_err(|e| folder_error(folder, e))?;

    let now = chrono::Local::now();
    let mut copy = 1;
    let mut file = folder.join(file_name(now, copy));
    while file.exists() {
        copy += 1;
        file = folder.join(file_name(now, copy));
    }

    // A consistent snapshot, even while the app is writing.
    db.execute("VACUUM INTO ?1", [file.to_string_lossy()])?;
    // A single self-contained file, readable without -wal/-shm files beside it.
    Connection::open(&file)?.pragma_update(None, "journal_mode", "DELETE")?;
    Ok(file)
}

/// Save a backup in `folder`, replacing the one before; returns the new file.
pub fn create(db: &Connection, folder: &Path) -> AppResult<PathBuf> {
    let file = save(db, folder)?;
    keep_latest(folder)?;
    Ok(file)
}

/// Whether the database holds anything worth backing up.
pub fn has_data(db: &Connection) -> AppResult<bool> {
    Ok(db.query_row(
        "SELECT EXISTS (SELECT 1 FROM users) OR EXISTS (SELECT 1 FROM workspaces) OR EXISTS (SELECT 1 FROM materials)",
        [],
        |row| row.get(0),
    )?)
}

/// Make the daily backup, if one is due. Returns the new file.
pub fn automatic(db: &Connection, folder: &Path) -> AppResult<Option<PathBuf>> {
    if !has_data(db)? {
        return Ok(None);
    }
    let due = files(folder)
        .first()
        .is_none_or(|latest| latest.modified.elapsed().map_or(true, |age| age >= AUTOMATIC_EVERY));

    if due {
        create(db, folder).map(Some)
    } else {
        Ok(None)
    }
}

/// Delete every backup in `folder` but the newest.
fn keep_latest(folder: &Path) -> AppResult<()> {
    for old in files(folder).into_iter().skip(1) {
        std::fs::remove_file(&old.path).map_err(|e| folder_error(folder, e))?;
    }
    Ok(())
}

struct File {
    path: PathBuf,
    name: String,
    modified: SystemTime,
    size: u64,
}

/// The backup files in `folder`, newest first.
fn files(folder: &Path) -> Vec<File> {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return Vec::new();
    };

    let mut files: Vec<File> = entries
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            if path.extension()?.to_str()? != EXTENSION {
                return None;
            }
            let meta = entry.metadata().ok().filter(|m| m.is_file())?;
            Some(File {
                name: path.file_name()?.to_string_lossy().into_owned(),
                modified: meta.modified().unwrap_or(SystemTime::UNIX_EPOCH),
                size: meta.len(),
                path,
            })
        })
        .collect();

    files.sort_by(|a, b| b.modified.cmp(&a.modified));
    files
}

/// The latest backup in `folder`, with what it holds; null if there is none.
pub fn latest(folder: &Path) -> Value {
    let Some(file) = files(folder).into_iter().next() else {
        return Value::Null;
    };
    let created: chrono::DateTime<chrono::Local> = file.modified.into();

    json!({
        "name": file.name,
        "created_at": created.format("%Y-%m-%d %H:%M:%S").to_string(),
        "size": file.size,
        // Null when the file can't be read as a backup.
        "counts": inspect(&file.path).ok(),
    })
}

/// What a backup holds, after checking that it is one this version can restore.
pub fn inspect(file: &Path) -> AppResult<Value> {
    let not_a_backup = || AppError::Rule("This file isn't a DressCost backup.".into());

    let c = Connection::open_with_flags(file, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX)
        .map_err(|_| not_a_backup())?;
    let version: i64 = c.query_row("PRAGMA user_version", [], |row| row.get(0)).map_err(|_| not_a_backup())?;
    if version < 1 {
        return Err(not_a_backup());
    }
    if version > db::VERSION {
        return Err(AppError::Rule(
            "This backup was made by a newer version of DressCost. Update DressCost to restore it.".into(),
        ));
    }

    let count = |table: &str| -> AppResult<i64> {
        c.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |row| row.get(0)).map_err(|_| not_a_backup())
    };
    let users = if version >= 2 { count("users")? } else { 0 };

    Ok(json!({
        "workspaces": count("workspaces")?,
        "projects": count("projects")?,
        "items": count("items")?,
        "materials": count("materials")?,
        "users": users,
    }))
}

/// Replace everything in the database with a backup. The current data is
/// backed up first, and that backup becomes the latest one, so the restore
/// can be undone.
pub fn restore(db: &mut Connection, file: &Path, folder: &Path) -> AppResult<()> {
    inspect(file)?;
    if has_data(db)? {
        save(db, folder)?;
    }

    db.restore(MAIN_DB, file, None::<fn(rusqlite::backup::Progress)>)?;
    // A backup from an older version is brought up to date.
    db::migrate(db)?;
    // Only now, as `file` may itself be the previous backup.
    keep_latest(folder)
}

/// A backup in `folder`, by file name (not a path, so nothing outside it).
pub fn find(folder: &Path, name: &str) -> AppResult<PathBuf> {
    let file = folder.join(name);
    let plain = Path::new(name).file_name().is_some_and(|n| n == name);
    let is_backup = file.extension().is_some_and(|e| e == EXTENSION);
    if !plain || !is_backup || !file.is_file() {
        return Err(AppError::Rule("That backup is no longer in the backup folder.".into()));
    }
    Ok(file)
}

/// Check that a folder chosen for backups exists and can be written to.
pub fn check_folder(folder: &Path) -> AppResult<()> {
    if !folder.is_dir() {
        return Err(AppError::Rule("Choose a folder for the backups.".into()));
    }
    let probe = folder.join(".dresscost-write-check");
    std::fs::write(&probe, b"").map_err(|e| folder_error(folder, e))?;
    let _ = std::fs::remove_file(probe);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actions::save_workspace;
    use chrono::TimeZone;

    /// A new, empty folder under the system's temp folder.
    fn temp_folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("dresscost-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    fn workspaces(db: &Connection) -> Vec<String> {
        let mut statement = db.prepare("SELECT name FROM workspaces ORDER BY name").unwrap();
        statement.query_map([], |row| row.get(0)).unwrap().map(Result::unwrap).collect()
    }

    #[test]
    fn names_backups_by_date_and_time() {
        let time = chrono::Local.with_ymd_and_hms(2026, 11, 24, 9, 5, 0).unwrap();
        assert_eq!(file_name(time, 1), "DressCost Backup 24 Nov 2026 at 09.05.dresscost");
        assert_eq!(file_name(time, 2), "DressCost Backup 24 Nov 2026 at 09.05 (2).dresscost");
    }

    #[test]
    fn keeps_only_the_latest_backup() {
        let folder = temp_folder("latest");
        let db = db::open_in_memory();
        for _ in 0..3 {
            create(&db, &folder).unwrap();
        }
        assert_eq!(files(&folder).len(), 1);
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn restores_the_only_backup_and_keeps_the_data_from_before() {
        let folder = temp_folder("restore");
        let mut db = db::open(&folder.join("live.sqlite")).unwrap();
        save_workspace(&db, None, &json!({ "name": "2026 Fashion" })).unwrap();

        let file = create(&db, &folder).unwrap();
        save_workspace(&db, None, &json!({ "name": "Bespoke" })).unwrap();
        assert_eq!(latest(&folder)["counts"]["workspaces"], 1);

        restore(&mut db, &file, &folder).unwrap();
        assert_eq!(workspaces(&db), ["2026 Fashion"]);

        // The backup left is the data from just before the restore.
        assert_eq!(files(&folder).len(), 1);
        assert_eq!(latest(&folder)["counts"]["workspaces"], 2);

        // The restored database still takes changes.
        save_workspace(&db, None, &json!({ "name": "After" })).unwrap();
        assert_eq!(workspaces(&db), ["2026 Fashion", "After"]);
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn refuses_files_that_are_not_backups() {
        let folder = temp_folder("refuse");
        let file = folder.join(format!("notes.{EXTENSION}"));
        std::fs::write(&file, "not a database").unwrap();

        let mut db = db::open_in_memory();
        assert!(matches!(restore(&mut db, &file, &folder), Err(AppError::Rule(_))));
        assert!(find(&folder, "../notes.dresscost").is_err());
        assert!(find(&folder, &format!("notes.{EXTENSION}")).is_ok());
        let _ = std::fs::remove_dir_all(&folder);
    }
}
