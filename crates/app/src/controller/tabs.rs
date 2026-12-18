// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tabs (P11-T35): several folders in one window, as in Files, Dolphin,
//! Finder and File Explorer. Only the tab on screen has a live folder; the
//! others keep where they are, their Back and Forward history and their
//! selection, and are opened again when chosen. The tab bar shows from two
//! tabs on.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};

use gettextrs::gettext;
use gio::prelude::*;
use serde_json::{Value, json};

use super::{Controller, dirty};
use crate::actions;

/// A tab: its folder, its history and what was selected in it.
#[derive(Clone)]
pub struct Tab {
    /// Stays with the tab while it lives, so the tab bar can tell a new
    /// tab from one that moved and animate only what changed (P11-T43).
    id: u64,
    /// Pinned (P11-T47): first in the bar, compact, not closed by Ctrl+W
    /// or a middle click, and opened again at the next start.
    pinned: bool,
    folder: gio::File,
    back: Vec<super::Stop>,
    forward: Vec<super::Stop>,
    left: HashMap<String, Vec<String>>,
    selected: Vec<String>,
}

fn next_id() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

#[derive(Default)]
pub struct Tabs {
    /// Empty until a second tab opens; then one entry per tab, the active
    /// one brought up to date when the window leaves it.
    list: Vec<Tab>,
    active: usize,
}

impl Controller {
    /// The tab on screen as it is now.
    fn this_tab(&self) -> Option<Tab> {
        let folder = self.current()?;
        let selected = self
            .visible
            .iter()
            .map(|e| e.data().uri())
            .filter(|uri| self.selection.contains(uri))
            .collect();
        Some(Tab {
            id: 0,
            pinned: false,
            folder,
            back: self.back.clone(),
            forward: self.forward.clone(),
            left: self.left.clone(),
            selected,
        })
    }

    /// Writes the tab on screen into the list (made on first use).
    fn keep_tab(&mut self) {
        let Some(mut tab) = self.this_tab() else {
            return;
        };
        if self.tabs.list.is_empty() {
            tab.id = next_id();
            self.tabs.list.push(tab);
            self.tabs.active = 0;
        } else if let Some(slot) = self.tabs.list.get_mut(self.tabs.active) {
            tab.id = slot.id;
            tab.pinned = slot.pinned;
            *slot = tab;
        }
    }

    /// Shows a tab: its folder, its history, its selection.
    fn show_tab(&mut self, tab: Tab) {
        self.back = tab.back;
        self.forward = tab.forward;
        self.navigate(&tab.folder, false);
        // Navigating noted the folder just left in the old tab's memory.
        self.left = tab.left;
        self.selection.clear();
        self.anchor = None;
        self.restore_when_listed(tab.selected);
        actions::set_enabled("back", !self.back.is_empty());
        actions::set_enabled("forward", !self.forward.is_empty());
        self.mark(dirty::NAV | dirty::SELECTION | dirty::PREVIEW | dirty::FOLDER);
    }

    /// Ctrl+T: a new tab after this one, on `target` or on this folder.
    pub fn new_tab(&mut self, target: Option<gio::File>) {
        let Some(current) = self.current() else {
            return;
        };
        self.keep_tab();
        let tab = Tab {
            id: next_id(),
            pinned: false,
            folder: target.unwrap_or(current),
            back: Vec::new(),
            forward: Vec::new(),
            left: HashMap::new(),
            selected: Vec::new(),
        };
        let at = (self.tabs.active + 1).min(self.tabs.list.len());
        self.tabs.list.insert(at, tab.clone());
        self.tabs.active = at;
        self.show_tab(tab);
    }

    /// "Open in New Tab": the folder at `path`, or the one selected folder.
    pub fn open_in_new_tab(&mut self, path: &str) {
        let target = if path.is_empty() {
            match self.selected().as_slice() {
                [one] if one.is_dir() => Some(one.data().file.clone()),
                _ => None,
            }
        } else {
            Some(gio::File::for_path(crate::paths::expand(path, None)))
        };
        if let Some(target) = target {
            self.new_tab(Some(target));
        }
    }

    /// Ctrl+W: closes a tab (`None`: the one on screen). The last tab stays.
    pub fn close_tab(&mut self, index: Option<usize>) {
        let count = self.tabs.list.len();
        if count <= 1 {
            return;
        }
        let index = index.unwrap_or(self.tabs.active);
        if index >= count {
            return;
        }
        if self.tabs.list[index].pinned {
            self.emit(super::Event::Toast(
                gettext("Unpin the tab to close it"),
                false,
            ));
            return;
        }
        if index == self.tabs.active {
            self.tabs.list.remove(index);
            self.tabs.active = index.min(self.tabs.list.len() - 1);
            let tab = self.tabs.list[self.tabs.active].clone();
            self.show_tab(tab);
        } else {
            self.keep_tab();
            self.tabs.list.remove(index);
            if index < self.tabs.active {
                self.tabs.active -= 1;
            }
            self.mark(dirty::NAV);
        }
        if self.tabs.list.len() == 1 && !self.tabs.list[0].pinned {
            // One tab again: no tab bar, nothing to remember (a pinned one
            // is kept, so it stays pinned).
            self.tabs.list.clear();
            self.tabs.active = 0;
            self.mark(dirty::NAV);
        }
    }

