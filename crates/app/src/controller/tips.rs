// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tips (P11-T41): a short tour of the features people miss, opened from
//! the main menu. Each tip has a looping scene, a few words, the steps and
//! its shortcut (drawn and worded in TipsDialog.qml); this side keeps which
//! tip is on screen and what "Try It" runs, so the tests can read both.

use gio::prelude::*;
use serde_json::json;

use super::Controller;
use crate::settings;

/// Tips opens by itself from this many opens of the window on (P11-T42).
pub const TIPS_FROM: i32 = 3;

/// The tips in the order they are shown: id, the action "Try It" runs and
/// its parameter ("" when the tip has no Try It, because what it shows
/// needs a file chosen first).
pub const TIPS: &[(&str, &str, &str)] = &[
    ("tabs", "win.new-tab", ""),
    ("dual-pane", "win.dual-pane", ""),
    ("find", "win.search", ""),
    ("shelf", "app.shelf", ""),
    ("tidy", "win.tidy", ""),
    ("peek", "", ""),
    ("undo", "", ""),
    ("starred", "win.tool-open", "starred"),
    ("clean", "win.tool-open", "clean"),
    // The power features (P11-T52).
    ("palette", "win.palette", ""),
    ("columns", "win.view-mode", "columns"),
    ("select", "win.select-matching-ask", ""),
    ("archives", "", ""),
    ("tags", "", ""),
    // The optional features (P13): Try It opens Preferences › Optional.
    ("versions", "win.optional-preferences", ""),
    ("plain-search", "win.optional-preferences", ""),
    ("assistants", "win.optional-preferences", ""),
];

impl Controller {
    /// Opens Tips on `id`, or on the first tip when `id` is not one.
    /// Moving between tips calls this again, so the state always says
    /// which tip is on screen.
    pub fn tips(&mut self, id: &str) {
        // Moving between tips keeps how Tips was opened.
        let at_start = self.dialog == "tips" && self.dialog_data["atStart"] == true;
        self.show_tips(id, at_start);
    }

    /// At start-up (P11-T42): from the third open on, Tips shows by itself,
    /// a different tip each time, until "Don't show Tips at start-up" is
    /// ticked. Opened from the menu, Tips has no such box.
    pub fn tips_at_start(&mut self, opens: i32) {
        if opens < TIPS_FROM || !settings::get().boolean("tips-at-start") {
            return;
        }
        let at = (opens - TIPS_FROM) as usize % TIPS.len();
        self.show_tips(TIPS[at].0, true);
    }

    /// The tick box: "true" shows Tips at start-up, "false" stops it.
    pub fn set_tips_at_start(&mut self, on: &str) {
        let _ = settings::get().set_boolean("tips-at-start", on == "true");
        if self.dialog == "tips" {
            self.dialog_data["showAtStart"] = json!(on == "true");
            self.show_dialog("tips");
        }
    }

    /// Ctrl+P, the command palette (P11-T46): every command by name, with
    /// its keys; QML filters as you type and runs the one chosen.
    pub fn palette(&mut self) {
        self.dialog_data = json!({ "commands": crate::actions::palette_json() });
        self.show_dialog("palette");
    }

    fn show_tips(&mut self, id: &str, at_start: bool) {
        let at = TIPS.iter().position(|(t, _, _)| *t == id).unwrap_or(0);
        let tips: Vec<_> = TIPS
            .iter()
            .map(|(id, action, param)| json!({ "id": id, "action": action, "param": param }))
            .collect();
        self.dialog_data = json!({
            "tips": tips, "current": TIPS[at].0, "index": at, "atStart": at_start,
            "showAtStart": settings::get().boolean("tips-at-start"),
        });
        self.show_dialog("tips");
    }
}

#[cfg(test)]
mod tests {
    use super::TIPS;

    #[test]
    fn tip_ids_are_unique_and_try_actions_are_window_or_app_actions() {
        let mut ids: Vec<_> = TIPS.iter().map(|t| t.0).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), TIPS.len());
        for (_, action, param) in TIPS {
            assert!(action.is_empty() || action.starts_with("win.") || action.starts_with("app."));
            assert!(!action.is_empty() || param.is_empty());
        }
    }
}
