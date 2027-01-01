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
    static ACTIVATION: RefCell<String> = const { RefCell::new(String::new()) };
}

/// A second launch passed on its launcher's activation token (P14-T102).
/// Qt reads `XDG_ACTIVATION_TOKEN` when the window next asks to be
/// activated (Qt 6.4 and later), hands it to the compositor and clears it;
/// the shell then ends the launch's busy pointer and gives the window the
/// focus.
#[allow(unsafe_code)]
pub fn take_activation_token(token: &str) {
    if token.is_empty() {
        return;
    }
    // SAFETY: setenv races with getenv on other threads. This runs on the
    // main thread, as an action, and Qt itself sets and clears this same
    // variable from the main thread; the variable is read nowhere else.
    if let Err(error) = unsafe { glib::setenv("XDG_ACTIVATION_TOKEN", token, true) } {
        steward_core::log_info!("could not keep the launch's activation token: {error}");
        return;
    }
    ACTIVATION.with(|a| *a.borrow_mut() = token.to_string());
}

/// For the tests: the last token passed on, and whether Qt has not used it yet.
#[cfg(feature = "e2e")]
pub fn activation_json() -> serde_json::Value {
    serde_json::json!({
        "received": ACTIVATION.with(|a| a.borrow().clone()),
        "pending": std::env::var_os("XDG_ACTIVATION_TOKEN").is_some_and(|t| !t.is_empty()),
    })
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
        // A token from this Steward's own launch is not the new window's.
        .env_remove("XDG_ACTIVATION_TOKEN")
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
