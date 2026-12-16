// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Column view (P11-T50), as in Finder: the folders above this one as
//! columns on the left, this folder as the column you work in (selection,
//! menus, renaming), and, when one folder is selected, what is in it as a
//! last column. A click in another column selects that item in its folder;
//! Left goes up a column, Right goes into the selected folder.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use gio::prelude::*;
use serde_json::{Value, json};
use steward_core::natural;

use super::{Controller, ViewMode};

/// How many folders above this one get a column.
const ABOVE: usize = 6;
/// The most items one side column lists.
const LIMIT: usize = 2000;

/// One item of a side column: its name and whether it is a folder.
type Level = Vec<(String, bool)>;
/// The side columns read for one folder on screen.
type Listed = (Option<PathBuf>, HashMap<PathBuf, Level>);

#[derive(Default, Debug)]
pub struct ColumnsState {
    /// The side columns read for the folder on screen, by folder.
    listed: RefCell<Listed>,
    /// What the one selected folder holds.
    peek: Option<(PathBuf, Level)>,
}

/// Lists a folder for a side column: folders first, then natural order.
/// Only reads; nothing is changed.
fn read_level(dir: &Path, hidden: bool) -> Level {
    let Ok(read) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out: Level = read
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            if !hidden && name.starts_with('.') {
                return None;
            }
            Some((name, e.path().is_dir()))
        })
        .take(LIMIT)
        .collect();
    out.sort_by(|a, b| {
        let by_name = natural::compare(&a.0, &b.0);
        b.1.cmp(&a.1).then(by_name)
    });
    out
}

fn title_of(path: &Path) -> String {
    if path == glib::home_dir() {
        return gettextrs::gettext("Home");
    }
    match path.file_name() {
        Some(name) => name.to_string_lossy().into_owned(),
        None => path.display().to_string(),
    }
}

fn column(path: &Path, items: &Level, on: Option<&str>) -> Value {
    let items: Vec<Value> = items
        .iter()
        .map(|(name, dir)| {
            json!({
                "name": name,
                "path": path.join(name).display().to_string(),
                "dir": dir,
                "on": on == Some(name.as_str()),
            })
        })
        .collect();
    json!({
        "path": path.display().to_string(),
        "title": title_of(path),
        "items": items,
    })
}

impl Controller {
    /// The folders above this one that get a column, top first: from Home
    /// when this folder is in it, otherwise from the top of the disk.
    fn column_parents(&self) -> Vec<PathBuf> {
        let Some(here) = self.current_path() else {
            return Vec::new();
        };
        let home = glib::home_dir();
        let base = if here.starts_with(&home) {
            home
        } else {
            PathBuf::from("/")
        };
        let mut above: Vec<PathBuf> = here
            .ancestors()
            .skip(1)
            .take_while(|a| a.starts_with(&base))
            .map(Path::to_path_buf)
            .collect();
        above.truncate(ABOVE);
        above.reverse();
        above
    }

    /// The side columns, and the peek column, for the column view.
    pub fn columns_json(&self) -> Value {
        if self.view != ViewMode::Columns {
            return Value::Null;
        }
        let here = self.current_path();
        let mut listed = self.columns.listed.borrow_mut();
        if listed.0 != here {
            *listed = (here.clone(), HashMap::new());
        }
        let parents = self.column_parents();
        let mut before = Vec::new();
        for (i, dir) in parents.iter().enumerate() {
            let next = parents.get(i + 1).cloned().or_else(|| here.clone());
            let on = next.as_deref().and_then(Path::file_name);
            let on = on.map(|n| n.to_string_lossy().into_owned());
            let items = listed
                .1
                .entry(dir.clone())
                .or_insert_with(|| read_level(dir, self.show_hidden));
            before.push(column(dir, items, on.as_deref()));
        }
        // Only while that folder is still the one selected.
        let chosen = match self.selected().as_slice() {
            [one] => one.data().file.path(),
            _ => None,
        };
        let peek = match &self.columns.peek {
            Some((path, items)) if chosen.as_ref() == Some(path) => column(path, items, None),
            _ => Value::Null,
        };
        json!({
            "before": before,
            "title": here.as_deref().map(title_of).unwrap_or_default(),
            "peek": peek,
        })
    }

    /// After the selection changes: the peek column follows the one
    /// selected folder.
    pub(super) fn column_peek(&mut self) {
        self.columns.peek = None;
        if self.view != ViewMode::Columns {
            return;
        }
        if let [entry] = self.selected().as_slice()
            && entry.is_dir()
            && let Some(path) = entry.data().file.path()
        {
            let items = read_level(&path, self.show_hidden);
            self.columns.peek = Some((path, items));
        }
    }

    /// A click in a side column: that item, selected in its folder.
    pub fn column_pick(&mut self, path: &str) {
        let path = PathBuf::from(path);
        let Some(parent) = path.parent() else {
            return;
        };
        if self.current_path().as_deref() != Some(parent) {
            self.go_to(&parent.display().to_string());
        }
        let uri = gio::File::for_path(&path).uri().to_string();
        self.select_when_shown(&uri);
    }

    /// A double click in a side column: opens the item.
    pub fn column_open(&mut self, path: &str) {
        self.files_open(path);
    }

    /// Left and Right in the column view: up a column, or into the
    /// selected folder. False when the key is not one of these.
    pub(super) fn column_key(&mut self, key: &str) -> bool {
        if self.view != ViewMode::Columns {
            return false;
        }
        match key {
            "left" => {
                self.go_up();
                true
            }
            "right" => {
                let selected: Vec<_> = self.selected().into_iter().cloned().collect();
                if let [entry] = selected.as_slice()
                    && entry.is_dir()
                {
                    self.open_entry(entry);
                }
                true
            }
            _ => false,
        }
    }
}
