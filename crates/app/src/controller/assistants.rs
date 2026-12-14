//! The assistant gate's side of the window (P13-T06 to T08, ADR 0019): the
//! folders assistants may see, kept in the `agent-folders` setting. The
//! gate itself is `steward mcp` (steward_core::gate).

use std::path::{Path, PathBuf};

use gio::prelude::*;
use serde_json::{Value, json};

use steward_core::gate::{self, Folder};

use super::{Controller, dirty};
use crate::{paths, settings};

fn folders() -> Vec<Folder> {
    let entries: Vec<String> = settings::get()
        .strv("agent-folders")
        .iter()
        .map(|e| e.to_string())
        .collect();
    gate::parse_folders(&entries)
}

fn store(list: &[Folder]) {
    let entries: Vec<String> = list
        .iter()
        .map(|f| gate::folder_entry(&f.path, f.may_change))
        .collect();
    let refs: Vec<&str> = entries.iter().map(String::as_str).collect();
    if let Err(error) = settings::get().set_strv("agent-folders", refs) {
        glib::g_warning!("steward", "could not save the assistant folders: {error}");
    }
}

impl Controller {
    /// Preferences › Optional: the shared folders.
    pub fn agent_folders_json(&self) -> Value {
        json!(
            folders()
                .iter()
                .map(|f| json!({
                    "path": f.path.display().to_string(),
                    "display": paths::display_path(&f.path),
                    "mayChange": f.may_change,
                    "secret": gate::is_secret(&f.path),
                }))
                .collect::<Vec<_>>()
        )
    }

    /// "Add Folder…": shared read-only at first.
    pub fn agent_folder_add(&mut self, path: &str) {
        let path = PathBuf::from(path.trim());
        if !path.is_absolute() || !path.is_dir() {
            return;
        }
        let mut list = folders();
        if !list.iter().any(|f| f.path == path) {
            list.push(Folder {
                path,
                may_change: false,
            });
            store(&list);
        }
        self.mark(dirty::PREFS);
    }

    pub fn agent_folder_remove(&mut self, path: &str) {
        let mut list = folders();
        list.retain(|f| f.path != Path::new(path));
        store(&list);
        self.mark(dirty::PREFS);
    }

    /// "May change" on or off: "rw:PATH" or "ro:PATH".
    pub fn agent_folder_access(&mut self, arg: &str) {
        let Some(wanted) = gate::parse_folders(&[arg.to_string()]).pop() else {
            return;
        };
        let mut list = folders();
        for f in list.iter_mut().filter(|f| f.path == wanted.path) {
            f.may_change = wanted.may_change;
        }
        store(&list);
        self.mark(dirty::PREFS);
    }
}
