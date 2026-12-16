// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Features you can turn off (P11-T53): Preferences › General lists them,
//! and one turned off leaves the sidebar (colour tags also leave the item
//! menu and the files). They are kept with the sidebar's hidden entries,
//! as "feature:<id>", so Restore Sidebar brings them back too.

use gettextrs::gettext;
use serde_json::{Map, Value, json};

use super::Controller;

/// (id, name, icon, what turning it off does), in sidebar order.
fn features() -> Vec<(&'static str, String, &'static str, String)> {
    vec![
        (
            "workspaces",
            gettext("Workspaces"),
            "briefcase",
            gettext("Groups of folders and files for a project."),
        ),
        (
            "bookmarks",
            gettext("Bookmarks"),
            "bookmark",
            gettext("Saved web links and their collections."),
        ),
        (
            "recent",
            gettext("Recent"),
            "history",
            gettext("Files you opened lately, in any app."),
        ),
        (
            "starred",
            gettext("Starred"),
            "star",
            gettext("Files and folders you starred."),
        ),
        (
            "tags",
            gettext("Colour tags"),
            "palette",
            gettext("Off: no tag dots in menus, on files or in the sidebar."),
        ),
        (
            "cloud",
            gettext("Cloud"),
            "cloud",
            gettext("OneDrive accounts and libraries."),
        ),
        (
            "clean",
            gettext("Free Up Space"),
            "gauge",
            gettext("Finds caches, old downloads and large files."),
        ),
        (
            "installed",
            gettext("Installed"),
            "package",
            gettext("The apps and packages on this computer."),
        ),
        (
            "agents",
            gettext("AI Agents"),
            "agent",
            gettext("AI coding tools found on this computer."),
        ),
    ]
}

/// The key a feature is kept under with the sidebar's hidden entries.
pub fn key(id: &str) -> String {
    format!("feature:{id}")
}

impl Controller {
    /// Whether a feature is on (the default).
    pub fn feature_on(&self, id: &str) -> bool {
        !self.hidden.contains(&key(id))
    }

    /// For the sidebar: each feature, on or off.
    pub fn features_map(&self) -> Value {
        let mut map = Map::new();
        for (id, ..) in features() {
            map.insert(id.to_string(), json!(self.feature_on(id)));
        }
        Value::Object(map)
    }

    /// For Preferences: a switch per feature.
    pub fn features_prefs(&self) -> Value {
        features()
            .into_iter()
            .map(|(id, label, icon, note)| {
                json!({
                    "key": key(id), "label": label, "icon": icon, "note": note,
                    "shown": self.feature_on(id),
                })
            })
            .collect()
    }
}
