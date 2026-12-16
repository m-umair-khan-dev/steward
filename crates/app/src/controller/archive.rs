// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Look Inside (P11-T48): browse an archive like a folder without
//! unpacking it. The archive is listed once with bsdtar; its folders are
//! walked from that list. Opening a file unpacks just that file into
//! Steward's cache and opens the copy; Extract All unpacks everything
//! beside the archive, as Extract Here does.

use std::path::{Path, PathBuf};

use gettextrs::gettext;
use serde_json::{Value, json};
use steward_core::ops::archive::{self, Listed};

use super::{Controller, Event, dirty, later};
use crate::format;

#[derive(Default, Debug)]
pub struct ArchiveState {
    path: Option<PathBuf>,
    entries: Vec<Listed>,
    /// The folder inside the archive on screen ("" for the top).
    inner: String,
    loading: bool,
    error: String,
    /// Bumped on each archive opened, so a late listing is dropped.
    ticket: u64,
}

fn post(f: impl FnOnce(&mut Controller) + Send + 'static) {
    glib::MainContext::default().invoke(move || later(f));
}

impl Controller {
    /// Opens `path`, or the archive selected when `path` is empty.
    pub fn archive_open(&mut self, path: &str) {
        let path = if path.is_empty() {
            let selected = self.selected_paths();
            let Some(found) = selected.into_iter().find(|p| archive::is_archive(p)) else {
                return;
            };
            found
        } else {
            PathBuf::from(path)
        };
        if !archive::available() {
            self.emit(Event::Toast(
                gettext("To look inside archives, install libarchive-tools"),
                false,
            ));
            return;
        }
        self.archive.ticket += 1;
        self.archive.path = Some(path.clone());
        self.archive.entries.clear();
        self.archive.inner.clear();
        self.archive.error.clear();
        self.archive.loading = true;
        self.open_tool("archive");
        let ticket = self.archive.ticket;
        std::thread::spawn(move || {
            let listed = archive::list(&path);
            post(move |c| {
                if c.archive.ticket != ticket {
                    return;
                }
                c.archive.loading = false;
                match listed {
                    Ok(entries) => c.archive.entries = entries,
                    Err(error) => {
                        let what = gettext("This archive cannot be read");
                        c.archive.error = format!("{what}: {error}");
                    }
                }
                c.mark(dirty::TOOLS);
            });
        });
    }

    /// Goes to a folder inside the archive ("" for the top).
    pub fn archive_go(&mut self, inner: &str) {
        let inner = inner.trim_matches('/');
        let siblings = archive::children(&self.archive.entries, parent_of(inner));
        let known = inner.is_empty() || siblings.iter().any(|c| c.dir && c.path == inner);
        if known && self.tools.page == "archive" {
            self.archive.inner = inner.to_string();
            self.mark(dirty::TOOLS);
        }
    }

    /// Opens an item inside the archive: a folder is entered; a file is
    /// unpacked into the cache and opened with its usual app.
    pub fn archive_open_entry(&mut self, inner: &str) {
        let Some(path) = self.archive.path.clone() else {
            return;
        };
        let siblings = archive::children(&self.archive.entries, parent_of(inner));
        let Some(item) = siblings.iter().find(|c| c.path == inner) else {
            return;
        };
        if item.dir {
            self.archive_go(inner);
            return;
        }
        let Some(entry) = self.archive.entries.iter().find(|e| e.path == inner) else {
            return;
        };
        let wanted = vec![entry.raw.clone()];
        let into = cache_for(&path);
        let inner = inner.to_string();
        std::thread::spawn(move || {
            let result = archive::unpack_entries(&path, &wanted, &into);
            post(move |c| match result {
                Ok(()) => c.files_open(&into.join(&inner).to_string_lossy()),
                Err(error) => {
                    let what = gettext("Could not open it from the archive");
                    c.emit(Event::Toast(format!("{what}: {error}"), false));
                }
            });
        });
    }

    /// Extract All: the whole archive beside itself.
    pub fn archive_extract_all(&mut self) {
        if let Some(path) = self.archive.path.clone() {
            self.extract_paths(vec![path]);
        }
    }

    pub fn archive_json(&self) -> Value {
        let Some(path) = &self.archive.path else {
            return Value::Null;
        };
        let name = path.file_name().unwrap_or_default();
        let name = name.to_string_lossy().to_string();
        let mut crumbs = vec![json!({ "name": name, "path": "" })];
        let mut so_far = String::new();
        for part in self.archive.inner.split('/').filter(|p| !p.is_empty()) {
            if !so_far.is_empty() {
                so_far.push('/');
            }
            so_far.push_str(part);
            crumbs.push(json!({ "name": part, "path": so_far }));
        }
        let items: Vec<Value> = archive::children(&self.archive.entries, &self.archive.inner)
            .into_iter()
            .map(|c| {
                json!({
                    "name": c.name,
                    "path": c.path,
                    "dir": c.dir,
                    "size": if c.dir { String::new() } else { format::size(c.size) },
                    "when": c.when,
                })
            })
            .collect();
        let empty = if self.archive.loading {
            gettext("Looking inside…")
        } else if !self.archive.error.is_empty() {
            self.archive.error.clone()
        } else {
            gettext("This folder is empty.")
        };
        json!({
            "name": name,
            "path": path.display().to_string(),
            "inner": self.archive.inner,
            "crumbs": crumbs,
            "items": items,
            "loading": self.archive.loading,
            "empty": if items.is_empty() { empty } else { String::new() },
        })
    }
}

fn parent_of(inner: &str) -> &str {
    inner
        .rsplit_once('/')
        .map(|(parent, _)| parent)
        .unwrap_or("")
}

/// A folder in Steward's cache for files opened from `archive`, one per
/// archive path.
fn cache_for(archive: &Path) -> PathBuf {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    archive.hash(&mut hasher);
    glib::user_cache_dir()
        .join("steward")
        .join("archives")
        .join(format!("{:016x}", hasher.finish()))
}
