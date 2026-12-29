// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Pivot inside Steward (PV3): the conversion wheel, Convert… and the Pivot1
//! D-Bus API, with Steward as the host.
//!
//! Pivot runs its engines in its own sandbox and work folders; the finished
//! result is put in place by Steward's ops engine ([`Request::Place`]), so it
//! is journaled and one Undo sends it to the Trash (AGENTS.md rule 10).
//! "Replace original" goes to the Trash the same way.

use std::cell::RefCell;
use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::mpsc;

use gettextrs::gettext;
use gio::prelude::*;
use pivot_core::place::Placer;
use pivot_core::{Queue, Runner};
use steward_core::ops::{JobId, Report, Request};

use crate::{controller, settings};

type Reply = mpsc::Sender<Result<PathBuf, String>>;

thread_local! {
    /// Pivot threads waiting for a request they handed to the ops engine.
    static WAITING: RefCell<HashMap<JobId, Reply>> = RefCell::new(HashMap::new());
    /// Steward's latest look, kept so it can be written when Pivot is turned on.
    static APPEARANCE: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// Sets Pivot's queue up with Steward's placer. Call before the window loads.
pub fn init() {
    let runner = Runner {
        placer: Box::new(StewardPlacer),
        ..Runner::detect()
    };
    pivot_ui::host::set_queue(Queue::with_default_workers(runner));
    pivot_ui::host::on_appearance(|json| {
        APPEARANCE.with(|a| *a.borrow_mut() = Some(json.to_owned()));
        save_appearance();
    });
    settings::get().connect_changed(Some("pivot-enabled"), |_, _| save_appearance());
}

/// Serves Pivot1 on Steward's bus name, at …/steward/Pivot.
pub fn register(connection: &gio::DBusConnection) {
    pivot_ui::service::register_on(
        connection,
        pivot_ui::service::Config {
            path: format!("{}/Pivot", steward_core::APP_OBJECT_PATH),
            host: "steward",
            appearance: || {
                pivot_ui::host::host_appearance()
                    .unwrap_or_else(|| pivot_ui::appearance::current().to_string())
            },
            application: false,
        },
    );
}

/// Steward's look, written for programs that draw Pivot's parts themselves
/// (the GNOME Shell wheel): `$XDG_CONFIG_HOME/steward/appearance.json`.
/// Only while Pivot is on: Steward writes nothing for an extension that is off.
fn save_appearance() {
    if !settings::get().boolean("pivot-enabled") {
        return;
    }
    let Some(json) = APPEARANCE.with(|a| a.borrow().clone()) else {
        return;
    };
    let dir = glib::user_config_dir().join("steward");
    let saved = std::fs::create_dir_all(&dir) // E2-13 allow: Steward's own settings folder
        .and_then(|()| steward_core::ops::save_text(&dir.join("appearance.json"), &json));
    if let Err(error) = saved {
        steward_core::log_warn!("could not save the appearance for Pivot: {error}");
    }
}

/// The selection as URIs, or none when Pivot is off in Preferences.
fn selected_uris() -> Vec<String> {
    if !settings::get().boolean("pivot-enabled") {
        return Vec::new();
    }
    controller::with(|c| c.selected_paths())
        .iter()
        .map(|p| gio::File::for_path(p).uri().to_string())
        .collect()
}

/// Convert… (win.pivot-convert): the wheel for the selection.
pub fn convert_selection() {
    let uris = selected_uris();
    if !uris.is_empty() {
        pivot_ui::host::request_wheel(uris, None, "", Box::new(|_| {}));
    }
}

/// Tools… (win.pivot-tools): the tools wheel for the selection (PV5).
pub fn tools_selection() {
    let uris = selected_uris();
    if !uris.is_empty() {
        pivot_ui::host::request_tools(uris);
    }
}

/// The ops engine finished a job; a Pivot thread may be waiting for it.
pub fn finished(job: JobId, report: &Report) {
    let Some(reply) = WAITING.with(|w| w.borrow_mut().remove(&job)) else {
        return;
    };
    let answer = if report.cancelled {
        Err(gettext("Cancelled"))
    } else if let Some(failure) = report.failed.first() {
        Err(format!("{:?}", failure.reason))
    } else {
        Ok(report.created.first().cloned().unwrap_or_default())
    };
    let _ = reply.send(answer);
}

/// Hands a request to the ops engine on the GUI thread and waits for it.
/// Runs on a Pivot job thread, never on the GUI thread.
fn through_ops(request: Request, summary: String) -> io::Result<PathBuf> {
    let (tx, rx) = mpsc::channel::<Result<PathBuf, String>>();
    glib::MainContext::default().invoke(move || {
        match controller::with(|c| c.submit_job(request, summary)) {
            Some(job) => {
                WAITING.with(|w| w.borrow_mut().insert(job, tx));
            }
            None => {
                let _ = tx.send(Err(gettext("File operations are not available")));
            }
        }
    });
    match rx.recv() {
        Ok(Ok(path)) => Ok(path),
        Ok(Err(message)) => Err(io::Error::other(message)),
        Err(_) => Err(io::Error::other("Steward is closing")),
    }
}

struct StewardPlacer;

impl Placer for StewardPlacer {
    fn place(&self, staged: &Path, folder: &Path, wanted: &str) -> io::Result<PathBuf> {
        // Conversions and tools alike: the job list and Undo name the result.
        let summary = format!("{} “{wanted}”", gettext("Save as"));
        through_ops(
            Request::Place {
                staged: staged.to_path_buf(),
                folder: folder.to_path_buf(),
                name: wanted.to_string(),
            },
            summary,
        )
    }

    fn trash_original(&self, path: &Path) -> io::Result<()> {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let summary = format!("{} “{name}”", gettext("Move to the Trash"));
        through_ops(
            Request::Trash {
                sources: vec![path.to_path_buf()],
            },
            summary,
        )
        .map(|_| ())
    }
}
