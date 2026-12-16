// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Colour tags (P11-T49): a row of colour dots in an item's menu tags it
//! (or untags it); tagged items show their dots in the folder; the sidebar
//! has a dot per colour that opens a page of everything with that colour.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use gettextrs::gettext;
use serde_json::{Value, json};
use steward_core::tags::{self, COLOURS};

use super::{Controller, Event, dirty};
use crate::app_data;

/// A folder's tags read once: the folder, the change it was read at, and
/// the colours by name.
type Read = (PathBuf, u64, HashMap<String, Vec<String>>);

#[derive(Default, Debug)]
pub struct TagsState {
    /// The colour of the tagged page.
    pub page: String,
    /// The tags of the folder on screen, by name, read once per change.
    here: RefCell<Option<Read>>,
    /// Bumped on each change, so `here` is read again.
    version: u64,
}

/// A colour's name, as people see it.
pub fn label(colour: &str) -> String {
    match colour {
        "red" => gettext("Red"),
        "orange" => gettext("Orange"),
        "yellow" => gettext("Yellow"),
        "green" => gettext("Green"),
        "blue" => gettext("Blue"),
        "purple" => gettext("Purple"),
        _ => gettext("Grey"),
    }
}

impl Controller {
    /// The tags of an item in the folder on screen.
    pub(super) fn tags_here(&self, name: &str) -> Vec<String> {
        // Turned off in Preferences (P11-T53): no dots on files.
        if !self.feature_on("tags") {
            return Vec::new();
        }
        let Some(folder) = self.current_path() else {
            return Vec::new();
        };
        let mut here = self.tags.here.borrow_mut();
        let fresh = matches!(&*here, Some((f, v, _)) if *f == folder && *v == self.tags.version);
        if !fresh {
            let found = app_data::store().borrow().tags_in(&folder);
            *here = Some((folder, self.tags.version, found));
        }
        here.as_ref()
            .and_then(|(_, _, found)| found.get(name).cloned())
            .unwrap_or_default()
    }

    /// The colours every selected item has (ticked in the menu).
    pub fn selection_tags(&self) -> Vec<String> {
        let selected = self.selected_paths();
        if selected.is_empty() {
            return Vec::new();
        }
        let store = app_data::store();
        let store = store.borrow();
        let mut common = store.tags_of(&selected[0]);
        for path in &selected[1..] {
            let these = store.tags_of(path);
            common.retain(|c| these.contains(c));
        }
        common
    }

    /// A colour dot in the menu: tags the selection, or untags it when all
    /// of it has that colour already.
    pub fn tag_selection(&mut self, colour: &str) {
        let selected = self.selected_paths();
        if !tags::is_colour(colour) || selected.is_empty() || self.in_trash() {
            return;
        }
        let remove = self.selection_tags().iter().any(|c| c == colour);
        {
            let store = app_data::store();
            let store = store.borrow();
            for path in &selected {
                let _ = if remove {
                    store.remove_tag(path, colour)
                } else {
                    store.add_tag(path, colour)
                };
            }
        }
        let text = if remove {
            format!("{} “{}”", gettext("Removed the tag"), label(colour))
        } else {
            format!("{} “{}”", gettext("Tagged"), label(colour))
        };
        self.emit(Event::Toast(text, false));
        self.tags_changed();
    }

    /// Remove Tags: every colour off the selection.
    pub fn untag_selection(&mut self) {
        let selected = self.selected_paths();
        {
            let store = app_data::store();
            let store = store.borrow();
            for path in &selected {
                let _ = store.clear_tags(path);
            }
        }
        self.tags_changed();
    }

    /// A rename keeps the item's tags.
    pub(super) fn tags_follow(&mut self, from: &Path, to: &Path) {
        let _ = app_data::store().borrow().move_tags(from, to);
        self.tags_changed();
    }

    fn tags_changed(&mut self) {
        self.tags.version += 1;
        // The cards and rows carry the dots: send them again too.
        self.mark(dirty::FOLDER | dirty::ROWS | dirty::ITEMS | dirty::SIDEBAR | dirty::TOOLS);
    }

    /// The page of everything tagged `colour`.
    pub fn open_tag_page(&mut self, colour: &str) {
        if tags::is_colour(colour) {
            self.tags.page = colour.to_string();
            self.open_tool("tagged");
        }
    }

    pub(super) fn tagged_paths(&self) -> Vec<(PathBuf, i64)> {
        let store = app_data::store();
        let found = store.borrow().tagged(&self.tags.page);
        found.unwrap_or_default()
    }

    pub(super) fn tag_page_title(&self) -> String {
        label(&self.tags.page)
    }

    /// The colours for the item menu's dots and the sidebar.
    pub fn tags_json(&self) -> Value {
        let counts = app_data::store().borrow().tag_counts();
        let on_page = self.tools.page == "tagged";
        let tag = gettext("Tag");
        COLOURS
            .iter()
            .map(|c| {
                let label = label(c);
                json!({
                    "id": c,
                    "label": label,
                    "a11y": format!("{tag}: {label}"),
                    "count": counts.get(*c).copied().unwrap_or(0),
                    "selected": on_page && self.tags.page == *c,
                })
            })
            .collect()
    }
}
