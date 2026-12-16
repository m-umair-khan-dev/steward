// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! `app.db`: the user's own data (DESIGN.md §7.1). Phase 1 keeps the sidebar
//! layout and per-folder view choices here. Migrations run on open.

use std::path::{Path, PathBuf};

use rusqlite::{Connection, OptionalExtension, params};

/// Schema changes, in order. Never edit a released migration; add a new one.
const MIGRATIONS: &[&str] = &[
    // 1: sidebar layout and per-folder view memory.
    "CREATE TABLE sidebar_entry (
        key TEXT PRIMARY KEY,
        position INTEGER,
        hidden INTEGER NOT NULL DEFAULT 0
     );
     CREATE TABLE folder_view (
        uri TEXT PRIMARY KEY,
        view TEXT,
        sort TEXT,
        descending INTEGER,
        group_by TEXT,
        updated_at INTEGER NOT NULL
     );",
    // 2: the undo journal (DESIGN.md §7.1). One batch per user action.
    // `undoable` is cleared when the Trash is emptied under a batch.
    "CREATE TABLE op_batch (
        id INTEGER PRIMARY KEY,
        kind TEXT NOT NULL,
        summary TEXT NOT NULL,
        created_at INTEGER NOT NULL,
        state TEXT NOT NULL CHECK (state IN ('running','done','undone','partial')),
        undoable INTEGER NOT NULL DEFAULT 1
     );
     CREATE TABLE op_step (
        id INTEGER PRIMARY KEY,
        batch_id INTEGER NOT NULL REFERENCES op_batch(id) ON DELETE CASCADE,
        seq INTEGER NOT NULL,
        action TEXT NOT NULL,
        src_uri TEXT,
        dst_uri TEXT,
        trash_uri TEXT,
        state TEXT NOT NULL CHECK (state IN ('pending','done','failed','undone')),
        error TEXT
     );
     CREATE INDEX op_step_batch ON op_step (batch_id, seq);",
    // 3: workspaces (DESIGN.md §7.1, P4-T08). Items keep their path plus
    // filesystem and inode, so they can be found again after a rename.
    "CREATE TABLE workspace (
        id INTEGER PRIMARY KEY,
        name TEXT NOT NULL,
        description TEXT NOT NULL DEFAULT '',
        color TEXT NOT NULL DEFAULT 'folders',
        position INTEGER NOT NULL,
        created_at INTEGER NOT NULL
     );
     CREATE TABLE workspace_item (
        id INTEGER PRIMARY KEY,
        workspace_id INTEGER NOT NULL REFERENCES workspace(id) ON DELETE CASCADE,
        path TEXT NOT NULL,
        dev INTEGER NOT NULL,
        inode INTEGER NOT NULL,
        volume_label TEXT,
        mount_point TEXT,
        is_dir INTEGER NOT NULL,
        position INTEGER NOT NULL,
        added_at INTEGER NOT NULL
     );",
    // 4: folder symbols and colours where extended attributes are not
    // available (P4-T10). Keyed by filesystem and inode: survives renames.
    "CREATE TABLE folder_style (
        dev INTEGER NOT NULL,
        inode INTEGER NOT NULL,
        path TEXT NOT NULL,
        symbol TEXT,
        color TEXT,
        PRIMARY KEY (dev, inode)
     );",
    // 5: bookmarks (P7-T08), with collections and tags.
    "CREATE TABLE collection (
        id INTEGER PRIMARY KEY,
        name TEXT NOT NULL UNIQUE,
        position INTEGER NOT NULL
     );
     CREATE TABLE bookmark (
        id INTEGER PRIMARY KEY,
        url TEXT NOT NULL UNIQUE,
        title TEXT,
        site TEXT,
        kind TEXT NOT NULL DEFAULT 'other'
            CHECK (kind IN ('article','video','image','file','other')),
        image_path TEXT,
        favourite INTEGER NOT NULL DEFAULT 0,
        collection_id INTEGER REFERENCES collection(id) ON DELETE SET NULL,
        created_at INTEGER NOT NULL,
        fetched INTEGER NOT NULL DEFAULT 0
     );
     CREATE TABLE bookmark_tag (
        bookmark_id INTEGER NOT NULL REFERENCES bookmark(id) ON DELETE CASCADE,
        tag TEXT NOT NULL,
        PRIMARY KEY (bookmark_id, tag)
     );",
    // 6: the Shelf (P8-T01): pinned folders and Holding.
    "CREATE TABLE shelf_pin (
        id INTEGER PRIMARY KEY,
        path TEXT NOT NULL,
        position INTEGER NOT NULL
     );
     CREATE TABLE shelf_held (
        id INTEGER PRIMARY KEY,
        path TEXT NOT NULL UNIQUE,
        added_at INTEGER NOT NULL
     );
     CREATE TABLE shelf_meta (key TEXT PRIMARY KEY, value INTEGER);",
    // 7: permission changes in the journal (P11-T37: the mode before and
    // after, for Undo and Redo) and starred items (P11-T40).
    "ALTER TABLE op_step ADD COLUMN mode_before INTEGER;
     ALTER TABLE op_step ADD COLUMN mode_after INTEGER;
     CREATE TABLE starred (
        path TEXT PRIMARY KEY,
        added_at INTEGER NOT NULL
     );",
    // 8: colour tags (P11-T49), several to an item; `parent` finds a
    // folder's tags in one query.
    "CREATE TABLE tag (
        path TEXT NOT NULL,
        parent TEXT NOT NULL,
        colour TEXT NOT NULL,
        added_at INTEGER NOT NULL,
        PRIMARY KEY (path, colour)
     );
     CREATE INDEX tag_parent ON tag (parent);",
];

