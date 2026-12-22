// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tidy (P4-T03): plan, show the plan, then run it as one batch.

use std::path::PathBuf;

use gettextrs::{gettext, ngettext};
use gio::prelude::*;
use serde_json::{Value, json};

use steward_core::ops::Request;
use steward_core::plan::{self, Plan, Refusal, SkipReason};

use super::{Controller, Event};
use crate::format;

#[derive(Default, Debug)]
pub struct TidyState {
    plan: Option<(PathBuf, Plan)>,
    /// Why the last folder was not sorted, for the tests.
    refused: Option<Refusal>,
}

/// Each reason a file stays, as a heading and a line saying why.
fn reason(reason: SkipReason) -> (String, String) {
    match reason {
        SkipReason::Link => (
            gettext("Links"),
            gettext("They point to another place. Moved, they could stop working."),
        ),
        SkipReason::OtherOwner => (
            gettext("Belong to another user"),
            gettext("Only their owner can move them."),
        ),
        SkipReason::Open => (
            gettext("Open in another program"),
            gettext("Close them first, then tidy again."),
        ),
        SkipReason::Downloading => (
            gettext("Still downloading"),
            gettext("They can move once the download finishes."),
        ),
        SkipReason::Recent => (
            gettext("Added in the last 2 minutes"),
            gettext("They may still be in use."),
        ),
        SkipReason::Hidden => (
            gettext("Hidden files"),
            gettext("Usually settings an app relies on."),
        ),
    }
}

/// Why a folder is not sorted, as a heading and what it means.
fn refusal_text(refusal: Refusal) -> (String, String) {
    match refusal {
        Refusal::System => (
            gettext("This is a system folder"),
            gettext(
                "Moving its files could stop programs or Ubuntu from working. Tidy sorts your own folders: your home folder and your drives.",
            ),
        ),
        Refusal::Program => (
            gettext("Programs keep their files here"),
            gettext(
                "This folder holds settings or program files, and apps expect them where they are. Tidy sorts your own folders.",
            ),
        ),
        Refusal::ReadOnly => (
            gettext("You can’t change this folder"),
            gettext(
                "You don’t have permission to move files here. It may belong to another user, or be on a drive that is read-only.",
            ),
        ),
    }
}

