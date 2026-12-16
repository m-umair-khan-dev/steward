// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Select Matching… and Invert Selection (P11-T44), as in Files and
//! Finder: pick items by a name pattern ("*.jpg, *.png", or a word in the
//! name), or swap what is selected for what is not.

use gettextrs::gettext;
use serde_json::json;

use steward_core::pattern;

use super::Controller;

impl Controller {
    /// Ctrl+Shift+S: asks for a pattern (the last one typed, ready to edit).
    pub fn select_matching_ask(&mut self) {
        if self.current().is_none() {
            return;
        }
        self.dialog_data = json!({ "pattern": self.last_pattern, "error": "" });
        self.show_dialog("select-matching");
    }

    /// Selects the items whose names match; the dialog stays open, saying
    /// so, when none do.
    pub fn select_matching(&mut self, typed: &str) {
        let patterns = pattern::split(typed);
        if patterns.is_empty() {
            return;
        }
        self.last_pattern = typed.trim().to_string();
        let found: Vec<String> = self
            .visible
            .iter()
            .filter(|e| pattern::matches_any(&patterns, e.name()))
            .map(|e| e.data().uri())
            .collect();
        if found.is_empty() {
            if self.dialog == "select-matching" {
                self.dialog_data = json!({
                    "pattern": self.last_pattern,
                    "error": gettext("Nothing here matches."),
                });
                self.show_dialog("select-matching");
            }
            return;
        }
        self.selection = found.into_iter().collect();
        self.anchor = self
            .visible
            .iter()
            .position(|e| self.selection.contains(&e.data().uri()));
        if self.dialog == "select-matching" {
            self.close_dialog();
        }
        self.on_selection_changed();
    }

    /// Ctrl+Shift+I: what was selected is not, and the rest is.
    pub fn invert_selection(&mut self) {
        self.selection = self
            .visible
            .iter()
            .map(|e| e.data().uri())
            .filter(|uri| !self.selection.contains(uri))
            .collect();
        self.anchor = self
            .visible
            .iter()
            .position(|e| self.selection.contains(&e.data().uri()));
        self.on_selection_changed();
    }
}
