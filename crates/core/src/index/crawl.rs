// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Writing the index: full crawls (generation-stamped, so whatever was not
//! seen again is removed) and incremental refreshes of one folder, with the
//! size and count roll-up kept right all the way up.

use std::fs::Metadata;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use rusqlite::params;

use super::{Index, path_text};
use crate::Kind;

/// What to leave out.
#[derive(Debug, Clone, Default)]
pub struct Rules {
    /// Folders never indexed (and everything inside).
    pub exclude: Vec<PathBuf>,
}

impl Rules {
    /// Never worth indexing: the app's own data and logs (the logs change
    /// all the time, and the indexer writing its own would wake it up), the
    /// Trash, every cache
    /// (`~/.cache` is throwaway by definition, and other apps rewrite it all
    /// the time, which kept the indexer busy) and editor extensions, which
    /// update themselves (product owner's decision, 2026-11-26). Free Up
    /// Space measures caches itself and does not need them in the index.
    pub fn for_home(home: &Path) -> Self {
        Self {
            exclude: [
                ".cache",
                ".vscode/extensions",
                ".local/share/steward",
                ".local/state/steward",
                ".local/share/Trash",
            ]
            .iter()
            .map(|p| home.join(p))
            .collect(),
        }
    }

    pub fn excluded(&self, path: &Path) -> bool {
        self.exclude.iter().any(|e| path.starts_with(e))
    }

    /// A fingerprint of the rules: a quick crawl is only safe when they are
    /// the ones the last full crawl used.
    fn fingerprint(&self) -> i64 {
        use std::hash::{Hash, Hasher};
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        let mut exclude = self.exclude.clone();
        exclude.sort();
        exclude.hash(&mut hasher);
        hasher.finish() as i64
    }
}

/// How often a full crawl runs even when quick ones would do: a folder's
/// time does not change when only a file inside it is edited.
const FULL_CRAWL_EVERY: i64 = 7 * 24 * 60 * 60;

/// Asked between folders: false stops the crawl (it can be resumed later).
pub type Control<'a> = &'a dyn Fn() -> bool;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CrawlStats {
    pub entries: u64,
    pub files: u64,
    pub bytes: u64,
    /// False if `Control` stopped it before the end.
    pub finished: bool,
}

/// Rows written between commits.
const BATCH: u32 = 2000;

fn kind_of(name: &str, meta: &Metadata) -> &'static str {
    if meta.file_type().is_symlink() {
        return "link";
    }
    if meta.is_dir() {
        return Kind::Folder.id();
    }
    let (content_type, _) = gio::content_type_guess(Some(name), None);
    Kind::from_content_type(&content_type).id()
}

fn visible(name: &str) -> bool {
    !name.starts_with('.')
}

struct Walk<'a> {
    rules: &'a Rules,
    /// Trust folders whose time is unchanged since the last crawl.
    quick: bool,
    keep_going: Control<'a>,
    generation: i64,
    device: u64,
    pending: u32,
    stats: CrawlStats,
    stopped: bool,
}

impl Index {
    fn next_generation(&self) -> rusqlite::Result<i64> {
        let generation = self.meta("generation") + 1;
        self.set_meta("generation", generation)?;
        Ok(generation)
    }

