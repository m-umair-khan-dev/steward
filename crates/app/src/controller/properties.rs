// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Properties (P11-T37, Ctrl+I): one item's facts, who owns it, who may
//! read and change it, "Allow running as a program", and which app opens
//! files of its kind. Permission changes go through the operations engine,
//! so Undo puts them back; the default app is the desktop's own setting.

use std::path::PathBuf;

use gettextrs::gettext;
use gio::prelude::*;
use serde_json::json;

use steward_core::ops::Request;
use steward_core::versions::{self, Found};

use super::{Controller, Event, later};
use crate::{format, paths, settings};

#[derive(Default)]
pub struct PropertiesState {
    /// The item the dialog is about.
    path: Option<PathBuf>,
    content_type: String,
    apps: Vec<gio::AppInfo>,
    /// Previous versions (P13-T03): the last lookup, for `path`.
    versions: Option<(PathBuf, Found)>,
    versions_ticket: u64,
    versions_looking: bool,
}

const ATTRIBUTES: &str = "standard::display-name,standard::type,standard::size,\
standard::content-type,standard::is-symlink,standard::symlink-target,unix::mode,\
owner::user,owner::group,time::modified,time::access,time::created";

fn date_of(info: &gio::FileInfo, attribute: &str) -> String {
    if !info.has_attribute(attribute) {
        return String::new();
    }
    format::date(info.attribute_uint64(attribute) as i64)
}

impl Controller {
    /// Ctrl+I or Alt+Return: the one selected item, or the folder on screen.
    pub fn properties_ask(&mut self) {
        let path = match self.selected_paths().as_slice() {
            [] => self.current().and_then(|f| f.path()),
            [one] => Some(one.clone()),
            _ => None,
        };
        let Some(path) = path else {
            if self.selection.len() > 1 {
                self.emit(Event::Toast(
                    gettext("Select one item to see its properties"),
                    false,
                ));
            }
            return;
        };
        self.properties.path = Some(path);
        if self.refresh_properties() {
            self.show_dialog("properties");
        }
    }

    /// Reads the item again into the dialog's data. False if it is gone.
    fn refresh_properties(&mut self) -> bool {
        let Some(path) = self.properties.path.clone() else {
            return false;
        };
        let file = gio::File::for_path(&path);
        let Ok(info) = file.query_info(
            ATTRIBUTES,
            gio::FileQueryInfoFlags::NOFOLLOW_SYMLINKS,
            gio::Cancellable::NONE,
        ) else {
            self.emit(Event::Toast(gettext("That place does not exist"), false));
            return false;
        };
        let is_dir = info.file_type() == gio::FileType::Directory;
        let symlink = info.is_symlink();
        let content_type = info
            .content_type()
            .map(|t| t.to_string())
            .unwrap_or_default();
        let kind = if is_dir {
            gettext("Folder")
        } else {
            gio::content_type_get_description(&content_type).to_string()
        };
        let mode = info.attribute_uint32("unix::mode") & 0o7777;
        // Only the owner may change the mode (root aside, which Steward is not).
        let owner = info
            .attribute_string("owner::user")
            .map(|s| s.to_string())
            .unwrap_or_default();
        let mine = owner == glib::user_name().to_string_lossy();
        let size = if is_dir {
            self.folder_numbers(&path)
                .map(|(items, bytes)| {
                    format!("{} · {}", format::items(items as u32), format::size(bytes))
                })
                .unwrap_or_default()
        } else {
            format::size(info.size().max(0) as u64)
        };
        let apps = if is_dir || symlink || content_type.is_empty() {
            Vec::new()
        } else {
            gio::AppInfo::all_for_type(&content_type)
        };
        let default_app = gio::AppInfo::default_for_type(&content_type, false);
        let default_index = default_app
            .as_ref()
            .and_then(|d| apps.iter().position(|a| a.equal(d)));
        self.dialog_data = json!({
            "name": info.display_name().to_string(),
            "path": path.display().to_string(),
            "where": path.parent().map(paths::display_path).unwrap_or_default(),
            "kind": kind,
            "size": size,
            "modified": date_of(&info, "time::modified"),
            "accessed": date_of(&info, "time::access"),
            "created": date_of(&info, "time::created"),
            "owner": owner,
            "group": info.attribute_string("owner::group").map(|s| s.to_string()).unwrap_or_default(),
            "mode": mode,
            "octal": format!("{mode:04o}"),
            "folder": is_dir,
            "symlink": symlink,
            // GIO sets the target only on links; asking any other file is
            // a critical warning (fatal under G_DEBUG=fatal-criticals).
            "target": symlink
                .then(|| info.symlink_target())
                .flatten()
                .map(|t| t.display().to_string()),
            "canChange": mine && !symlink,
            "apps": apps.iter().map(|a| a.display_name().to_string()).collect::<Vec<_>>(),
            "defaultApp": default_index.map(|i| i as i64).unwrap_or(-1),
        });
        self.properties.content_type = content_type;
        self.properties.apps = apps;
        self.look_for_versions(&path);
        true
    }

