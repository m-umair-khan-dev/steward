// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Steward, a file manager for Ubuntu.

mod actions;
mod app;
mod app_data;
mod bridge;
mod controller;
mod dbus;
mod desktop;
mod file_manager;
mod format;
mod icons;
// The QML module `Pivot.Ui` is registered by code in the pivot-ui crate,
// which must be linked by name (cxx-qt 0.10).
#[cfg(feature = "pivot")]
extern crate pivot_ui;

mod launch;
mod launcher;
mod paths;
#[cfg(feature = "pivot")]
mod pivot;
mod pivot_link;
#[cfg(feature = "observe")]
mod profiling;
mod report;
mod rows;
mod search_provider;
mod settings;
mod sidebar;
mod thumbnails;
mod tint;
mod tray;

use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    // The guard runs before Qt or GLib start, so a refused start creates nothing
    // in the home folder (AGENTS.md rule 4, scenario E0-04).
    let guard_required =
        steward_core::guard::is_required(cfg!(debug_assertions), cfg!(feature = "e2e"), |name| {
            std::env::var(name).ok()
        });
    if guard_required {
        let home = std::env::var_os("HOME").map(PathBuf::from);
        if let Err(error) = steward_core::guard::check(home.as_deref()) {
            eprintln!("steward: {error}");
            return ExitCode::from(2);
        }
    }

    app::run()
}