    /// Clicking a tab.
    pub fn select_tab(&mut self, index: usize) {
        if index == self.tabs.active || index >= self.tabs.list.len() {
            return;
        }
        self.keep_tab();
        self.tabs.active = index;
        let tab = self.tabs.list[index].clone();
        self.show_tab(tab);
    }

    /// Ctrl+Tab and Ctrl+Shift+Tab (also Ctrl+Page Down and Up).
    pub fn cycle_tab(&mut self, step: isize) {
        let count = self.tabs.list.len() as isize;
        if count <= 1 {
            return;
        }
        let next = (self.tabs.active as isize + step).rem_euclid(count);
        self.select_tab(next as usize);
    }

    /// Pin or unpin a tab (P11-T47). Pinned tabs go first, in the order
    /// they were pinned; an unpinned one goes right after them. The pinned
    /// folders are kept for the next start.
    pub fn pin_tab(&mut self, index: Option<usize>) {
        if self.tabs.list.is_empty() {
            // One tab and no bar yet: pinning it opens the bar's list.
            self.keep_tab();
        }
        let index = index.unwrap_or(self.tabs.active);
        let Some(tab) = self.tabs.list.get(index) else {
            return;
        };
        let active_id = self.tabs.list[self.tabs.active].id;
        let mut tab = tab.clone();
        if index == self.tabs.active
            && let Some(now) = self.current()
        {
            tab.folder = now;
        }
        tab.pinned = !tab.pinned;
        self.tabs.list.remove(index);
        let pinned = self.tabs.list.iter().filter(|t| t.pinned).count();
        self.tabs.list.insert(pinned, tab);
        self.tabs.active = self
            .tabs
            .list
            .iter()
            .position(|t| t.id == active_id)
            .unwrap_or(0);
        self.save_pinned();
        self.mark(dirty::NAV);
    }

    /// A pinned tab comes back where it was left, not where it was pinned
    /// (found by the tabs model, E14-02): the shown tab's folder is kept as
    /// it changes.
    pub fn follow_pinned(&mut self, folder: &gio::File) {
        let Some(tab) = self.tabs.list.get_mut(self.tabs.active) else {
            return;
        };
        if tab.pinned && !tab.folder.equal(folder) {
            tab.folder = folder.clone();
            self.save_pinned();
        }
    }

    fn save_pinned(&self) {
        let uris: Vec<String> = self
            .tabs
            .list
            .iter()
            .filter(|t| t.pinned)
            .map(|t| t.folder.uri().to_string())
            .collect();
        let refs: Vec<&str> = uris.iter().map(String::as_str).collect();
        let _ = crate::settings::get().set_strv("pinned-tabs", refs.as_slice());
    }

    /// At start-up: the pinned tabs come back before the folder Steward
    /// opened on, which stays the tab on screen. Folders gone are dropped.
    pub fn restore_pinned(&mut self) {
        let pinned: Vec<gio::File> = crate::settings::get()
            .strv("pinned-tabs")
            .iter()
            .map(|uri| gio::File::for_uri(uri.as_str()))
            .filter(|f| f.query_exists(gio::Cancellable::NONE))
            .collect();
        if pinned.is_empty() {
            return;
        }
        self.keep_tab();
        for (at, folder) in pinned.into_iter().enumerate() {
            let tab = Tab {
                id: next_id(),
                pinned: true,
                folder,
                back: Vec::new(),
                forward: Vec::new(),
                left: HashMap::new(),
                selected: Vec::new(),
            };
            self.tabs.list.insert(at, tab);
        }
        self.tabs.active = self.tabs.list.len() - 1;
        self.mark(dirty::NAV);
    }

    /// "Move Tab to New Window" (P11-T47): its folder opens in a window of
    /// its own (a second Steward, see `launch`), and the tab closes here.
    pub fn tab_to_window(&mut self, index: Option<usize>) {
        let index = index.unwrap_or(self.tabs.active);
        let folder = if self.tabs.list.is_empty() || index == self.tabs.active {
            self.current()
        } else {
            self.tabs.list.get(index).map(|t| t.folder.clone())
        };
        let Some(folder) = folder else { return };
        crate::launch::open_window(&folder.uri());
        if let Some(tab) = self.tabs.list.get_mut(index) {
            tab.pinned = false;
            self.close_tab(Some(index));
            self.save_pinned();
        }
    }

    /// The tab bar: empty with one tab (no bar).
    pub fn tabs_json(&self) -> Value {
        if self.tabs.list.len() <= 1 {
            return json!([]);
        }
        Value::Array(
            self.tabs
                .list
                .iter()
                .enumerate()
                .map(|(i, tab)| {
                    let active = i == self.tabs.active;
                    let folder = if active {
                        self.current().unwrap_or_else(|| tab.folder.clone())
                    } else {
                        tab.folder.clone()
                    };
                    json!({ "id": tab.id, "pinned": tab.pinned, "active": active,
                            "title": self.title_of(&folder),
                            "path": folder.path().map(|p| p.display().to_string()) })
                })
                .collect(),
        )
    }

    /// A folder's name as a tab shows it.
    fn title_of(&self, folder: &gio::File) -> String {
        match folder.path() {
            Some(path) if Some(&path) == self.trash_files().as_ref() => gettext("Trash"),
            Some(path) if path == glib::home_dir() => gettext("Home"),
            Some(path) if path == std::path::Path::new("/") => gettext("Computer"),
            _ => folder
                .basename()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| folder.uri().to_string()),
        }
    }
}