/// How one folder was last shown. `None` fields fall back to the defaults.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FolderView {
    pub view: Option<String>,
    pub sort: Option<String>,
    pub descending: Option<bool>,
    pub group_by: Option<String>,
}

/// A stored sidebar choice for one entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SidebarChoice {
    pub key: String,
    pub position: Option<i64>,
    pub hidden: bool,
}

pub struct Store {
    conn: Connection,
}

/// How long opening the store waits for another process's lock.
const BUSY_WAIT: std::time::Duration = std::time::Duration::from_secs(10);

/// Switches the file to WAL. When two processes open a new file at the same
/// moment, the switch can fail at once with "database is locked": SQLite does
/// not run the busy handler for the lock it needs, so busy_timeout does not
/// help. Try again until the other one is done, for as long as BUSY_WAIT.
fn set_wal(conn: &Connection) -> rusqlite::Result<()> {
    let deadline = std::time::Instant::now() + BUSY_WAIT;
    loop {
        match conn.pragma_update(None, "journal_mode", "WAL") {
            Err(rusqlite::Error::SqliteFailure(e, _))
                if e.code == rusqlite::ErrorCode::DatabaseBusy
                    && std::time::Instant::now() < deadline =>
            {
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            result => return result,
        }
    }
}

impl Store {
    /// The default location: `$XDG_DATA_HOME/steward/app.db`.
    pub fn default_path() -> PathBuf {
        glib::user_data_dir().join("steward").join("app.db")
    }

    pub fn open(path: &Path) -> rusqlite::Result<Self> {
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir); // E2-13 allow: app.db folder, not user files
        }
        let conn = Connection::open(path)?;
        // Two processes can open app.db at once (the app started by
        // Activities search, then by the user): wait for the other's lock
        // instead of failing.
        conn.busy_timeout(BUSY_WAIT)?;
        set_wal(&conn)?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        let mut store = Self { conn };
        store.migrate()?;
        Ok(store)
    }

    pub fn open_in_memory() -> rusqlite::Result<Self> {
        let mut store = Self {
            conn: Connection::open_in_memory()?,
        };
        store.migrate()?;
        Ok(store)
    }

    pub(crate) fn conn(&self) -> &Connection {
        &self.conn
    }

    pub(crate) fn conn_mut(&mut self) -> &mut Connection {
        &mut self.conn
    }

    pub fn schema_version(&self) -> rusqlite::Result<i64> {
        self.conn
            .pragma_query_value(None, "user_version", |row| row.get(0))
    }

    /// Applies the missing migrations, one per transaction. The version is
    /// read inside a write-locked transaction, so a second process that
    /// opens the same file at the same moment waits and then skips what the
    /// first one already did.
    fn migrate(&mut self) -> rusqlite::Result<()> {
        loop {
            let tx = self
                .conn
                .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
            let current: i64 = tx.pragma_query_value(None, "user_version", |row| row.get(0))?;
            let Some(sql) = MIGRATIONS.get(current as usize) else {
                return Ok(());
            };
            tx.execute_batch(sql)?;
            tx.pragma_update(None, "user_version", current + 1)?;
            tx.commit()?;
        }
    }

    // --- sidebar -------------------------------------------------------------

    pub fn sidebar_choices(&self) -> rusqlite::Result<Vec<SidebarChoice>> {
        let mut stmt = self
            .conn
            .prepare("SELECT key, position, hidden FROM sidebar_entry")?;
        let rows = stmt.query_map([], |row| {
            Ok(SidebarChoice {
                key: row.get(0)?,
                position: row.get(1)?,
                hidden: row.get(2)?,
            })
        })?;
        rows.collect()
    }

    pub fn set_sidebar_hidden(&self, key: &str, hidden: bool) -> rusqlite::Result<()> {
        self.conn.execute(
            "INSERT INTO sidebar_entry (key, hidden) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET hidden = excluded.hidden",
            params![key, hidden],
        )?;
        Ok(())
    }

    /// Stores the order of the given keys (position = index).
    pub fn set_sidebar_order(&mut self, keys: &[String]) -> rusqlite::Result<()> {
        let tx = self.conn.transaction()?;
        for (position, key) in keys.iter().enumerate() {
            tx.execute(
                "INSERT INTO sidebar_entry (key, position) VALUES (?1, ?2)
                 ON CONFLICT(key) DO UPDATE SET position = excluded.position",
                params![key, position as i64],
            )?;
        }
        tx.commit()
    }

    pub fn reset_sidebar(&self) -> rusqlite::Result<()> {
        self.conn.execute("DELETE FROM sidebar_entry", [])?;
        Ok(())
    }

    // --- per-folder view memory ------------------------------------------------

    pub fn folder_view(&self, uri: &str) -> rusqlite::Result<Option<FolderView>> {
        self.conn
            .query_row(
                "SELECT view, sort, descending, group_by FROM folder_view WHERE uri = ?1",
                params![uri],
                |row| {
                    Ok(FolderView {
                        view: row.get(0)?,
                        sort: row.get(1)?,
                        descending: row.get(2)?,
                        group_by: row.get(3)?,
                    })
                },
            )
            .optional()
    }

    pub fn set_folder_view(&self, uri: &str, view: &FolderView, now: i64) -> rusqlite::Result<()> {
        self.conn.execute(
            "INSERT INTO folder_view (uri, view, sort, descending, group_by, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(uri) DO UPDATE SET view = excluded.view, sort = excluded.sort,
               descending = excluded.descending, group_by = excluded.group_by,
               updated_at = excluded.updated_at",
            params![
                uri,
                view.view,
                view.sort,
                view.descending,
                view.group_by,
                now
            ],
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrations_set_the_schema_version() {
        let store = Store::open_in_memory().unwrap();
        assert_eq!(store.schema_version().unwrap(), MIGRATIONS.len() as i64);
    }

    #[test]
    fn reopening_does_not_rerun_migrations() {
        let path = std::env::temp_dir().join(format!("steward-store-{}.db", std::process::id()));
        let _ = std::fs::remove_file(&path);
        {
            let store = Store::open(&path).unwrap();
            store.set_sidebar_hidden("place:music", true).unwrap();
        }
        let store = Store::open(&path).unwrap();
        assert!(store.sidebar_choices().unwrap()[0].hidden);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn sidebar_hide_order_and_reset() {
        let mut store = Store::open_in_memory().unwrap();
        store.set_sidebar_hidden("place:music", true).unwrap();
        store
            .set_sidebar_order(&["place:home".into(), "place:music".into()])
            .unwrap();
        let mut choices = store.sidebar_choices().unwrap();
        choices.sort_by(|a, b| a.key.cmp(&b.key));
        assert_eq!(
            choices[0],
            SidebarChoice {
                key: "place:home".into(),
                position: Some(0),
                hidden: false
            }
        );
        assert_eq!(
            choices[1],
            SidebarChoice {
                key: "place:music".into(),
                position: Some(1),
                hidden: true
            }
        );
        store.reset_sidebar().unwrap();
        assert!(store.sidebar_choices().unwrap().is_empty());
    }

    #[test]
    fn folder_view_round_trip() {
        let store = Store::open_in_memory().unwrap();
        assert_eq!(store.folder_view("file:///x").unwrap(), None);
        let view = FolderView {
            view: Some("list".into()),
            sort: Some("size".into()),
            descending: Some(true),
            group_by: Some("kind".into()),
        };
        store.set_folder_view("file:///x", &view, 1).unwrap();
        assert_eq!(store.folder_view("file:///x").unwrap(), Some(view));
    }

    #[test]
    fn two_processes_can_open_a_new_store_at_once() {
        let path =
            std::env::temp_dir().join(format!("steward-store-race-{}.db", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let threads: Vec<_> = (0..4)
            .map(|_| {
                let path = path.clone();
                std::thread::spawn(move || Store::open(&path).map(|s| s.schema_version().unwrap()))
            })
            .collect();
        for thread in threads {
            let version = thread.join().unwrap().expect("each opener succeeds");
            assert_eq!(version, MIGRATIONS.len() as i64);
        }
        for suffix in ["", "-wal", "-shm"] {
            let _ = std::fs::remove_file(format!("{}{suffix}", path.display()));
        }
    }
}
