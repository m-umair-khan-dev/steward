// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Recent and Starred (P11-T40): two pages in the sidebar, as in Files and
//! Finder. Recent reads the desktop's list of recently used files
//! (recently-used.xbel), so files opened in any app show up; Starred is
//! Steward's own list, kept in app.db. Ctrl+D stars or unstars the
//! selection.

use std::path::{Path, PathBuf};

use gettextrs::gettext;
use gio::prelude::*;
use serde_json::{Value, json};

use steward_core::FileEntry;
use steward_core::entry::ATTRIBUTES;

use super::{Controller, Event, dirty};
use crate::{app_data, format, paths};

/// How many recent files the page lists.
const RECENT_LIMIT: usize = 100;

impl Controller {
    fn starred_paths(&self) -> Vec<(PathBuf, i64)> {
        app_data::store().borrow().starred().unwrap_or_default()
    }

    /// Whether every selected item is starred (the menu then offers Unstar).
    pub fn selection_starred(&self) -> bool {
        let selected = self.selected_paths();
        let store = app_data::store();
        let store = store.borrow();
        !selected.is_empty() && selected.iter().all(|p| store.is_starred(p))
    }

    /// Ctrl+D: stars the selection, or unstars it when all of it is starred.
    pub fn star_selection(&mut self) {
        let selected = self.selected_paths();
        if selected.is_empty() || self.in_trash() {
            return;
        }
        let unstar = self.selection_starred();
        {
            let store = app_data::store();
            let store = store.borrow();
            for path in &selected {
                let _ = if unstar {
                    store.unstar(path)
                } else {
                    store.star(path)
                };
            }
        }
        let text = if unstar {
            gettext("Removed from Starred")
        } else {
            gettext("Added to Starred")
        };
        self.emit(Event::Toast(text, false));
        self.mark(dirty::FOLDER | dirty::TOOLS);
    }

    /// The star on a row of the Starred page: unstars that item.
    pub fn unstar_path(&mut self, path: &str) {
        let _ = app_data::store().borrow().unstar(Path::new(path));
        self.mark(dirty::FOLDER | dirty::TOOLS);
    }

    /// A row on the Recent or Starred page: folders open here, files in
    /// their app (Markdown and archives as from the folder view).
    pub fn files_open(&mut self, path: &str) {
        let file = gio::File::for_path(path);
        let Some(parent) = file.parent() else { return };
        match file.query_info(
            ATTRIBUTES,
            gio::FileQueryInfoFlags::NONE,
            gio::Cancellable::NONE,
        ) {
            Ok(info) => {
                let entry = FileEntry::from_info(&parent, &info);
                self.open_entry(&entry);
            }
            Err(_) => self.emit(Event::Toast(gettext("That place does not exist"), false)),
        }
    }

    /// "Show in Folder": the item's folder, with the item selected.
    pub fn files_reveal(&mut self, path: &str) {
        if Path::new(path).exists() {
            self.go_to(path);
        } else {
            self.emit(Event::Toast(gettext("That place does not exist"), false));
        }
    }

    /// The Recent and Starred rows of the sidebar.
    pub fn quick_sidebar_json(&self) -> Value {
        let rows = [
            json!({ "id": "recent", "label": gettext("Recent"), "icon": "history",
                    "selected": self.tools.page == "recent" }),
            json!({ "id": "starred", "label": gettext("Starred"), "icon": "star",
                    "selected": self.tools.page == "starred" }),
        ];
        // Either can be turned off in Preferences (P11-T53).
        rows.into_iter()
            .filter(|r| self.feature_on(r["id"].as_str().unwrap_or("")))
            .collect()
    }

    /// The Recent or Starred page.
    pub fn files_page_json(&self, page: &str) -> Value {
        let found: Vec<(PathBuf, i64)> = if page == "recent" {
            steward_core::recent::list(&steward_core::recent::default_path(), RECENT_LIMIT)
                .into_iter()
                .map(|r| (r.path, r.when))
                .collect()
        } else if page == "tagged" {
            self.tagged_paths()
                .into_iter()
                .filter(|(p, _)| p.exists())
                .collect()
        } else {
            self.starred_paths()
                .into_iter()
                .filter(|(p, _)| p.exists())
                .collect()
        };
        let starred: Vec<PathBuf> = if page == "starred" {
            Vec::new()
        } else {
            self.starred_paths().into_iter().map(|(p, _)| p).collect()
        };
        let items: Vec<Value> = found
            .iter()
            .map(|(path, when)| {
                let is_dir = path.is_dir();
                json!({
                    "name": path.file_name().map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_else(|| path.display().to_string()),
                    "path": path.display().to_string(),
                    "where": path.parent().map(paths::display_path).unwrap_or_default(),
                    "when": glib::DateTime::from_unix_local(*when).ok()
                        .and_then(|d| d.format("%x %H:%M").ok()).map(|s| s.to_string())
                        .unwrap_or_default(),
                    "size": if is_dir { String::new() } else {
                        path.metadata().map(|m| format::size(m.len())).unwrap_or_default()
                    },
                    "folder": is_dir,
                    "starred": page == "starred" || starred.contains(path),
                })
            })
            .collect();
        let (title, empty) = if page == "recent" {
            (
                gettext("Recent"),
                gettext("Files you open in any app show up here."),
            )
        } else if page == "tagged" {
            (
                self.tag_page_title(),
                gettext("Tag files and folders from their right-click menu to find them here."),
            )
        } else {
            (
                gettext("Starred"),
                gettext("Star files and folders with Ctrl+D to find them here."),
            )
        };
        json!({ "page": page, "title": title, "empty": empty, "items": items })
    }
}
