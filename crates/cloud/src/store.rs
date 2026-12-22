// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The sync state: what OneDrive and the disk looked like the last time
//! they agreed, one row per item, plus the change-list position and recent
//! activity. One SQLite file per account in
//! `$XDG_DATA_HOME/steward/cloud/<account>.db`.

use std::path::{Path, PathBuf};

use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};

/// The database's versions, oldest first: step `n` takes version `n` to
/// `n + 1`. A released step never changes; a new version is a new step at
/// the end. The state says what was already synced, so it is always carried
/// over, never dropped: without it a deletion made while Steward was closed
/// would come back, and an edit could look like a conflict.
const MIGRATIONS: &[&str] = &[SCHEMA_1, "ALTER TABLE item ADD COLUMN local_hash TEXT"];

const SCHEMA_1: &str = "
CREATE TABLE item (
    id TEXT PRIMARY KEY,
    parent_id TEXT,
    path TEXT NOT NULL UNIQUE,
    is_dir INTEGER NOT NULL,
    etag TEXT,
    ctag TEXT,
    size INTEGER NOT NULL DEFAULT 0,
    cloud_mtime INTEGER NOT NULL DEFAULT 0,
    hash TEXT,
    local_size INTEGER,
    local_mtime INTEGER,
    local_inode INTEGER,
    -- online | local | pinned (on demand); local in full sync
    pin TEXT NOT NULL DEFAULT 'local',
    -- ok | error
    state TEXT NOT NULL DEFAULT 'ok',
    problem TEXT,
    shared INTEGER NOT NULL DEFAULT 0,
    web_url TEXT,
    last_opened INTEGER
);
CREATE INDEX item_parent ON item (parent_id);
CREATE INDEX item_inode ON item (local_inode);
CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT);
CREATE TABLE activity (
    id INTEGER PRIMARY KEY,
    at INTEGER NOT NULL,
    kind TEXT NOT NULL,      -- upload | download | delete | move | conflict | error
    path TEXT NOT NULL,
    detail TEXT
);
";

/// One item as last agreed.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Record {
    pub id: String,
    pub parent_id: Option<String>,
    /// Relative to the sync folder, `/`-separated, no leading slash.
    pub path: String,
    pub is_dir: bool,
    pub etag: Option<String>,
    pub ctag: Option<String>,
    pub size: u64,
    pub cloud_mtime: i64,
    /// The content's quickXorHash in OneDrive.
    pub hash: Option<String>,
    /// This computer's, when it differs although both are in step:
    /// OneDrive for Business writes its own details into Office files.
    pub local_hash: Option<String>,
    pub local_size: Option<u64>,
    pub local_mtime: Option<i64>,
    pub local_inode: Option<u64>,
    pub pin: String,
    pub state: String,
    pub problem: Option<String>,
    pub shared: bool,
    pub web_url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Activity {
    pub at: i64,
    pub kind: String,
    pub path: String,
    pub detail: Option<String>,
}

pub struct Store {
    conn: Connection,
}

fn row_to_record(r: &rusqlite::Row) -> rusqlite::Result<Record> {
    Ok(Record {
        id: r.get(0)?,
        parent_id: r.get(1)?,
        path: r.get(2)?,
        is_dir: r.get(3)?,
        etag: r.get(4)?,
        ctag: r.get(5)?,
        size: r.get::<_, i64>(6)? as u64,
        cloud_mtime: r.get(7)?,
        hash: r.get(8)?,
        local_size: r.get::<_, Option<i64>>(9)?.map(|v| v as u64),
        local_mtime: r.get(10)?,
        local_inode: r.get::<_, Option<i64>>(11)?.map(|v| v as u64),
        pin: r.get(12)?,
        state: r.get(13)?,
        problem: r.get(14)?,
        shared: r.get(15)?,
        web_url: r.get(16)?,
        local_hash: r.get(17)?,
    })
}

const COLUMNS: &str = "id, parent_id, path, is_dir, etag, ctag, size, cloud_mtime, hash, \
     local_size, local_mtime, local_inode, pin, state, problem, shared, web_url, local_hash";