    /// Starts reading the snapshots for `path` (off the main thread: a
    /// ZFS snapshot is mounted on first access). Off unless turned on in
    /// Preferences › Optional Features.
    fn look_for_versions(&mut self, path: &std::path::Path) {
        if !settings::get().boolean("versions-enabled") {
            self.dialog_data["versions"] = serde_json::Value::Null;
            return;
        }
        if self
            .properties
            .versions
            .as_ref()
            .is_some_and(|(p, _)| p != path)
        {
            self.properties.versions = None;
        }
        self.properties.versions_ticket += 1;
        self.properties.versions_looking = true;
        self.dialog_data["versions"] = self.versions_json();
        let ticket = self.properties.versions_ticket;
        let path = path.to_path_buf();
        std::thread::spawn(move || {
            let found = versions::find(&path);
            glib::MainContext::default().invoke(move || {
                later(move |c| {
                    if c.properties.versions_ticket != ticket {
                        return;
                    }
                    c.properties.versions_looking = false;
                    c.properties.versions = Some((path, found));
                    if c.dialog == "properties" {
                        c.dialog_data["versions"] = c.versions_json();
                        c.show_dialog("properties");
                    }
                })
            });
        });
    }

    /// The Versions section's data.
    fn versions_json(&self) -> serde_json::Value {
        let found = self.properties.versions.as_ref().map(|(_, f)| f);
        let list: Vec<serde_json::Value> = found
            .map(|f| {
                f.versions
                    .iter()
                    .map(|v| {
                        json!({
                            "modified": format::date(v.modified),
                            "taken": v.taken.map(format::date).unwrap_or_default(),
                            "size": if v.is_dir { String::new() } else { format::size(v.size) },
                            "source": v.source.id(),
                            "snapshot": v.snapshot,
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        let filesystem = found.map(|f| f.filesystem.as_str()).unwrap_or_default();
        json!({
            "looking": self.properties.versions_looking,
            "kept": found.is_some_and(|f| f.kept),
            "list": list,
            "help": snapshot_help(filesystem),
            "locked": found.and_then(|f| f.locked.clone()).unwrap_or_default(),
        })
    }

    /// "Open" in Versions: the earlier copy, read-only, in its own app (a
    /// folder opens in Steward, inside the snapshot).
    pub fn version_open(&mut self, index: usize) {
        let Some(version) = self.version_at(index) else {
            return;
        };
        if version.is_dir {
            self.close_dialog();
            self.navigate(&gio::File::for_path(&version.path), true);
            return;
        }
        let uri = gio::File::for_path(&version.path).uri();
        if let Err(error) = gio::AppInfo::launch_default_for_uri(&uri, gio::AppLaunchContext::NONE)
        {
            glib::g_warning!("steward", "could not open a version: {error}");
            self.emit(Event::Toast(gettext("Could not open that copy"), false));
        }
    }

    /// "Restore" in Versions: the current item goes to the Trash and the
    /// earlier copy comes back in its place. One Undo reverses both.
    pub fn version_restore(&mut self, index: usize) {
        let (Some(version), Some(target)) = (self.version_at(index), self.properties.path.clone())
        else {
            return;
        };
        let summary = format!(
            "{} “{}” · {}",
            gettext("Restore an earlier copy of"),
            target
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
            format::date(version.modified)
        );
        self.submit_request(
            Request::RestoreVersion {
                version: version.path,
                target,
            },
            summary,
        );
    }

    fn version_at(&self, index: usize) -> Option<versions::Version> {
        let (path, found) = self.properties.versions.as_ref()?;
        if Some(path) != self.properties.path.as_ref() {
            return None;
        }
        found.versions.get(index).cloned()
    }

    /// A permissions change finished (or was undone): show it.
    pub fn properties_changed(&mut self) {
        if self.dialog == "properties" && self.refresh_properties() {
            self.show_dialog("properties");
        }
    }

    /// The permission choices: the new mode, in octal ("0644").
    pub fn set_mode(&mut self, octal: &str) {
        let (Some(path), Ok(mode)) = (
            self.properties.path.clone(),
            u32::from_str_radix(octal.trim(), 8),
        ) else {
            return;
        };
        if mode > 0o7777 {
            return;
        }
        let summary = format!(
            "{} “{}”",
            gettext("Change permissions of"),
            path.file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default()
        );
        self.submit_request(Request::SetMode { path, mode }, summary);
    }

    /// "Open with" in Properties: makes the chosen app the default for
    /// every file of this kind.
    pub fn set_default_app(&mut self, index: usize) {
        let Some(app) = self.properties.apps.get(index) else {
            return;
        };
        let kind = self.properties.content_type.clone();
        match app.set_as_default_for_type(&kind) {
            Ok(()) => {
                let text = format!(
                    "{} {}",
                    app.display_name(),
                    gettext("now opens files of this kind")
                );
                self.emit(Event::Toast(text, false));
                self.properties_changed();
            }
            Err(error) => {
                glib::g_warning!("steward", "could not set the default app: {error}");
                self.emit(Event::Toast(
                    gettext("Could not change the default app"),
                    false,
                ));
            }
        }
    }
}

/// How to turn snapshots on, for the disk's filesystem.
fn snapshot_help(filesystem: &str) -> String {
    match filesystem {
        "zfs" => gettext(
            "This disk uses ZFS but keeps no snapshots. Install “zfs-auto-snapshot” to keep them automatically.",
        ),
        "btrfs" => gettext(
            "This disk uses btrfs but keeps no snapshots. Install Snapper or Timeshift and turn on scheduled snapshots.",
        ),
        _ => gettext(
            "This disk keeps no snapshots. Timeshift can keep copies of the system; for your own files, turn on Backups in Settings, or install Ubuntu on ZFS or btrfs.",
        ),
    }
}