fn name(path: &std::path::Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

impl Controller {
    /// Ctrl+Shift+O: plan tidying the folder on screen and show the plan.
    pub fn plan_tidy(&mut self) {
        let Some(folder) = self.current().and_then(|f| f.path()) else {
            return;
        };
        if self.in_trash() {
            return;
        }
        self.plan_tidy_in(&folder);
    }

    pub fn plan_tidy_in(&mut self, folder: &std::path::Path) {
        // Tidy moves files for real; not in OneDrive folders (Kind instead).
        if self.cloud_refuses_tidy(folder) {
            return;
        }
        let folder = folder.to_path_buf();
        self.tidy.plan = None;
        self.tidy.refused = plan::refusal(&folder, &glib::home_dir());
        if let Some(refused) = self.tidy.refused {
            let (title, body) = refusal_text(refused);
            self.dialog_data = json!({
                "folder": name(&folder), "state": "refused", "empty": true,
                "refusal": { "title": title, "body": body },
            });
            self.show_dialog("tidy");
            return;
        }
        let plan = match plan::tidy(&folder, plan::now()) {
            Ok(plan) => plan,
            Err(error) => {
                self.emit(Event::Toast(
                    format!("{} {error}", gettext("Cannot tidy this folder:")),
                    false,
                ));
                return;
            }
        };
        let mut groups: Vec<Value> = Vec::new();
        for target in plan.folders() {
            let files: Vec<String> = plan
                .moves
                .iter()
                .filter(|m| m.to.parent() == Some(&target))
                .map(|m| name(&m.from))
                .collect();
            let kind = plan
                .moves
                .iter()
                .find(|m| m.to.parent() == Some(&target))
                .map(|m| m.kind.id())
                .unwrap_or("other");
            groups.push(json!({
                "folder": name(&target), "kind": kind, "count": files.len(),
                "countText": format::files(files.len() as u32),
                "new": plan.new_folders.contains(&target), "files": files,
            }));
        }
        // What stays, grouped by reason, each reason said once.
        let mut reasons: Vec<SkipReason> = plan.skipped.iter().map(|s| s.reason).collect();
        reasons.sort();
        reasons.dedup();
        let staying: Vec<Value> = reasons
            .into_iter()
            .map(|r| {
                let (title, why) = reason(r);
                let files: Vec<String> = plan
                    .skipped
                    .iter()
                    .filter(|s| s.reason == r)
                    .map(|s| match &s.owner {
                        Some(owner) => format!("{} ({owner})", name(&s.path)),
                        None => name(&s.path),
                    })
                    .collect();
                json!({ "title": title, "why": why, "files": files })
            })
            .collect();
        let left = plan.skipped.len() as u32;
        let checked = if left == 0 {
            gettext("Checked: there are no links, hidden files or files in use here.")
        } else {
            ngettext(
                "Checked: {} file stays where it is, so nothing that depends on it breaks.",
                "Checked: {} files stay where they are, so nothing that depends on them breaks.",
                left,
            )
            .replace("{}", &left.to_string())
        };
        let total = plan.moves.len() as u32;
        // The button's words for every count, as cards are unticked.
        let buttons: Vec<String> = (0..=total)
            .map(|n| ngettext("Tidy {} File", "Tidy {} Files", n).replace("{}", &n.to_string()))
            .collect();
        let folders = plan.folders().len() as u32;
        self.dialog_data = json!({
            "folder": name(&folder),
            "state": if plan.is_empty() { "empty" } else { "plan" },
            "empty": plan.is_empty(),
            "summary": if plan.is_empty() {
                gettext("Nothing to tidy: every loose file is already in place.")
            } else {
                format!("{} {} {}. {}", format::files(total), gettext("will move into"),
                        format::folders(folders), gettext("Nothing is deleted, and Undo puts everything back."))
            },
            "project": plan.project,
            "groups": groups,
            "staying": staying,
            "stayingCount": left,
            "checked": checked,
            "buttons": buttons,
        });
        self.tidy.plan = Some((folder, plan));
        self.show_dialog("tidy");
    }

    /// The dialog's Tidy button: runs only the plan that was shown, less
    /// the kind folders unticked there (their names, one per line).
    pub fn run_tidy(&mut self, unticked: &str) {
        if self.dialog != "tidy" {
            return;
        }
        self.close_dialog();
        let Some((folder, plan)) = self.tidy.plan.take() else {
            return;
        };
        if plan.is_empty() {
            return;
        }
        let off: Vec<&str> = unticked.lines().filter(|l| !l.is_empty()).collect();
        let moves: Vec<_> = plan
            .moves
            .iter()
            .filter(|m| {
                !m.to
                    .parent()
                    .is_some_and(|d| off.contains(&name(d).as_str()))
            })
            .map(|m| (m.from.clone(), m.to.clone()))
            .collect();
        if moves.is_empty() {
            return;
        }
        let summary = format!("{} “{}”", gettext("Tidy"), name(&folder));
        self.submit_request(
            Request::Apply {
                kind: "tidy".into(),
                moves,
            },
            summary,
        );
    }

    pub fn cancel_tidy(&mut self) {
        self.tidy.plan = None;
        if self.dialog == "tidy" {
            self.close_dialog();
        }
    }

    #[cfg(feature = "e2e")]
    pub fn tidy_test_json(&self) -> Value {
        match &self.tidy.plan {
            Some((_, plan)) => json!({
                "moves": plan.moves.iter().map(|m| json!({
                    "from": m.from.display().to_string(), "to": m.to.display().to_string(),
                })).collect::<Vec<_>>(),
                "left": plan.skipped.iter().map(|s| json!({
                    "name": name(&s.path), "reason": format!("{:?}", s.reason),
                })).collect::<Vec<_>>(),
                "folders_moved": plan.moves.iter().filter(|m| m.from.is_dir()).count(),
                "project": plan.project,
            }),
            None => match self.tidy.refused {
                Some(refused) => json!({ "refused": format!("{refused:?}") }),
                None => Value::Null,
            },
        }
    }
}
