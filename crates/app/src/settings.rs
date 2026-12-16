// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Access to the app's GSettings (schema in `data/io.github.m_umair_khan_dev.steward.gschema.xml`).
//!
//! Development and test builds load the schema compiled by build.rs into
//! OUT_DIR, so nothing needs installing. Release builds use the installed schema.

use std::cell::OnceCell;

use steward_core::APP_ID;

thread_local! {
    static SETTINGS: OnceCell<gio::Settings> = const { OnceCell::new() };
}

/// The shared settings object for this thread (the UI thread).
pub fn get() -> gio::Settings {
    SETTINGS.with(|cell| cell.get_or_init(load).clone())
}

fn load() -> gio::Settings {
    #[cfg(any(debug_assertions, feature = "e2e"))]
    {
        let dir = concat!(env!("OUT_DIR"), "/schemas");
        let parent = gio::SettingsSchemaSource::default();
        if let Ok(source) = gio::SettingsSchemaSource::from_directory(dir, parent.as_ref(), false)
            && let Some(schema) = source.lookup(APP_ID, false)
        {
            return gio::Settings::new_full(&schema, None::<&gio::SettingsBackend>, None);
        }
    }
    gio::Settings::new(APP_ID)
}
