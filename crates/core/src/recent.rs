// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Recent files (P11-T40): the desktop's shared list of recently used
//! files, `~/.local/share/recently-used.xbel` (the freedesktop "recent
//! file storage" format that GTK and Qt apps write). Read only: Steward
//! shows the list, it does not keep its own.

use std::path::{Path, PathBuf};

/// One recently used local file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recent {
    pub path: PathBuf,
    /// When it was last used (seconds since 1970): the later of the
    /// entry's "modified" and "visited" times.
    pub when: i64,
}

/// Where the list lives for this user.
pub fn default_path() -> PathBuf {
    glib::user_data_dir().join("recently-used.xbel")
}

/// The local files in the list that still exist, most recent first, at
/// most `limit` of them.
pub fn list(xbel: &Path, limit: usize) -> Vec<Recent> {
    let Ok(text) = std::fs::read_to_string(xbel) else {
        return Vec::new();
    };
    let mut found: Vec<Recent> = parse(&text)
        .into_iter()
        .filter(|r| r.path.symlink_metadata().is_ok())
        .collect();
    found.sort_by(|a, b| b.when.cmp(&a.when).then_with(|| a.path.cmp(&b.path)));
    found.dedup_by(|a, b| a.path == b.path);
    found.truncate(limit);
    found
}

/// Every local file entry in an XBEL document, in document order.
fn parse(text: &str) -> Vec<Recent> {
    let mut out = Vec::new();
    for tag in text.split("<bookmark").skip(1) {
        // Only the opening tag's attributes: up to its closing ">".
        let Some(end) = tag.find('>') else { continue };
        let head = &tag[..end];
        if !head.starts_with(char::is_whitespace) {
            continue; // <bookmark:applications> and the like
        }
        let Some(href) = attribute(head, "href") else {
            continue;
        };
        let Ok((path, _)) = glib::filename_from_uri(&unescape(&href)) else {
            continue; // not a local file
        };
        let when = ["modified", "visited", "added"]
            .iter()
            .filter_map(|name| attribute(head, name))
            .filter_map(|value| seconds(&value))
            .max()
            .unwrap_or(0);
        out.push(Recent { path, when });
    }
    out
}

/// The value of `name="…"` in a tag's attributes.
fn attribute(head: &str, name: &str) -> Option<String> {
    let mut rest = head;
    loop {
        let at = rest.find(name)?;
        let before = rest[..at].chars().last();
        let after = &rest[at + name.len()..];
        if before.is_some_and(char::is_whitespace)
            && let Some(value) = after.strip_prefix("=\"")
        {
            return value.find('"').map(|close| value[..close].to_string());
        }
        rest = after;
    }
}

/// XML's five escapes.
fn unescape(text: &str) -> String {
    text.replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}

/// An ISO 8601 time ("2026-12-01T10:15:30.123456Z") in seconds since 1970.
fn seconds(value: &str) -> Option<i64> {
    glib::DateTime::from_iso8601(value, Some(&glib::TimeZone::utc()))
        .ok()
        .map(|t| t.to_unix())
}

// --- starred (app.db, migration 7) ---------------------------------------------------

impl crate::store::Store {
    /// Stars `path` (again: keeps the first time it was starred).
    pub fn star(&self, path: &Path) -> rusqlite::Result<()> {
        self.conn().execute(
            "INSERT OR IGNORE INTO starred (path, added_at) VALUES (?1, ?2)",
            rusqlite::params![path.to_string_lossy(), now()],
        )?;
        Ok(())
    }

    pub fn unstar(&self, path: &Path) -> rusqlite::Result<()> {
        self.conn().execute(
            "DELETE FROM starred WHERE path = ?1",
            rusqlite::params![path.to_string_lossy()],
        )?;
        Ok(())
    }

    pub fn is_starred(&self, path: &Path) -> bool {
        self.conn()
            .query_row(
                "SELECT 1 FROM starred WHERE path = ?1",
                rusqlite::params![path.to_string_lossy()],
                |_| Ok(()),
            )
            .is_ok()
    }

    /// Every starred path with when it was starred, newest first. Paths
    /// that are gone are kept (a drive may be unplugged); the page says so.
    pub fn starred(&self) -> rusqlite::Result<Vec<(PathBuf, i64)>> {
        let mut stmt = self
            .conn()
            .prepare("SELECT path, added_at FROM starred ORDER BY added_at DESC, path")?;
        let rows = stmt.query_map([], |row| {
            Ok((PathBuf::from(row.get::<_, String>(0)?), row.get(1)?))
        })?;
        rows.collect()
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
    fn stars_are_kept_and_taken_away() {
        let store = crate::store::Store::open_in_memory().unwrap();
        let a = Path::new("/home/a/report.pdf");
        assert!(!store.is_starred(a));
        store.star(a).unwrap();
        store.star(a).unwrap();
        assert!(store.is_starred(a));
        assert_eq!(
            store.starred().unwrap().len(),
            1,
            "starring twice keeps one"
        );
        store.unstar(a).unwrap();
        assert!(!store.is_starred(a));
        assert!(store.starred().unwrap().is_empty());
    }

    const SAMPLE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<xbel version="1.0" xmlns:bookmark="http://www.freedesktop.org/standards/desktop-bookmarks">
  <bookmark href="file:///home/a/Notes%20today.txt" added="2026-12-01T09:00:00Z" modified="2026-12-01T09:00:00Z" visited="2026-12-03T10:00:00.5Z">
    <info><metadata owner="http://freedesktop.org"><bookmark:applications><bookmark:application name="Text Editor" exec="&apos;gnome-text-editor %u&apos;" modified="2026-12-01T09:00:00Z" count="1"/></bookmark:applications></metadata></info>
  </bookmark>
  <bookmark href="https://example.com/page" added="2026-12-02T09:00:00Z" modified="2026-12-02T09:00:00Z" visited="2026-12-02T09:00:00Z"/>
  <bookmark href="file:///home/a/R&amp;D.pdf" added="2026-11-30T09:00:00Z" modified="2026-12-02T08:00:00Z" visited="2026-11-30T09:00:00Z"/>
</xbel>"#;

    #[test]
    fn local_files_with_their_last_use() {
        let found = parse(SAMPLE);
        assert_eq!(
            found.iter().map(|r| r.path.clone()).collect::<Vec<_>>(),
            vec![
                PathBuf::from("/home/a/Notes today.txt"),
                PathBuf::from("/home/a/R&D.pdf")
            ],
            "web pages are left out; names are decoded"
        );
        assert_eq!(found[0].when, seconds("2026-12-03T10:00:00Z").unwrap());
        assert_eq!(found[1].when, seconds("2026-12-02T08:00:00Z").unwrap());
    }

    #[test]
    fn attributes_match_whole_names_only() {
        let head =
            r#" href="file:///x" added="2026-01-01T00:00:00Z" modified="2026-01-02T00:00:00Z""#;
        assert_eq!(attribute(head, "href").as_deref(), Some("file:///x"));
        assert_eq!(
            attribute(head, "modified").as_deref(),
            Some("2026-01-02T00:00:00Z")
        );
        assert_eq!(attribute(head, "visited"), None);
    }

    #[test]
    fn a_missing_list_is_empty() {
        assert!(list(Path::new("/nonexistent/recently-used.xbel"), 10).is_empty());
    }
}