/// Brings a database up to the latest of `steps`, all or nothing. One from
/// a newer Steward is refused and left as it is.
fn migrate(conn: &Connection, steps: &[&str]) -> rusqlite::Result<()> {
    let latest = steps.len() as i64;
    let version = || conn.pragma_query_value(None, "user_version", |r| r.get::<_, i64>(0));
    if version()? == latest {
        return Ok(());
    }
    // Several connections may open the file at once: the version is read
    // again once this one alone may write.
    let tx = rusqlite::Transaction::new_unchecked(conn, TransactionBehavior::Immediate)?;
    let from = version()?;
    if !(0..=latest).contains(&from) {
        return Err(rusqlite::Error::ToSqlConversionFailure(
            "the sync state was written by a newer Steward; update Steward to keep syncing".into(),
        ));
    }
    for step in &steps[from as usize..] {
        tx.execute_batch(step)?;
    }
    tx.pragma_update(None, "user_version", latest)?;
    tx.commit()
}

impl Store {
    pub fn path_for(account: &str) -> PathBuf {
        let safe: String = account
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '-' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        glib::user_data_dir()
            .join("steward")
            .join("cloud")
            .join(format!("{safe}.db"))
    }

    pub fn open(path: &Path) -> rusqlite::Result<Self> {
        use std::os::unix::fs::PermissionsExt;
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir); // E2-13 allow: Steward's own state folder
            let _ = std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700)); // E2-13 allow: Steward's own state folder
        }
        let store = Self::setup(Connection::open(path)?)?;
        // The list of the user's files and pending upload addresses: the
        // user's alone.
        for suffix in ["", "-wal", "-shm"] {
            let file = PathBuf::from(format!("{}{suffix}", path.display()));
            let _ = std::fs::set_permissions(file, std::fs::Permissions::from_mode(0o600)); // E2-13 allow: Steward's own state files
        }
        Ok(store)
    }

    pub fn open_in_memory() -> rusqlite::Result<Self> {
        Self::setup(Connection::open_in_memory()?)
    }

    fn setup(conn: Connection) -> rusqlite::Result<Self> {
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "synchronous", "NORMAL")?;
        // The daemon's worker, its FUSE view and its D-Bus side each hold a
        // connection: wait for one another rather than fail.
        conn.busy_timeout(std::time::Duration::from_secs(10))?;
        migrate(&conn, MIGRATIONS)?;
        Ok(Self { conn })
    }

    pub fn meta(&self, key: &str) -> Option<String> {
        self.conn
            .query_row("SELECT value FROM meta WHERE key = ?1", params![key], |r| {
                r.get(0)
            })
            .optional()
            .ok()
            .flatten()
    }

    pub fn set_meta(&self, key: &str, value: Option<&str>) -> rusqlite::Result<()> {
        match value {
            Some(v) => self.conn.execute(
                "INSERT INTO meta (key, value) VALUES (?1, ?2)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                params![key, v],
            )?,
            None => self
                .conn
                .execute("DELETE FROM meta WHERE key = ?1", params![key])?,
        };
        Ok(())
    }

    pub fn by_id(&self, id: &str) -> Option<Record> {
        self.conn
            .query_row(
                &format!("SELECT {COLUMNS} FROM item WHERE id = ?1"),
                params![id],
                row_to_record,
            )
            .optional()
            .ok()
            .flatten()
    }

    pub fn by_path(&self, path: &str) -> Option<Record> {
        self.conn
            .query_row(
                &format!("SELECT {COLUMNS} FROM item WHERE path = ?1"),
                params![path],
                row_to_record,
            )
            .optional()
            .ok()
            .flatten()
    }

    pub fn by_inode(&self, inode: u64) -> Option<Record> {
        self.conn
            .query_row(
                &format!("SELECT {COLUMNS} FROM item WHERE local_inode = ?1"),
                params![inode as i64],
                row_to_record,
            )
            .optional()
            .ok()
            .flatten()
    }

    pub fn all(&self) -> Vec<Record> {
        let Ok(mut s) = self
            .conn
            .prepare(&format!("SELECT {COLUMNS} FROM item ORDER BY path"))
        else {
            return Vec::new();
        };
        s.query_map([], row_to_record)
            .map(|rows| rows.flatten().collect())
            .unwrap_or_default()
    }

    /// Items directly or indirectly under a folder path.
    pub fn under(&self, path: &str) -> Vec<Record> {
        let Ok(mut s) = self.conn.prepare(&format!(
            "SELECT {COLUMNS} FROM item WHERE path > ?1 AND path < ?2 ORDER BY path"
        )) else {
            return Vec::new();
        };
        s.query_map(
            params![format!("{path}/"), format!("{path}0")],
            row_to_record,
        )
        .map(|rows| rows.flatten().collect())
        .unwrap_or_default()
    }

    pub fn put(&self, r: &Record) -> rusqlite::Result<()> {
        // A different item may hold this path (a rename onto an old name):
        // the newer record wins.
        let tx = self.conn.unchecked_transaction()?;
        tx.execute(
            "DELETE FROM item WHERE path = ?1 AND id != ?2",
            params![r.path, r.id],
        )?;
        tx.execute(
            &format!(
                "INSERT INTO item ({COLUMNS}) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18)
                 ON CONFLICT(id) DO UPDATE SET parent_id = excluded.parent_id, path = excluded.path,
                   is_dir = excluded.is_dir, etag = excluded.etag, ctag = excluded.ctag, size = excluded.size,
                   cloud_mtime = excluded.cloud_mtime, hash = excluded.hash, local_size = excluded.local_size,
                   local_mtime = excluded.local_mtime, local_inode = excluded.local_inode, pin = excluded.pin,
                   state = excluded.state, problem = excluded.problem, shared = excluded.shared,
                   web_url = excluded.web_url, local_hash = excluded.local_hash"
            ),
            params![
                r.id,
                r.parent_id,
                r.path,
                r.is_dir,
                r.etag,
                r.ctag,
                r.size as i64,
                r.cloud_mtime,
                r.hash,
                r.local_size.map(|v| v as i64),
                r.local_mtime,
                r.local_inode.map(|v| v as i64),
                r.pin,
                r.state,
                r.problem,
                r.shared,
                r.web_url,
                r.local_hash
            ],
        )?;
        tx.commit()
    }

    /// Moves a record and everything under it to a new path.
    pub fn move_tree(&self, from: &str, to: &str) -> rusqlite::Result<()> {
        self.conn.execute(
            "UPDATE item SET path = ?2 || substr(path, length(?1) + 1)
             WHERE path = ?1 OR (path > ?3 AND path < ?4)",
            params![from, to, format!("{from}/"), format!("{from}0")],
        )?;
        Ok(())
    }

    /// Forgets one item, not what is under it.
    pub fn remove(&self, id: &str) -> rusqlite::Result<()> {
        self.conn
            .execute("DELETE FROM item WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn remove_tree(&self, path: &str) -> rusqlite::Result<()> {
        self.conn.execute(
            "DELETE FROM item WHERE path = ?1 OR (path > ?2 AND path < ?3)",
            params![path, format!("{path}/"), format!("{path}0")],
        )?;
        Ok(())
    }

    pub fn set_pin(&self, path: &str, pin: &str) -> rusqlite::Result<()> {
        self.conn.execute(
            "UPDATE item SET pin = ?2 WHERE path = ?1",
            params![path, pin],
        )?;
        Ok(())
    }

    pub fn set_problem(&self, path: &str, problem: Option<&str>) -> rusqlite::Result<()> {
        self.conn.execute(
            "UPDATE item SET state = ?2, problem = ?3 WHERE path = ?1",
            params![
                path,
                if problem.is_some() { "error" } else { "ok" },
                problem
            ],
        )?;
        Ok(())
    }

    /// The kept values whose key begins with `prefix`: (the rest, value).
    pub fn metas(&self, prefix: &str) -> Vec<(String, String)> {
        let Ok(mut s) = self
            .conn
            .prepare("SELECT key, value FROM meta WHERE substr(key, 1, ?1) = ?2 ORDER BY key")
        else {
            return Vec::new();
        };
        s.query_map(params![prefix.chars().count() as i64, prefix], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
        })
        .map(|rows| rows.flatten())
        .map(|rows| {
            rows.map(|(k, v)| (k[prefix.len()..].to_string(), v))
                .collect()
        })
        .unwrap_or_default()
    }

    pub fn clear_problems(&self) -> rusqlite::Result<()> {
        self.conn.execute(
            "UPDATE item SET state = 'ok', problem = NULL WHERE state = 'error'",
            [],
        )?;
        Ok(())
    }

    pub fn touch_opened(&self, path: &str, at: i64) -> rusqlite::Result<()> {
        self.conn.execute(
            "UPDATE item SET last_opened = ?2 WHERE path = ?1",
            params![path, at],
        )?;
        Ok(())
    }

    /// Files available locally, not pinned, not opened since `before`.
    pub fn unused_local(&self, before: i64) -> Vec<Record> {
        let Ok(mut s) = self.conn.prepare(&format!(
            "SELECT {COLUMNS} FROM item WHERE is_dir = 0 AND pin = 'local'
             AND COALESCE(last_opened, local_mtime, 0) < ?1 ORDER BY size DESC"
        )) else {
            return Vec::new();
        };
        s.query_map(params![before], row_to_record)
            .map(|rows| rows.flatten().collect())
            .unwrap_or_default()
    }

    pub fn problems(&self) -> Vec<Record> {
        let Ok(mut s) = self.conn.prepare(&format!(
            "SELECT {COLUMNS} FROM item WHERE state = 'error' ORDER BY path"
        )) else {
            return Vec::new();
        };
        s.query_map([], row_to_record)
            .map(|rows| rows.flatten().collect())
            .unwrap_or_default()
    }

    pub fn log(&self, at: i64, kind: &str, path: &str, detail: Option<&str>) {
        let _ = self.conn.execute(
            "INSERT INTO activity (at, kind, path, detail) VALUES (?1, ?2, ?3, ?4)",
            params![at, kind, path, detail],
        );
        // Keep the last 500.
        let _ = self.conn.execute(
            "DELETE FROM activity WHERE id <= (SELECT MAX(id) - 500 FROM activity)",
            [],
        );
    }

    pub fn recent(&self, limit: usize) -> Vec<Activity> {
        let Ok(mut s) = self
            .conn
            .prepare("SELECT at, kind, path, detail FROM activity ORDER BY id DESC LIMIT ?1")
        else {
            return Vec::new();
        };
        s.query_map(params![limit as i64], |r| {
            Ok(Activity {
                at: r.get(0)?,
                kind: r.get(1)?,
                path: r.get(2)?,
                detail: r.get(3)?,
            })
        })
        .map(|rows| rows.flatten().collect())
        .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rec(id: &str, path: &str, is_dir: bool) -> Record {
        Record {
            id: id.into(),
            path: path.into(),
            is_dir,
            pin: "local".into(),
            state: "ok".into(),
            ..Record::default()
        }
    }

    #[test]
    fn records_meta_and_moves() {
        let store = Store::open_in_memory().unwrap();
        store.put(&rec("d", "Docs", true)).unwrap();
        store.put(&rec("a", "Docs/a.txt", false)).unwrap();
        store.put(&rec("b", "Docs/sub/b.txt", false)).unwrap();
        assert_eq!(store.by_path("Docs/a.txt").unwrap().id, "a");
        assert_eq!(store.under("Docs").len(), 2);
        store.move_tree("Docs", "Papers").unwrap();
        assert_eq!(store.by_id("b").unwrap().path, "Papers/sub/b.txt");
        assert!(store.by_path("Docs").is_none());
        store.remove_tree("Papers/sub").unwrap();
        assert!(store.by_id("b").is_none());
        store.set_meta("delta", Some("link")).unwrap();
        assert_eq!(store.meta("delta").as_deref(), Some("link"));
        store.set_meta("delta", None).unwrap();
        assert!(store.meta("delta").is_none());
    }

    /// A database as an earlier version left it, with one synced file.
    fn version_1() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(SCHEMA_1).unwrap();
        conn.pragma_update(None, "user_version", 1).unwrap();
        conn.execute_batch(
            "INSERT INTO item (id, path, is_dir, etag, hash, size, local_size, local_mtime, local_inode, pin)
             VALUES ('a', 'Docs/a.txt', 0, 'e1', 'h1', 5, 5, 100, 7, 'pinned');
             INSERT INTO meta VALUES ('delta', 'link');
             INSERT INTO activity (at, kind, path) VALUES (1, 'upload', 'Docs/a.txt');",
        )
        .unwrap();
        conn
    }

    #[test]
    fn an_older_database_keeps_everything() {
        let store = Store::setup(version_1()).unwrap();
        let a = store.by_path("Docs/a.txt").unwrap();
        assert_eq!((a.id.as_str(), a.pin.as_str()), ("a", "pinned"));
        assert_eq!(
            (a.etag.as_deref(), a.hash.as_deref()),
            (Some("e1"), Some("h1"))
        );
        assert_eq!((a.local_size, a.local_inode), (Some(5), Some(7)));
        assert_eq!(store.meta("delta").as_deref(), Some("link"));
        assert_eq!(store.recent(10).len(), 1);
    }

    #[test]
    fn a_failed_or_unknown_upgrade_changes_nothing() {
        let conn = version_1();
        let rows = || conn.query_row("SELECT count(*) FROM item", [], |r| r.get::<_, i64>(0));
        let at = || conn.pragma_query_value(None, "user_version", |r| r.get::<_, i64>(0));
        // The second new step is broken: the first one is undone with it.
        let steps = [
            SCHEMA_1,
            "ALTER TABLE item ADD COLUMN extra TEXT",
            "nonsense",
        ];
        assert!(migrate(&conn, &steps).is_err());
        assert!(conn.prepare("SELECT extra FROM item").is_err());
        assert_eq!((rows().unwrap(), at().unwrap()), (1, 1));
        migrate(&conn, &steps[..2]).unwrap();
        assert!(conn.prepare("SELECT extra FROM item").is_ok());
        // From a newer Steward: refused, not emptied.
        let error = migrate(&conn, &steps[..1]).unwrap_err().to_string();
        assert!(error.contains("newer Steward"), "{error}");
        assert_eq!((rows().unwrap(), at().unwrap()), (1, 2));
    }

    #[test]
    fn problems_activity_and_unused_files() {
        let store = Store::open_in_memory().unwrap();
        let mut a = rec("a", "a.txt", false);
        a.local_mtime = Some(10);
        a.size = 5;
        store.put(&a).unwrap();
        store.set_problem("a.txt", Some("invalid name")).unwrap();
        assert_eq!(store.problems().len(), 1);
        store.set_problem("a.txt", None).unwrap();
        assert!(store.problems().is_empty());
        assert_eq!(store.unused_local(100).len(), 1);
        store.touch_opened("a.txt", 200).unwrap();
        assert!(store.unused_local(100).is_empty());
        store.set_pin("a.txt", "pinned").unwrap();
        assert!(store.unused_local(1000).is_empty(), "pinned files stay");
        store.log(1, "upload", "a.txt", None);
        store.log(2, "download", "b.txt", Some("2 MB"));
        let recent = store.recent(10);
        assert_eq!(recent[0].path, "b.txt");
        assert_eq!(recent.len(), 2);
    }

    #[test]
    fn a_new_item_takes_over_an_old_path() {
        let store = Store::open_in_memory().unwrap();
        store.put(&rec("old", "x.txt", false)).unwrap();
        store.put(&rec("new", "x.txt", false)).unwrap();
        assert_eq!(store.by_path("x.txt").unwrap().id, "new");
        assert!(store.by_id("old").is_none());
    }
}
