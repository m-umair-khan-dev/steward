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
";

/// An entry waiting for its vector, with the text to embed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Waiting {
    pub id: i64,
    pub text: String,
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
                    CASE WHEN ?3 THEN COALESCE(substr(c.body, 1, ?4), '') ELSE '' END
             FROM entry e
             LEFT JOIN entry p ON p.id = e.parent_id
             LEFT JOIN content_fts c ON c.rowid = e.id
             LEFT JOIN meaning m ON m.entry_id = e.id AND m.model = ?1
             WHERE m.entry_id IS NULL AND e.hidden = 0 AND e.kind != 'link'
             LIMIT ?2",
        ) else {
            return Vec::new();
        };
        let rows = statement.query_map(
            params![model, limit as i64, with_text, TEXT_CHARS as i64],
            |r| {
                let (id, name, parent, body): (i64, String, String, String) =
                    (r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?);
                let mut text = if parent.is_empty() {
                    name
                } else {
                    format!("{parent} / {name}")
                };
                let body = body.split_whitespace().collect::<Vec<_>>().join(" ");
                if !body.is_empty() {
                    text.push_str(" — ");
                    text.push_str(&body);
                }
                Ok(Waiting { id, text })
            },
        );
        rows.map(|r| r.flatten().collect()).unwrap_or_default()
    }

    /// (with a vector from `model`, visible entries in all).
    pub fn meaning_counts(&self, model: &str) -> (u64, u64) {
        self.conn
            .query_row(
                "SELECT (SELECT COUNT(*) FROM meaning WHERE model = ?1),
                        (SELECT COUNT(*) FROM entry WHERE hidden = 0 AND kind != 'link')",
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
}
