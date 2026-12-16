// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The assistant gate's side of the window (P13-T06 to T08, ADR 0019): the
//! folders assistants may see, kept in the `agent-folders` setting. The
//! gate itself is `steward mcp` (steward_core::gate).

use std::cell::RefCell;
use std::path::{Path, PathBuf};

use gettextrs::gettext;
use gio::prelude::*;
use serde_json::{Value, json};

use steward_core::gate::{self, Activity, Folder, Gate};
use steward_core::ops::{Change, JobId, Report, Request};

use super::{Controller, dirty};
use crate::{dbus, paths, settings};

/// A plan on screen, and the job of an approved one.
#[derive(Default)]
struct Plans {
    pending: Option<(String, Vec<Change>)>,
    running: Option<(String, JobId)>,
}

thread_local! {
    static PLANS: RefCell<Plans> = RefCell::new(Plans::default());
}

fn log(session: &str, outcome: &str, reason: &str) {
    gate::append_log(
        &gate::default_log(),
        &Activity {
            time: glib::real_time() / 1_000_000,
            session: session.to_string(),
            tool: "plan".into(),
            path: String::new(),
            outcome: outcome.into(),
            reason: reason.into(),
        },
    );
}

fn name_of(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// One line of the plan, as the user reads it.
fn change_label(change: &Change) -> String {
    match change {
        Change::Move { from, folder } => format!(
            "{} “{}” {} {}",
            gettext("Move"),
            name_of(from),
            gettext("to"),
            paths::display_path(folder)
        ),
        Change::Rename { path, name } => format!(
            "{} “{}” {} “{}”",
            gettext("Rename"),
            name_of(path),
            gettext("to"),
            name
        ),
        Change::Trash { path } => format!(
            "{} “{}” {}",
            gettext("Move"),
            name_of(path),
            gettext("to the Trash")
        ),
        Change::NewFolder { path } => format!(
            "{} “{}” · {}",
            gettext("New folder"),
            name_of(path),
            path.parent().map(paths::display_path).unwrap_or_default()
        ),
    }
}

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

    /// `steward mcp` sent a plan (D-Bus Assistants1.Propose). It is checked
    /// again here against the current settings, then shown; nothing moves
    /// before Approve.
    pub fn assistant_plan(&mut self, session: &str, plan: &str) {
        let refuse = |why: &str| dbus::plan_answer(&json!({ "approved": false, "refused": why }));
        if !settings::get().boolean("agents-enabled") {
            refuse("the gate is off");
            return;
        }
        let Ok(plan) = serde_json::from_str::<Value>(plan) else {
            refuse("not a plan");
            return;
        };
        let checked = Gate::new(folders(), None, None).read_plan(&plan);
        let changes = match checked {
            Ok(changes) => changes,
            Err(refusal) => {
                log(session, "refused", refusal.id());
                refuse(refusal.message());
                return;
            }
        };
        log(session, "proposed", "");
        self.dialog_data = json!({
            "reason": plan.get("reason").and_then(Value::as_str).unwrap_or(""),
            "changes": changes.iter().map(change_label).collect::<Vec<_>>(),
            "count": changes.len(),
        });
        PLANS.with(|p| p.borrow_mut().pending = Some((session.to_string(), changes)));
        self.show_dialog("assistant-plan");
    }

    /// Approve: the plan runs as one operation; the session's plans share
    /// one Undo.
    pub fn assistant_approve(&mut self) {
        let Some((session, changes)) = PLANS.with(|p| p.borrow_mut().pending.take()) else {
            return;
        };
        log(&session, "approved", "");
        let request = Request::Assist {
            session: session.clone(),
            changes,
        };
        let job = self.submit_job(request, gettext("Changes by an assistant"));
        match job {
            Some(job) => PLANS.with(|p| p.borrow_mut().running = Some((session, job))),
            None => dbus::plan_answer(
                &json!({ "approved": true, "done": 0, "failed": ["not available"] }),
            ),
        }
        self.close_dialog();
    }

    /// Decline (or the dialog closed some other way): nothing changes.
    pub fn assistant_decline(&mut self) {
        if let Some((session, _)) = PLANS.with(|p| p.borrow_mut().pending.take()) {
            log(&session, "declined", "");
            dbus::plan_answer(&json!({ "approved": false }));
        }
        if self.dialog == "assistant-plan" {
            self.close_dialog();
        }
    }

    /// An operation finished: if it was an approved plan, tell the gate.
    pub fn assistant_finished(&mut self, job: JobId, report: &Report) {
        let mine = PLANS.with(|p| {
            let mut p = p.borrow_mut();
            match &p.running {
                Some((_, j)) if *j == job => p.running.take(),
                _ => None,
            }
        });
        if mine.is_some() {
            dbus::plan_answer(&json!({
                "approved": true,
                "done": report.done,
                "failed": report.failed.iter().map(|f| f.path.display().to_string()).collect::<Vec<_>>(),
            }));
        }
    }

    /// The activity page (P13-T08): every request from an assistant,
    /// allowed or refused, and every plan, newest first.
    pub fn assistant_activity(&mut self) {
        let rows: Vec<Value> = gate::read_log(&gate::default_log(), 500)
            .iter()
            .map(|a| {
                let outcome = match a.outcome.as_str() {
                    "allowed" => gettext("Allowed"),
                    "refused" => gettext("Refused"),
                    "proposed" => gettext("Plan shown"),
                    "approved" => gettext("Approved"),
                    "declined" => gettext("Declined"),
                    other => other.to_string(),
                };
                let reason = match a.reason.as_str() {
                    "" => String::new(),
                    "outside" => gettext("outside the shared folders"),
                    "secret" => gettext("a secret file"),
                    "read-only" => gettext("the folder is read-only"),
                    "delete" => gettext("permanent deletion"),
                    "no-window" => gettext("Steward was not open"),
                    "not-found" => gettext("not found"),
                    "not-text" => gettext("not text"),
                    other => other.to_string(),
                };
                json!({
                    "time": crate::format::date(a.time),
                    "tool": a.tool,
                    "path": a.path,
                    "outcome": a.outcome,
                    "label": outcome,
                    "reason": reason,
                    "session": a.session,
                })
            })
            .collect();
        self.dialog_data = json!({ "rows": rows });
        self.show_dialog("assistant-activity");
    }
}
