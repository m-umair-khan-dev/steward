//! Tips (P11-T41): a short tour of the features people miss, opened from
//! the main menu. Each tip has a looping scene, a few words, the steps and
//! its shortcut (drawn and worded in TipsDialog.qml); this side keeps which
//! tip is on screen and what "Try It" runs, so the tests can read both.

use serde_json::json;

use super::Controller;

/// The tips in the order they are shown: id, the action "Try It" runs and
/// its parameter ("" when the tip has no Try It, because what it shows
/// needs a file chosen first).
pub const TIPS: &[(&str, &str, &str)] = &[
    ("tabs", "win.new-tab", ""),
    ("dual-pane", "win.dual-pane", ""),
    ("find", "win.search", ""),
    ("tidy", "win.tidy", ""),
    ("peek", "", ""),
    ("undo", "", ""),
    ("starred", "win.tool-open", "starred"),
    ("clean", "win.tool-open", "clean"),
];

impl Controller {
    /// Opens Tips on `id`, or on the first tip when `id` is not one.
    /// Moving between tips calls this again, so the state always says
    /// which tip is on screen.
    pub fn tips(&mut self, id: &str) {
        let at = TIPS.iter().position(|(t, _, _)| *t == id).unwrap_or(0);
        let tips: Vec<_> = TIPS
            .iter()
            .map(|(id, action, param)| json!({ "id": id, "action": action, "param": param }))
            .collect();
        self.dialog_data = json!({ "tips": tips, "current": TIPS[at].0, "index": at });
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
