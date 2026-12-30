// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Meaning vectors in the index (P13-T05, ADR 0025): one int8 vector per
//! entry, with the model it came from. A vector goes when its entry goes,
//! and when the entry's text is read again (it then says something new).
//! Vectors from another model are ignored and redone.

use std::path::PathBuf;

use rusqlite::params;

use super::Index;
use super::query::{COLUMNS, Hit, hit};

pub(crate) const TABLES: &str = "
CREATE TABLE IF NOT EXISTS meaning (
    entry_id INTEGER PRIMARY KEY,
    model TEXT NOT NULL,
    vec BLOB NOT NULL
);
CREATE TRIGGER IF NOT EXISTS entry_meaning_ad AFTER DELETE ON entry BEGIN
    DELETE FROM meaning WHERE entry_id = old.id;
END;
CREATE TRIGGER IF NOT EXISTS content_meaning_ai AFTER INSERT ON content_state BEGIN
    DELETE FROM meaning WHERE entry_id = new.entry_id;
END;
CREATE TRIGGER IF NOT EXISTS content_meaning_au AFTER UPDATE ON content_state BEGIN
    DELETE FROM meaning WHERE entry_id = new.entry_id;
END;
-- Entries the model leaves out (P14-T90): installed software, code, build
-- output and the person's own list. Search by name still finds them.
CREATE TABLE IF NOT EXISTS meaning_skip (entry_id INTEGER PRIMARY KEY);
CREATE TRIGGER IF NOT EXISTS entry_meaning_skip_ad AFTER DELETE ON entry BEGIN
    DELETE FROM meaning_skip WHERE entry_id = old.id;
END;
";

/// Files that mark the folder they are in as installed software or build
/// output: a conda installation or environment, a Python virtual
/// environment, and any cache folder that says so (Rust's `target`, many
/// build tools; https://bford.info/cachedir/).
pub const SOFTWARE_MARKERS: [&str; 3] = ["conda-meta", "pyvenv.cfg", "CACHEDIR.TAG"];

/// Folders, wherever they are, that hold other people's code.
const SOFTWARE_FOLDERS: [&str; 4] = [
    "site-packages",
    "dist-packages",
    "node_modules",
    "__pycache__",
];

/// Cache folders, wherever they are (compared ignoring case): programs
/// rebuild them, and nobody searches them by meaning. Hidden ones, such as
/// `~/.cache`, are never read anyway.
const CACHE_FOLDERS: [&str; 9] = [
    "cache",
    "caches",
    "cacheddata",
    "cachestorage",
    "code cache",
    "gpucache",
    "shadercache",
    "grshadercache",
    "dawncache",
];

/// The system's own folders, when the index covers them (Preferences can
/// add `/` to the indexed folders). Never applied inside the home.
const SYSTEM_FOLDERS: [&str; 18] = [
    "/usr",
    "/opt",
    "/var",
    "/etc",
    "/snap",
    "/boot",
    "/proc",
    "/sys",
    "/dev",
    "/run",
    "/tmp",
    "/bin",
    "/sbin",
    "/lib",
    "/lib32",
    "/lib64",
    "/libx32",
    "/lost+found",
];

/// Folders in the home that programs fill with their own software, and
/// virtual machines' folders: disk images and logs written all day, which
/// would keep the model loaded for files nobody searches by meaning.
const HOME_SOFTWARE: [&str; 5] = ["snap", "go/pkg", "Android/Sdk", "VirtualBox VMs", "vmware"];

/// Compiled files and package metadata: their names say nothing a person
/// would search for by meaning.
const COMPILED: [&str; 13] = [
    "so", "a", "o", "pyc", "pyo", "pyd", "dll", "dylib", "class", "rlib", "rmeta", "whl", "egg",
];

/// What search by meaning reads (P14-T90). The model is for the person's
/// own files: in a home with a Python distribution most of the index is
/// software (measured: 193,000 of 205,000 entries on the test laptop), which
/// takes days to read and fills memory with vectors nobody searches. Search
/// by name still finds everything left out here.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MeaningScope {
    /// The home folder: the system's folders are only left out outside it.
    pub home: String,
    /// Folders the person left out of search by meaning
    /// (`smart-search-exclude`).
    pub leave_out: Vec<PathBuf>,
    /// Folders found to be installed software, by [`SOFTWARE_MARKERS`], and
    /// the home's software folders.
    pub software: Vec<String>,
}

