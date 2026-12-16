// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Colour tags (P11-T49), as in Finder: seven colours, any number of them
//! on a file or folder, kept in app.db (migration 8). They mark items; they
//! do not change files, so they are not file operations.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use rusqlite::params;

use crate::store::Store;

/// The colours, in the order they are shown.
pub const COLOURS: [&str; 7] = ["red", "orange", "yellow", "green", "blue", "purple", "grey"];

pub fn is_colour(colour: &str) -> bool {
    COLOURS.contains(&colour)
}

/// Puts `colours` in the order of [`COLOURS`].
fn ordered(mut colours: Vec<String>) -> Vec<String> {
    colours.sort_by_key(|c| COLOURS.iter().position(|k| k == c));
    colours.dedup();
    colours
}

fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

fn parent_text(path: &Path) -> String {
    path.parent().map(text).unwrap_or_default()
}

impl Store {
    /// Tags `path` with `colour` (again: nothing changes).
    pub fn add_tag(&self, path: &Path, colour: &str) -> rusqlite::Result<()> {
        if !is_colour(colour) {
            return Ok(());
        }
        self.conn().execute(
            "INSERT OR IGNORE INTO tag (path, parent, colour, added_at)
             VALUES (?1, ?2, ?3, ?4)",
            params![text(path), parent_text(path), colour, now()],
        )?;
        Ok(())
    }

    pub fn remove_tag(&self, path: &Path, colour: &str) -> rusqlite::Result<()> {
        self.conn().execute(
            "DELETE FROM tag WHERE path = ?1 AND colour = ?2",
            params![text(path), colour],
        )?;
        Ok(())
    }

    pub fn clear_tags(&self, path: &Path) -> rusqlite::Result<()> {
        self.conn()
            .execute("DELETE FROM tag WHERE path = ?1", params![text(path)])?;
        Ok(())
    }

    /// The colours on `path`, in the order of [`COLOURS`].
    pub fn tags_of(&self, path: &Path) -> Vec<String> {
        let found = self
            .conn()
            .prepare("SELECT colour FROM tag WHERE path = ?1");
        let Ok(mut stmt) = found else {
            return Vec::new();
        };
        let rows = stmt.query_map(params![text(path)], |row| row.get::<_, String>(0));
        ordered(rows.map(|r| r.flatten().collect()).unwrap_or_default())
    }

    /// The tags of everything directly in `folder`, by name.
    pub fn tags_in(&self, folder: &Path) -> HashMap<String, Vec<String>> {
        let mut out: HashMap<String, Vec<String>> = HashMap::new();
        let found = self
            .conn()
            .prepare("SELECT path, colour FROM tag WHERE parent = ?1");
        let Ok(mut stmt) = found else {
            return out;
        };
        let rows = stmt.query_map(params![text(folder)], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        });
        for (path, colour) in rows.into_iter().flatten().flatten() {
            let Some(name) = Path::new(&path).file_name() else {
                continue;
            };
            let name = name.to_string_lossy().into_owned();
            out.entry(name).or_default().push(colour);
        }
        for colours in out.values_mut() {
            *colours = ordered(std::mem::take(colours));
        }
        out
    }

    /// Everything tagged `colour`, newest first.
    pub fn tagged(&self, colour: &str) -> rusqlite::Result<Vec<(PathBuf, i64)>> {
        let mut stmt = self.conn().prepare(
            "SELECT path, added_at FROM tag WHERE colour = ?1 ORDER BY added_at DESC, path",
        )?;
        let rows = stmt.query_map(params![colour], |row| {
            Ok((PathBuf::from(row.get::<_, String>(0)?), row.get(1)?))
        })?;
        rows.collect()
    }

    /// How many items carry each colour.
    pub fn tag_counts(&self) -> HashMap<String, usize> {
        let mut out = HashMap::new();
        let found = self
            .conn()
            .prepare("SELECT colour, COUNT(*) FROM tag GROUP BY colour");
        let Ok(mut stmt) = found else {
            return out;
        };
        let rows = stmt.query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
        });
        for (colour, count) in rows.into_iter().flatten().flatten() {
            out.insert(colour, count as usize);
        }
        out
    }

    /// A renamed or moved item keeps its tags, and so does everything in it
    /// when it is a folder.
    pub fn move_tags(&self, from: &Path, to: &Path) -> rusqlite::Result<()> {
        let (from, to) = (text(from), text(to));
        self.conn().execute(
            "UPDATE OR REPLACE tag SET path = ?2, parent = ?3 WHERE path = ?1",
            params![from, to, parent_text(Path::new(&to))],
        )?;
        let inside = format!("{from}/");
        let mut stmt = self
            .conn()
            .prepare("SELECT path, colour FROM tag WHERE substr(path, 1, ?2) = ?1")?;
        let size = inside.chars().count() as i64;
        let rows: Vec<(String, String)> = stmt
            .query_map(params![inside, size], |row| Ok((row.get(0)?, row.get(1)?)))?
            .flatten()
            .collect();
        for (old, colour) in rows {
            let new = format!("{to}/{}", &old[inside.len()..]);
            self.conn().execute(
                "UPDATE OR REPLACE tag SET path = ?3, parent = ?4
                 WHERE path = ?1 AND colour = ?2",
                params![old, colour, new, parent_text(Path::new(&new))],
            )?;
        }
        Ok(())
    }
}

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tags_are_added_listed_in_order_and_removed() {
        let store = Store::open_in_memory().unwrap();
        let a = Path::new("/home/a/docs/report.pdf");
        store.add_tag(a, "blue").unwrap();
        store.add_tag(a, "red").unwrap();
        store.add_tag(a, "red").unwrap();
        store.add_tag(a, "pink").unwrap();
        assert_eq!(store.tags_of(a), ["red", "blue"], "colour order, once each");
        store
            .add_tag(Path::new("/home/a/docs/b.txt"), "red")
            .unwrap();
        store
            .add_tag(Path::new("/home/a/other/c.txt"), "red")
            .unwrap();
        let here = store.tags_in(Path::new("/home/a/docs"));
        assert_eq!(here.len(), 2);
        assert_eq!(here["report.pdf"], ["red", "blue"]);
        assert_eq!(store.tag_counts()["red"], 3);
        assert_eq!(store.tagged("blue").unwrap().len(), 1);
        store.remove_tag(a, "red").unwrap();
        assert_eq!(store.tags_of(a), ["blue"]);
        store.clear_tags(a).unwrap();
        assert!(store.tags_of(a).is_empty());
    }

    #[test]
    fn tags_follow_a_rename_and_a_folder_s_contents() {
        let store = Store::open_in_memory().unwrap();
        store.add_tag(Path::new("/h/old"), "green").unwrap();
        store.add_tag(Path::new("/h/old/in.txt"), "red").unwrap();
        store.add_tag(Path::new("/h/old/deep/x"), "blue").unwrap();
        store.add_tag(Path::new("/h/older.txt"), "grey").unwrap();
        store
            .move_tags(Path::new("/h/old"), Path::new("/h/new"))
            .unwrap();
        assert_eq!(store.tags_of(Path::new("/h/new")), ["green"]);
        assert_eq!(store.tags_of(Path::new("/h/new/in.txt")), ["red"]);
        assert_eq!(store.tags_of(Path::new("/h/new/deep/x")), ["blue"]);
        assert!(store.tags_of(Path::new("/h/old/in.txt")).is_empty());
        assert_eq!(
            store.tags_of(Path::new("/h/older.txt")),
            ["grey"],
            "a name that only starts the same stays"
        );
        assert!(store.tags_in(Path::new("/h/new/deep")).contains_key("x"));
    }
}