    fn upsert(
        &self,
        parent: Option<i64>,
        path: &Path,
        meta: &Metadata,
        hidden: bool,
        generation: i64,
    ) -> rusqlite::Result<i64> {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| path_text(path));
        let is_link = meta.file_type().is_symlink();
        let kind = kind_of(&name, meta);
        self.conn
            .prepare_cached(
                "INSERT INTO entry (parent_id, name, path, is_dir, hidden, size, mtime, kind, scanned_at, dev, inode)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
                 ON CONFLICT(path) DO UPDATE SET parent_id = excluded.parent_id,
                     is_dir = excluded.is_dir, hidden = excluded.hidden, size = excluded.size,
                     mtime = excluded.mtime, kind = excluded.kind, scanned_at = excluded.scanned_at,
                     dev = excluded.dev, inode = excluded.inode
                 RETURNING id",
            )?
            .query_row(
                params![
                    parent,
                    name,
                    path_text(path),
                    meta.is_dir() && !is_link,
                    hidden,
                    if is_link { 0 } else { meta.len() as i64 },
                    stored_mtime(meta, is_link),
                    kind,
                    generation,
                    meta.dev() as i64,
                    meta.ino() as i64
                ],
                |r| r.get(0),
            )
    }

    fn commit_if_due(&self, walk: &mut Walk) -> rusqlite::Result<()> {
        walk.pending += 1;
        if walk.pending >= BATCH {
            walk.pending = 0;
            self.conn.execute_batch("COMMIT; BEGIN")?;
        }
        Ok(())
    }

    /// Indexes `path` and everything under it. Returns (bytes, files).
    fn walk(
        &self,
        walk: &mut Walk,
        path: &Path,
        meta: &Metadata,
        parent: Option<i64>,
        parent_hidden: bool,
    ) -> rusqlite::Result<(u64, u64)> {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let hidden = parent_hidden || !visible(&name);
        let unchanged = walk.quick && self.unchanged_dir(path, meta);
        let id = self.upsert(parent, path, meta, hidden, walk.generation)?;
        walk.stats.entries += 1;
        self.commit_if_due(walk)?;
        if meta.file_type().is_symlink() {
            return Ok((0, 0));
        }
        if !meta.is_dir() {
            walk.stats.files += 1;
            walk.stats.bytes += meta.len();
            return Ok((meta.len(), 1));
        }
        if !(walk.keep_going)() {
            walk.stopped = true;
            return Ok((0, 0));
        }
        if unchanged {
            return self.walk_known(walk, id, hidden);
        }
        let (mut bytes, mut files, mut items) = (0u64, 0u64, 0u64);
        if let Ok(entries) = std::fs::read_dir(path) {
            for entry in entries.flatten() {
                if walk.stopped {
                    break;
                }
                let child = entry.path();
                let Ok(child_meta) = child.symlink_metadata() else {
                    continue;
                };
                // Other filesystems (removable drives, network shares) are not
                // indexed from here.
                if walk.rules.excluded(&child) || child_meta.dev() != walk.device {
                    continue;
                }
                let (b, f) = self.walk(walk, &child, &child_meta, Some(id), hidden)?;
                bytes += b;
                files += f;
                if visible(&entry.file_name().to_string_lossy()) {
                    items += 1;
                }
            }
        }
        self.conn.execute(
            "UPDATE entry SET tree_size = ?2, tree_files = ?3, child_count = ?4 WHERE id = ?1",
            params![id, bytes as i64, files as i64, items as i64],
        )?;
        Ok((bytes, files))
    }

    /// Crawls `root` completely. Entries under `root` that were not seen
    /// again are removed, unless `keep_going` stopped the crawl early.
    pub fn crawl(
        &mut self,
        root: &Path,
        rules: &Rules,
        keep_going: Control,
    ) -> rusqlite::Result<CrawlStats> {
        self.crawl_with(root, rules, keep_going, false)
    }

    /// Whether a quick crawl is enough: the index is complete, the rules
    /// are those of the last full crawl, and that crawl is recent.
    pub fn quick_crawl_ok(&self, rules: &Rules) -> bool {
        self.is_complete()
            && self.meta("rules") == rules.fingerprint()
            && crate::plan::now() - self.meta("full_at") < FULL_CRAWL_EVERY
    }

    /// Like [`Index::crawl`]; `quick` trusts folders whose time has not
    /// changed since they were last crawled and only walks into their
    /// subfolders (P11-T07: a start used to stat every file in the home).
    pub fn crawl_with(
        &mut self,
        root: &Path,
        rules: &Rules,
        keep_going: Control,
        quick: bool,
    ) -> rusqlite::Result<CrawlStats> {
        let meta = root
            .symlink_metadata()
            .map_err(|_| rusqlite::Error::InvalidPath(root.to_path_buf()))?;
        let generation = self.next_generation()?;
        let parent = root.parent().and_then(|p| self.id_of(p));
        let mut walk = Walk {
            rules,
            quick,
            keep_going,
            generation,
            device: meta.dev(),
            pending: 0,
            stats: CrawlStats::default(),
            stopped: false,
        };
        self.conn.execute_batch("BEGIN")?;
        let hidden = root
            .components()
            .any(|c| c.as_os_str().to_string_lossy().starts_with('.'));
        let result = self.walk(&mut walk, root, &meta, parent, hidden);
        if result.is_err() {
            let _ = self.conn.execute_batch("ROLLBACK");
            return result.map(|_| walk.stats);
        }
        if walk.stopped {
            // Folders may be half listed: the next crawl must not trust them.
            self.set_meta("complete", 0)?;
        } else {
            self.remove_stale(root, generation)?;
            self.set_meta("complete", 1)?;
            if !quick {
                self.set_meta("rules", rules.fingerprint())?;
                self.set_meta("full_at", crate::plan::now())?;
            }
        }
        self.conn.execute_batch("COMMIT")?;
        walk.stats.finished = !walk.stopped;
        Ok(walk.stats)
    }

    fn remove_stale(&self, root: &Path, generation: i64) -> rusqlite::Result<()> {
        let root = path_text(root);
        self.conn.execute(
            "DELETE FROM entry WHERE scanned_at < ?1 AND (path = ?2 OR (path > ?3 AND path < ?4))",
            params![generation, root, format!("{root}/"), format!("{root}0")],
        )?;
        Ok(())
    }

    fn remove_tree(&self, path: &Path) -> rusqlite::Result<()> {
        let p = path_text(path);
        self.conn.execute(
            "DELETE FROM entry WHERE path = ?1 OR (path > ?2 AND path < ?3)",
            params![p, format!("{p}/"), format!("{p}0")],
        )?;
        Ok(())
    }

    /// The folder at `path` is indexed as a folder with this same time.
    fn unchanged_dir(&self, path: &Path, meta: &Metadata) -> bool {
        if !meta.is_dir() || meta.file_type().is_symlink() {
            return false;
        }
        self.conn
            .prepare_cached("SELECT is_dir, mtime FROM entry WHERE path = ?1")
            .and_then(|mut s| {
                s.query_row(params![path_text(path)], |r| {
                    Ok(r.get::<_, bool>(0)? && r.get::<_, i64>(1)? == meta.mtime())
                })
            })
            .unwrap_or(false)
    }

    /// A folder unchanged since the last crawl: its files are kept as they
    /// are (marked seen), its subfolders are walked. Returns (bytes, files).
    fn walk_known(&self, walk: &mut Walk, id: i64, hidden: bool) -> rusqlite::Result<(u64, u64)> {
        self.conn.execute(
            "UPDATE entry SET scanned_at = ?2 WHERE parent_id = ?1 AND is_dir = 0",
            params![id, walk.generation],
        )?;
        let dirs: Vec<String> = self
            .conn
            .prepare_cached("SELECT path FROM entry WHERE parent_id = ?1 AND is_dir = 1")?
            .query_map(params![id], |r| r.get(0))?
            .flatten()
            .collect();
        for dir in dirs {
            if walk.stopped {
                break;
            }
            let child = PathBuf::from(dir);
            let Ok(child_meta) = child.symlink_metadata() else {
                continue;
            };
            if walk.rules.excluded(&child) || child_meta.dev() != walk.device {
                continue;
            }
            self.walk(walk, &child, &child_meta, Some(id), hidden)?;
        }
        self.roll_up_one(id)?;
        self.conn.query_row(
            "SELECT tree_size, tree_files FROM entry WHERE id = ?1",
            params![id],
            |r| Ok((r.get::<_, i64>(0)? as u64, r.get::<_, i64>(1)? as u64)),
        )
    }

    /// Recomputes a folder's roll-up from its direct children, then its
    /// parent's, and so on to the top.
    fn roll_up(&self, mut id: i64) -> rusqlite::Result<()> {
        loop {
            self.roll_up_one(id)?;
            let parent: Option<i64> = self.conn.query_row(
                "SELECT parent_id FROM entry WHERE id = ?1",
                params![id],
                |r| r.get(0),
            )?;
            match parent {
                Some(p) => id = p,
                None => return Ok(()),
            }
        }
    }

    /// One folder's roll-up from its direct children.
    fn roll_up_one(&self, id: i64) -> rusqlite::Result<()> {
        {
            self.conn.execute(
                "UPDATE entry SET
                    tree_size = (SELECT COALESCE(SUM(CASE WHEN c.is_dir THEN c.tree_size
                                                          WHEN c.kind = 'link' THEN 0 ELSE c.size END), 0)
                                 FROM entry c WHERE c.parent_id = ?1),
                    tree_files = (SELECT COALESCE(SUM(CASE WHEN c.is_dir THEN c.tree_files
                                                           WHEN c.kind = 'link' THEN 0 ELSE 1 END), 0)
                                  FROM entry c WHERE c.parent_id = ?1),
                    child_count = (SELECT COUNT(*) FROM entry c
                                   WHERE c.parent_id = ?1 AND substr(c.name, 1, 1) != '.')
                 WHERE id = ?1",
                params![id],
            )?;
        }
        Ok(())
    }

    /// Brings one folder up to date after a change inside it: new items are
    /// added (new folders crawled completely), gone ones removed, and the
    /// roll-up fixed up to the top. Folders already indexed keep their
    /// contents; their own changes arrive separately.
    pub fn refresh_dir(&mut self, dir: &Path, rules: &Rules) -> rusqlite::Result<()> {
        if rules.excluded(dir) {
            return Ok(());
        }
        let Ok(meta) = dir.symlink_metadata() else {
            return self.remove_path(dir);
        };
        let Some(id) = self.id_of(dir) else {
            // Not indexed yet: the parent (if indexed) picks it up.
            return match dir.parent() {
                Some(parent) if self.id_of(parent).is_some() => self.refresh_dir(parent, rules),
                _ => Ok(()),
            };
        };
        if !meta.is_dir() {
            return dir.parent().map_or(Ok(()), |p| self.refresh_dir(p, rules));
        }
        let generation = self.next_generation()?;
        let hidden: bool =
            self.conn
                .query_row("SELECT hidden FROM entry WHERE id = ?1", params![id], |r| {
                    r.get(0)
                })?;
        let parent: Option<i64> = self.conn.query_row(
            "SELECT parent_id FROM entry WHERE id = ?1",
            params![id],
            |r| r.get(0),
        )?;
        self.conn.execute_batch("BEGIN")?;
        // The folder itself (its time may have changed).
        self.upsert(parent, dir, &meta, hidden, generation)?;
        let keep_going = || true;
        let mut walk = Walk {
            rules,
            quick: false,
            keep_going: &keep_going,
            generation,
            device: meta.dev(),
            pending: 0,
            stats: CrawlStats::default(),
            stopped: false,
        };
        if let Ok(entries) = std::fs::read_dir(dir) {
            for entry in entries.flatten() {
                let child = entry.path();
                let Ok(child_meta) = child.symlink_metadata() else {
                    continue;
                };
                if rules.excluded(&child) || child_meta.dev() != meta.dev() {
                    continue;
                }
                let name = entry.file_name().to_string_lossy().into_owned();
                let child_hidden = hidden || !visible(&name);
                let known_dir: bool = self
                    .conn
                    .query_row(
                        "SELECT is_dir FROM entry WHERE path = ?1",
                        params![path_text(&child)],
                        |r| r.get(0),
                    )
                    .unwrap_or(false);
                if child_meta.is_dir() && !child_meta.file_type().is_symlink() && known_dir {
                    self.upsert(Some(id), &child, &child_meta, child_hidden, generation)?;
                } else {
                    self.walk(&mut walk, &child, &child_meta, Some(id), hidden)?;
                }
            }
        }
        // Children not seen again are gone, with everything under them.
        let gone: Vec<String> = self
            .conn
            .prepare("SELECT path FROM entry WHERE parent_id = ?1 AND scanned_at < ?2")?
            .query_map(params![id, generation], |r| r.get(0))?
            .flatten()
            .collect();
        for path in gone {
            self.remove_tree(Path::new(&path))?;
        }
        self.roll_up(id)?;
        self.conn.execute_batch("COMMIT")
    }

    /// Something at `path` is gone: remove it and everything under it.
    pub fn remove_path(&mut self, path: &Path) -> rusqlite::Result<()> {
        let parent = path.parent().and_then(|p| self.id_of(p));
        self.conn.execute_batch("BEGIN")?;
        self.remove_tree(path)?;
        if let Some(parent) = parent {
            self.roll_up(parent)?;
        }
        self.conn.execute_batch("COMMIT")
    }
}

