// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! What to do at launch (P6-T06, P7-T10): the command line and the desktop
//! file's actions. Steward runs once per session; a second launch hands its
//! request to the running window over D-Bus (org.gtk.Actions) and exits.
//! The commands themselves are in `steward_core::cli`.

use std::cell::{Cell, RefCell};

pub use steward_core::cli::Request;

thread_local! {
    static STARTUP: RefCell<Vec<Request>> = const { RefCell::new(Vec::new()) };
    static SECONDARY: Cell<bool> = const { Cell::new(false) };
}

/// A second window (P11-T47): "Move Tab to New Window", or New Window
/// while Steward runs. It is a Steward of its own that shows one window
/// and leaves the session's services (the bus name, OneDrive sync, the
/// tray, answering other apps, the welcome) to the first one.
pub fn set_secondary(on: bool) {
    SECONDARY.with(|s| s.set(on));
}

pub fn secondary() -> bool {
    SECONDARY.with(Cell::get)
}

/// Opens `uri` in a new window: starts a second Steward on it.
pub fn open_window(uri: &str) {
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    match std::process::Command::new(exe)
        .arg("--separate-window")
        .arg(uri)
        .spawn()
    {
        // Waited for on a thread, so it leaves no zombie when it closes.
        Ok(mut child) => {
            std::thread::spawn(move || {
                let _ = child.wait();
            });
        }
        Err(error) => steward_core::log_info!("could not open a new window: {error}"),
    }
}

/// Remembers what to do once the window is up.
pub fn set_startup(requests: Vec<Request>) {
    STARTUP.with(|s| *s.borrow_mut() = requests);
}

/// Runs the remembered requests (after the controller has started).
pub fn run_startup() {
    let requests = STARTUP.with(|s| std::mem::take(&mut *s.borrow_mut()));
    for request in requests {
        crate::actions::activate(
            &format!("{}.{}", request.scope, request.name),
            request.param.as_deref().unwrap_or(""),
        );
    }
}