fn under(path: &str, root: &str) -> bool {
    path.strip_prefix(root)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

impl MeaningScope {
    /// The scope for a home, with its software folders (`~/snap`, ...).
    /// The caller adds the person's list and the software found in the index.
    pub fn for_home(home: &std::path::Path) -> MeaningScope {
        MeaningScope {
            home: super::path_text(home),
            ..MeaningScope::default()
        }
    }

    /// Whether the model leaves this entry out.
    pub fn leaves_out(&self, path: &str, name: &str, kind: &str) -> bool {
        if kind == crate::kind::Kind::Code.id() {
            return true;
        }
        let in_home = !self.home.is_empty() && under(path, &self.home);
        if !in_home && SYSTEM_FOLDERS.iter().any(|root| under(path, root)) {
            return true;
        }
        if in_home
            && HOME_SOFTWARE
                .iter()
                .any(|f| under(path, &format!("{}/{f}", self.home)))
        {
            return true;
        }
        if self.software.iter().any(|root| under(path, root)) {
            return true;
        }
        if self
            .leave_out
            .iter()
            .any(|root| under(path, &super::path_text(root)))
        {
            return true;
        }
        if path.split('/').any(|part| {
            SOFTWARE_FOLDERS.contains(&part)
                || part.ends_with(".dist-info")
                || part.ends_with(".egg-info")
                || CACHE_FOLDERS.contains(&part.to_lowercase().as_str())
        }) {
            return true;
        }
        // "module.cpython-312.pyc", "libfoo.so", and "libfoo.so.1.2".
        if let Some((_, extension)) = name.rsplit_once('.')
            && COMPILED.contains(&extension.to_ascii_lowercase().as_str())
        {
            return true;
        }
        name.split_once(".so.").is_some_and(|(_, version)| {
            !version.is_empty() && version.chars().all(|c| c.is_ascii_digit() || c == '.')
        })
    }
}

/// An entry waiting for its vector, with the text to embed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Waiting {
    pub id: i64,
    pub text: String,
    /// Where it is and what it is, for [`MeaningScope::leaves_out`].
    pub path: String,
    pub kind: String,
    pub name: String,
}

/// Characters of a file's text that go into its vector (stronger tiers).
const TEXT_CHARS: usize = 400;

impl Index {
    /// Up to `limit` visible entries with no vector from `model`. The text
    /// is the folder it sits in and its name, so "Goa 2026/IMG_0412.jpg"
    /// carries the trip; with `with_text`, the start of what Search inside
    /// files read follows.
    pub fn meaning_waiting(&self, model: &str, with_text: bool, limit: usize) -> Vec<Waiting> {
        let Ok(mut statement) = self.conn.prepare_cached(
            "SELECT e.id, e.name, COALESCE(p.name, ''),
                    CASE WHEN ?3 THEN COALESCE(substr(c.body, 1, ?4), '') ELSE '' END,
                    e.path, e.kind
             FROM entry e
             LEFT JOIN entry p ON p.id = e.parent_id
             LEFT JOIN content_fts c ON c.rowid = e.id
             LEFT JOIN meaning m ON m.entry_id = e.id AND m.model = ?1
             WHERE m.entry_id IS NULL AND e.hidden = 0 AND e.kind != 'link'
               AND NOT EXISTS (SELECT 1 FROM meaning_skip s WHERE s.entry_id = e.id)
             LIMIT ?2",
        ) else {
            return Vec::new();
        };
        let rows = statement.query_map(
            params![model, limit as i64, with_text, TEXT_CHARS as i64],
            |r| {
                let (id, name, parent, body): (i64, String, String, String) =
                    (r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?);
                let (path, kind): (String, String) = (r.get(4)?, r.get(5)?);
                let mut text = if parent.is_empty() {
                    name.clone()
                } else {
                    format!("{parent} / {name}")
                };
                let body = body.split_whitespace().collect::<Vec<_>>().join(" ");
                if !body.is_empty() {
                    text.push_str(" — ");
                    text.push_str(&body);
                }
                Ok(Waiting {
                    id,
                    text,
                    path,
                    kind,
                    name,
                })
            },
        );
        rows.map(|r| r.flatten().collect()).unwrap_or_default()
    }