/// The time kept for an entry. Times are whole seconds, so a folder listed
/// in the same second something was added to it would keep the time it has
/// after the addition, and a quick crawl would trust it and never see the
/// new file (seen with the look Steward writes for Pivot at start-up). Such a
/// folder is kept a second older, so the next crawl lists it again and
/// stores its real time (git does the same for its "racy" files).
fn stored_mtime(meta: &Metadata, is_link: bool) -> i64 {
    let mtime = meta.mtime();
    if !meta.is_dir() || is_link {
        return mtime;
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(i64::MAX);
    if mtime >= now - 1 { mtime - 1 } else { mtime }
}

#[cfg(test)]
mod rules_tests {
    use super::*;

    #[test]
    fn home_rules_skip_caches_and_editor_extensions() {
        let home = Path::new("/h");
        let rules = Rules::for_home(home);
        for skipped in [
            "/h/.cache",
            "/h/.cache/pip/x",
            "/h/.cache/steward/index.db",
            "/h/.vscode/extensions/a/b.js",
            "/h/.local/share/Trash/files/x",
            "/h/.local/state/steward/steward.log",
        ] {
            assert!(rules.excluded(Path::new(skipped)), "{skipped} is skipped");
        }
        for kept in [
            "/h/Documents/a.txt",
            "/h/.vscode/settings.json",
            "/h/.cachet/x",
            "/h/.config/app.conf",
        ] {
            assert!(!rules.excluded(Path::new(kept)), "{kept} is indexed");
        }
    }
}

#[cfg(test)]
mod quick_tests {
    use super::*;
    use std::time::{Duration, SystemTime};

    /// Sets a folder's time to `secs` ago. A test runs within one second, the
    /// precision the index keeps, and a folder changed in the second it is
    /// listed is listed again next time; times in the past stand for a
    /// folder changed earlier, and a smaller `secs` for a later change.
    fn set_time(dir: &Path, secs: u64) {
        let file = std::fs::File::open(dir).unwrap();
        file.set_modified(SystemTime::now() - Duration::from_secs(secs))
            .unwrap();
    }

    #[test]
    fn a_quick_crawl_trusts_unchanged_folders() {
        let root = std::env::temp_dir().join(format!("steward-quick-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("a/deep")).unwrap();
        std::fs::write(root.join("a/one.txt"), "1").unwrap();
        std::fs::write(root.join("a/deep/two.txt"), "22").unwrap();
        for dir in ["", "a", "a/deep"] {
            set_time(&root.join(dir), 100);
        }
        let rules = Rules::default();
        let mut index = Index::open_in_memory().unwrap();
        assert!(!index.quick_crawl_ok(&rules), "no full crawl yet");
        index.crawl(&root, &rules, &|| true).unwrap();
        assert!(
            index.quick_crawl_ok(&rules),
            "after a full crawl with these rules"
        );
        let other = Rules {
            exclude: vec![root.join("a")],
        };
        assert!(
            !index.quick_crawl_ok(&other),
            "different rules need a full crawl"
        );

        // A new file and a removed one change their folders' times: found.
        std::fs::write(root.join("a/deep/three.txt"), "333").unwrap();
        std::fs::remove_file(root.join("a/one.txt")).unwrap();
        set_time(&root.join("a/deep"), 50);
        set_time(&root.join("a"), 50);
        // An edit inside an unchanged folder does not change the folder's time.
        std::fs::write(root.join("a/deep/two.txt"), "2222222").unwrap();
        set_time(&root.join("a/deep"), 50);
        let stats = index.crawl_with(&root, &rules, &|| true, true).unwrap();
        assert!(stats.finished);
        assert!(
            index.id_of(&root.join("a/deep/three.txt")).is_some(),
            "new file indexed"
        );
        assert!(
            index.id_of(&root.join("a/one.txt")).is_none(),
            "removed file gone"
        );
        assert!(index.is_complete());

        // An edit in a folder whose time is unchanged waits for a full crawl.
        std::fs::write(root.join("a/deep/three.txt"), "3333333333").unwrap();
        let file_count = |index: &Index| {
            index
                .conn
                .query_row(
                    "SELECT size FROM entry WHERE path = ?1",
                    params![path_text(&root.join("a/deep/three.txt"))],
                    |r| r.get::<_, i64>(0),
                )
                .unwrap()
        };
        index.crawl_with(&root, &rules, &|| true, true).unwrap();
        assert_eq!(file_count(&index), 3, "quick: the old size is kept");
        index.crawl(&root, &rules, &|| true).unwrap();
        assert_eq!(file_count(&index), 10, "full: the new size");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_file_added_in_the_second_its_folder_was_listed_is_found() {
        let root = std::env::temp_dir().join(format!("steward-racy-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("config")).unwrap();
        let rules = Rules::default();
        let mut index = Index::open_in_memory().unwrap();
        index.crawl(&root, &rules, &|| true).unwrap();
        // A file lands in the same second: the folder's time does not move.
        let folder = root.join("config");
        let listed = std::fs::metadata(&folder).unwrap().modified().unwrap();
        std::fs::write(folder.join("appearance.json"), "{}").unwrap();
        std::fs::File::open(&folder)
            .unwrap()
            .set_modified(listed)
            .unwrap();
        index.crawl_with(&root, &rules, &|| true, true).unwrap();
        assert!(
            index.id_of(&folder.join("appearance.json")).is_some(),
            "the quick crawl lists the folder again and finds the file"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_stopped_crawl_makes_the_next_one_full() {
        let root = std::env::temp_dir().join(format!("steward-stop-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("x")).unwrap();
        let rules = Rules::default();
        let mut index = Index::open_in_memory().unwrap();
        index.crawl(&root, &rules, &|| true).unwrap();
        index.crawl_with(&root, &rules, &|| false, true).unwrap();
        assert!(
            !index.quick_crawl_ok(&rules),
            "half-listed folders are not trusted"
        );
        let _ = std::fs::remove_dir_all(&root);
    }
}
