// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Pivot installed on its own (P14-T116): Convert with Pivot… hands the
//! selection to the installed Pivot, the way other file managers do.
//!
//! Nothing of Pivot is built into Steward for this (the extension plan,
//! ADR 0030): Steward calls `org.freedesktop.Application.Open` on Pivot's
//! bus name, D-Bus starts Pivot if it is not running, and Pivot opens its
//! wheel where the pointer is. Pivot writes the new file next to the
//! original itself; Steward's folder view shows it as it appears.
//!
//! Used when this Steward has no Pivot inside (the release packages); with
//! the `pivot` build feature the wheel runs inside Steward instead.

use std::collections::HashMap;

use gettextrs::gettext;
use gio::prelude::*;

use crate::{controller, settings};

const BUS_NAME: &str = "io.github.m_umair_khan_dev.pivot";
const PATH: &str = "/io/github/m_umair_khan_dev/pivot";
const APPLICATION: &str = "org.freedesktop.Application";

/// Whether Convert with Pivot… can be offered: Pivot's D-Bus service is
/// installed. Pivot built into Steward is offered by `crate::pivot`.
pub fn offered() -> bool {
    controller::pivot_installed()
}

/// Convert with Pivot… (win.pivot-convert in builds without Pivot inside).
pub fn convert_selection() {
    if !settings::get().boolean("pivot-enabled") {
        return;
    }
    if !offered() {
        controller::with(|c| c.toast(&gettext("Pivot is not installed.")));
        return;
    }
    let uris: Vec<String> = controller::with(|c| c.selected_paths())
        .iter()
        .map(|p| gio::File::for_path(p).uri().to_string())
        .collect();
    if !uris.is_empty() {
        open(uris);
    }
}

/// Asks Pivot to open `uris`, which shows its wheel for them.
fn open(uris: Vec<String>) {
    let bus = match gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE) {
        Ok(bus) => bus,
        Err(error) => {
            steward_core::log_warn!("no session bus to reach Pivot: {error}");
            not_answered();
            return;
        }
    };
    let platform_data: HashMap<String, glib::Variant> = HashMap::new();
    bus.call(
        Some(BUS_NAME),
        PATH,
        APPLICATION,
        "Open",
        Some(&(uris, String::new(), platform_data).to_variant()),
        None,
        gio::DBusCallFlags::NONE,
        // Pivot may be started by D-Bus for this call.
        25_000,
        gio::Cancellable::NONE,
        |result| {
            if let Err(error) = result {
                steward_core::log_warn!("Pivot did not take the files: {error}");
                not_answered();
            }
        },
    );
}

fn not_answered() {
    let text = gettext("Pivot did not answer. Try again, or reinstall Pivot.");
    controller::with(|c| c.toast(&text));
}