    /// (with a vector from `model`, entries the model reads in all).
    pub fn meaning_counts(&self, model: &str) -> (u64, u64) {
        self.conn
            .query_row(
                "SELECT (SELECT COUNT(*) FROM meaning WHERE model = ?1),
                        (SELECT COUNT(*) FROM entry e WHERE e.hidden = 0 AND e.kind != 'link'
                           AND NOT EXISTS (SELECT 1 FROM meaning_skip s WHERE s.entry_id = e.id))",
                params![model],
                |r| Ok((r.get::<_, i64>(0)? as u64, r.get::<_, i64>(1)? as u64)),
            )
            .unwrap_or((0, 0))
    }

    pub fn meaning_store(
        &mut self,
        model: &str,
        vectors: &[(i64, Vec<i8>)],
    ) -> rusqlite::Result<()> {
        let tx = self.conn.transaction()?;
        {
            let mut insert = tx.prepare_cached(
                "INSERT INTO meaning (entry_id, model, vec) VALUES (?1, ?2, ?3)
                 ON CONFLICT(entry_id) DO UPDATE SET model = excluded.model, vec = excluded.vec",
            )?;
            for (id, v) in vectors {
                let bytes: Vec<u8> = v.iter().map(|x| *x as u8).collect();
                insert.execute(params![id, model, bytes])?;
            }
        }
        tx.commit()
    }

    /// Every vector from `model`, for the search in memory.
    pub fn meaning_all(&self, model: &str) -> Vec<(i64, Vec<i8>)> {
        let Ok(mut statement) = self
            .conn
            .prepare("SELECT entry_id, vec FROM meaning WHERE model = ?1")
        else {
            return Vec::new();
        };
        let rows = statement.query_map(params![model], |r| {
            let bytes: Vec<u8> = r.get(1)?;
            Ok((
                r.get::<_, i64>(0)?,
                bytes.into_iter().map(|b| b as i8).collect(),
            ))
        });
        rows.map(|r| r.flatten().collect()).unwrap_or_default()
    }

    /// Folders that hold one of [`SOFTWARE_MARKERS`], shortest first.
    pub fn meaning_software(&self) -> Vec<String> {
        let Ok(mut statement) = self.conn.prepare_cached(
            "SELECT DISTINCT p.path FROM entry e JOIN entry p ON p.id = e.parent_id
             WHERE e.name COLLATE NOCASE IN (?1, ?2, ?3) ORDER BY length(p.path), p.path",
        ) else {
            return Vec::new();
        };
        let rows = statement.query_map(
            params![
                SOFTWARE_MARKERS[0],
                SOFTWARE_MARKERS[1],
                SOFTWARE_MARKERS[2]
            ],
            |r| r.get::<_, String>(0),
        );
        rows.map(|r| r.flatten().collect()).unwrap_or_default()
    }

    /// Marks every entry that `scope` leaves out, and drops any vector they
    /// have. Returns (entries left out, vectors dropped). Run when the
    /// person's list changes and at start; entries that come in later are
    /// checked as the model reaches them ([`Index::meaning_skip`]) and
    /// software found later with [`Index::meaning_scope_under`].
    /// After [`Index::meaning_scope_reset`].
    pub fn meaning_apply_scope(
        &mut self,
        scope: &MeaningScope,
    ) -> rusqlite::Result<(usize, usize)> {
        let tx = self.conn.transaction()?;
        let (mut left_out, mut dropped) = (0, 0);
        {
            let mut read = tx.prepare(
                "SELECT id, path, name, kind FROM entry WHERE hidden = 0 AND kind != 'link'",
            )?;
            let mut skip =
                tx.prepare_cached("INSERT OR IGNORE INTO meaning_skip (entry_id) VALUES (?1)")?;
            let mut forget = tx.prepare_cached("DELETE FROM meaning WHERE entry_id = ?1")?;
            let mut rows = read.query([])?;
            while let Some(row) = rows.next()? {
                let id: i64 = row.get(0)?;
                let (path, name, kind): (String, String, String) =
                    (row.get(1)?, row.get(2)?, row.get(3)?);
                if scope.leaves_out(&path, &name, &kind) {
                    skip.execute(params![id])?;
                    dropped += forget.execute(params![id])?;
                    left_out += 1;
                }
            }
        }
        tx.commit()?;
        Ok((left_out, dropped))
    }

    /// These entries are left out from now on; any vector they have goes.
    pub fn meaning_skip(&mut self, ids: &[i64]) -> rusqlite::Result<usize> {
        let tx = self.conn.transaction()?;
        let mut dropped = 0;
        {
            let mut skip =
                tx.prepare_cached("INSERT OR IGNORE INTO meaning_skip (entry_id) VALUES (?1)")?;
            let mut forget = tx.prepare_cached("DELETE FROM meaning WHERE entry_id = ?1")?;
            for id in ids {
                skip.execute(params![id])?;
                dropped += forget.execute(params![id])?;
            }
        }
        tx.commit()?;
        Ok(dropped)
    }

    /// Software folders appeared (`added`) or went (`removed`) since the
    /// last turn. Everything under an added one is left out, with its
    /// vectors; under a removed one, entries are checked again as the model
    /// reaches them. Only those folders are read, through the path index.
    /// Returns the vectors dropped.
    pub fn meaning_scope_under(
        &mut self,
        added: &[String],
        removed: &[String],
    ) -> rusqlite::Result<usize> {
        // Under `root`: the folder and every path that starts "root/". '0'
        // sorts right after '/', so the range is exactly that.
        const UNDER: &str = "(path = ?1 OR (path > ?1 || '/' AND path < ?1 || '0'))";
        let tx = self.conn.transaction()?;
        let mut dropped = 0;
        for root in added {
            tx.execute(
                &format!(
                    "INSERT OR IGNORE INTO meaning_skip (entry_id)
                     SELECT id FROM entry WHERE {UNDER} AND hidden = 0 AND kind != 'link'"
                ),
                params![root],
            )?;
            dropped += tx.execute(
                &format!(
                    "DELETE FROM meaning WHERE entry_id IN (SELECT id FROM entry WHERE {UNDER})"
                ),
                params![root],
            )?;
        }
        for root in removed {
            tx.execute(
                &format!("DELETE FROM meaning_skip WHERE entry_id IN (SELECT id FROM entry WHERE {UNDER})"),
                params![root],
            )?;
        }
        tx.commit()?;
        Ok(dropped)
    }

    /// The scope changed: every entry is looked at again.
    pub fn meaning_scope_reset(&mut self) -> rusqlite::Result<()> {
        self.conn
            .execute("DELETE FROM meaning_skip", [])
            .map(|_| ())
    }

    /// Turning the feature off: every vector goes.
    pub fn meaning_clear(&mut self) -> rusqlite::Result<()> {
        self.conn.execute("DELETE FROM meaning", []).map(|_| ())
    }

    /// The entries with these ids, in the same order (gone ones skipped).
    pub fn hits_by_id(&self, ids: &[i64]) -> Vec<Hit> {
        let Ok(mut statement) = self
            .conn
            .prepare_cached(&format!("SELECT {COLUMNS} FROM entry e WHERE e.id = ?1"))
        else {
            return Vec::new();
        };
        ids.iter()
            .filter_map(|id| statement.query_row(params![id], hit).ok())
            .collect()
    }

    /// The entries at these paths, in the same order (gone ones skipped).
    pub fn hits_by_path(&self, paths: &[PathBuf]) -> Vec<Hit> {
        let Ok(mut statement) = self
            .conn
            .prepare_cached(&format!("SELECT {COLUMNS} FROM entry e WHERE e.path = ?1"))
        else {
            return Vec::new();
        };
        paths
            .iter()
            .filter_map(|p| statement.query_row(params![super::path_text(p)], hit).ok())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vectors_wait_are_stored_and_go_with_their_entry() {
        let mut index = Index::open_in_memory().unwrap();
        let dir = std::env::temp_dir().join(format!("steward-vectors-{}", std::process::id()));
        let trip = dir.join("Goa 2026");
        std::fs::create_dir_all(&trip).unwrap();
        std::fs::write(trip.join("IMG_0412.jpg"), b"x").unwrap();
        index
            .crawl(&dir, &crate::index::Rules::default(), &|| true)
            .unwrap();

        let waiting = index.meaning_waiting("m1", false, 100);
        let photo = waiting
            .iter()
            .find(|w| w.text.ends_with("IMG_0412.jpg"))
            .expect("the photo waits");
        assert_eq!(
            photo.text, "Goa 2026 / IMG_0412.jpg",
            "the folder gives the photo its trip"
        );

        index
            .meaning_store("m1", &[(photo.id, vec![1, -2, 3])])
            .unwrap();
        assert!(
            !index
                .meaning_waiting("m1", false, 100)
                .iter()
                .any(|w| w.id == photo.id)
        );
        assert!(
            index
                .meaning_waiting("m2", false, 100)
                .iter()
                .any(|w| w.id == photo.id),
            "another model starts again"
        );
        assert_eq!(index.meaning_all("m1"), vec![(photo.id, vec![1, -2, 3])]);
        assert_eq!(index.hits_by_id(&[photo.id])[0].name, "IMG_0412.jpg");

        std::fs::remove_file(trip.join("IMG_0412.jpg")).unwrap();
        index
            .crawl(&dir, &crate::index::Rules::default(), &|| true)
            .unwrap();
        assert!(
            index.meaning_all("m1").is_empty(),
            "the vector went with its file"
        );

        index.meaning_store("m1", &[(1, vec![0])]).unwrap();
        index.meaning_clear().unwrap();
        assert!(index.meaning_all("m1").is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn touch(path: &std::path::Path) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, b"x").unwrap();
    }

    #[test]
    fn the_model_reads_the_persons_files_not_software() {
        let mut index = Index::open_in_memory().unwrap();
        let dir = std::env::temp_dir().join(format!("steward-scope-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let own = [
            "Documents/Income statement 2025.pdf",
            "Pictures/Goa 2026/IMG_0412.jpg",
            "Archive/old.so-called notes.txt",
            "Projects/site/notes.txt",
        ];
        let software = [
            // A conda installation, found by its conda-meta folder.
            "miniconda3/conda-meta/history",
            "miniconda3/pkgs/numpy/info/about.json",
            "miniconda3/envs/ml/share/doc/README.txt",
            // A virtual environment, found by pyvenv.cfg.
            "Projects/venv/pyvenv.cfg",
            "Projects/venv/share/man/page.txt",
            // A build folder that says it is a cache.
            "Projects/tool/target/CACHEDIR.TAG",
            "Projects/tool/target/debug/report.txt",
            // Other people's code, wherever it is.
            "Projects/site/node_modules/left-pad/README.md",
            "lib/python3/site-packages/requests/api.txt",
            "lib/python3/site-packages/requests-2.0.dist-info/METADATA",
            // Caches and software folders programs make in the home.
            "snap/firefox/common/places.txt",
            "VirtualBox VMs/CachyOS/Logs/VBox.log",
            "vmware/Ubuntu/vmware.log",
            "Downloads/app/GPUCache/data_0",
            "Downloads/app/Cache/index.txt",
            // Code and compiled files.
            "Projects/tool/main.rs",
            "Projects/lib/libthing.so.1.2",
            "Projects/lib/module.pyc",
        ];
        for path in own.iter().chain(&software) {
            touch(&dir.join(path));
        }
        index
            .crawl(&dir, &crate::index::Rules::default(), &|| true)
            .unwrap();

        let mut scope = MeaningScope {
            software: index.meaning_software(),
            ..MeaningScope::for_home(&dir)
        };
        assert!(scope.leaves_out("/usr/share/doc/README", "README", "other"));
        assert!(!scope.leaves_out("/usrdata/notes.txt", "notes.txt", "documents"));
        assert!(!scope.leaves_out(
            &format!("{}/notes.so.txt", scope.home),
            "notes.so.txt",
            "documents"
        ));
        let root = super::super::path_text(&dir);
        assert_eq!(
            scope.software,
            vec![
                format!("{root}/miniconda3"),
                format!("{root}/Projects/venv"),
                format!("{root}/Projects/tool/target"),
            ],
            "each marker names the folder it is in"
        );
        let (left_out, _) = index.meaning_apply_scope(&scope).unwrap();
        assert!(
            left_out > software.len(),
            "the files and the folders that hold them"
        );
        let read = |index: &Index| -> Vec<String> {
            index
                .meaning_waiting("m1", false, 1000)
                .into_iter()
                .map(|w| w.text)
                .collect()
        };
        let waiting = read(&index);
        for path in own {
            let name = path.rsplit('/').next().unwrap();
            assert!(
                waiting.iter().any(|w| w.ends_with(name)),
                "{path} is read: {waiting:?}"
            );
        }
        for path in software {
            let name = path.rsplit('/').next().unwrap();
            assert!(
                !waiting.iter().any(|w| w.ends_with(name)),
                "{path} is left out: {waiting:?}"
            );
        }
        assert!(
            !waiting.iter().any(|w| w.ends_with("miniconda3")),
            "the software folder itself too"
        );
        assert_eq!(
            index.meaning_counts("m1").1 as usize,
            waiting.len(),
            "Preferences counts only what the model reads"
        );

        // An entry that comes in later is checked as the model reaches it,
        // whatever its id (SQLite reuses the ids of the newest rows deleted).
        let late = index
            .meaning_waiting("m1", false, 1000)
            .into_iter()
            .find(|w| w.text.ends_with("Income statement 2025.pdf"))
            .unwrap();
        assert!(
            !scope.leaves_out(&late.path, &late.name, &late.kind),
            "the person's file"
        );
        assert_eq!(index.meaning_skip(&[late.id]).unwrap(), 0);
        assert!(
            !read(&index)
                .iter()
                .any(|w| w.ends_with("Income statement 2025.pdf"))
        );
        index.meaning_scope_reset().unwrap();
        index.meaning_apply_scope(&scope).unwrap();

        // Software found later: only its folder is marked, with its vectors.
        let docs = format!("{root}/Documents");
        let own_file = index
            .meaning_waiting("m1", false, 1000)
            .into_iter()
            .find(|w| w.path.starts_with(&format!("{docs}/")))
            .unwrap();
        index
            .meaning_store("m1", &[(own_file.id, vec![1])])
            .unwrap();
        assert_eq!(
            index
                .meaning_scope_under(std::slice::from_ref(&docs), &[])
                .unwrap(),
            1,
            "its vector went"
        );
        assert!(
            !read(&index)
                .iter()
                .any(|w| w.contains("Income statement 2025.pdf"))
        );
        assert!(
            read(&index).iter().any(|w| w.ends_with("IMG_0412.jpg")),
            "the rest stays"
        );
        // Gone again: its entries are read once more.
        index.meaning_scope_under(&[], &[docs]).unwrap();
        assert!(
            read(&index)
                .iter()
                .any(|w| w.ends_with("Income statement 2025.pdf"))
        );

        // A folder the person leaves out goes, with its vectors.
        let photo = index
            .meaning_waiting("m1", false, 1000)
            .into_iter()
            .find(|w| w.text.ends_with("IMG_0412.jpg"))
            .unwrap();
        index.meaning_store("m1", &[(photo.id, vec![1])]).unwrap();
        scope.leave_out = vec![dir.join("Pictures")];
        index.meaning_scope_reset().unwrap();
        index.meaning_apply_scope(&scope).unwrap();
        assert!(index.meaning_all("m1").is_empty(), "its vector went");
        assert!(!read(&index).iter().any(|w| w.contains("Goa 2026")));

        // Taken off the list, it is read again.
        scope.leave_out.clear();
        index.meaning_scope_reset().unwrap();
        index.meaning_apply_scope(&scope).unwrap();
        assert!(read(&index).iter().any(|w| w.ends_with("IMG_0412.jpg")));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
