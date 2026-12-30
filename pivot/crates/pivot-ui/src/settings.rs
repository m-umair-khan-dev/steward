// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Pivot's own settings, `$XDG_CONFIG_HOME/pivot/settings.json` (PX-T06).
//! A host that embeds Pivot shows them too (Steward's Preferences ›
//! Extensions) and writes the same file, so the choice is one, wherever it
//! is made.
//!
//! `colours`: `"host"` (the default) wears the colours of the program Pivot
//! works in: inside Steward, Steward's; Pivot's own windows follow the look
//! Steward leaves in `$XDG_CONFIG_HOME/steward/appearance.json` while
//! Pivot is turned on there. `"own"` keeps Pivot's own colours everywhere.

use std::path::{Path, PathBuf};

use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Colours {
    Host,
    Own,
}

fn config_dir() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .unwrap_or_else(|| PathBuf::from("."))
}

/// The settings file.
pub fn file() -> PathBuf {
    config_dir().join("pivot").join("settings.json")
}

/// The look Steward leaves for Pivot.
pub fn host_look_file() -> PathBuf {
    config_dir().join("steward").join("appearance.json")
}

pub fn colours_in(path: &Path) -> Colours {
    let value: Option<Value> = std::fs::read(path)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok());
    match value
        .as_ref()
        .and_then(|v| v.get("colours"))
        .and_then(Value::as_str)
    {
        Some("own") => Colours::Own,
        _ => Colours::Host,
    }
}

pub fn colours() -> Colours {
    colours_in(&file())
}

/// The host's look to wear (appearance.schema.json), if Pivot follows its
/// host and the host left one that reads as such.
pub fn host_look_in(settings: &Path, look: &Path) -> Option<String> {
    if colours_in(settings) == Colours::Own {
        return None;
    }
    let text = std::fs::read_to_string(look).ok()?;
    let value: Value = serde_json::from_str(&text).ok()?;
    let schema = value.get("schema")?.as_str()?;
    (schema.starts_with("pivot.appearance/") && value.get("colors").is_some_and(Value::is_object))
        .then_some(text)
}

pub fn host_look() -> Option<String> {
    host_look_in(&file(), &host_look_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("pivot-settings-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    const LOOK: &str = r##"{"schema":"pivot.appearance/1","source":"steward","dark":false,"colors":{"accent":"#77216f"}}"##;

    #[test]
    fn pivot_follows_its_host_unless_told_not_to() {
        let d = dir("follow");
        let (settings, look) = (d.join("settings.json"), d.join("appearance.json"));
        assert_eq!(colours_in(&settings), Colours::Host, "no file: follow");
        assert_eq!(host_look_in(&settings, &look), None, "no look left: none");
        std::fs::write(&look, LOOK).unwrap();
        assert_eq!(host_look_in(&settings, &look).as_deref(), Some(LOOK));
        std::fs::write(&settings, r#"{"colours":"own"}"#).unwrap();
        assert_eq!(colours_in(&settings), Colours::Own);
        assert_eq!(host_look_in(&settings, &look), None, "own colours");
        std::fs::write(&settings, r#"{"colours":"host"}"#).unwrap();
        assert!(host_look_in(&settings, &look).is_some());
    }

    #[test]
    fn a_broken_or_foreign_file_is_not_worn() {
        let d = dir("broken");
        let (settings, look) = (d.join("settings.json"), d.join("appearance.json"));
        std::fs::write(&settings, "not json").unwrap();
        assert_eq!(colours_in(&settings), Colours::Host);
        std::fs::write(&look, r#"{"schema":"something.else/1","colors":{}}"#).unwrap();
        assert_eq!(host_look_in(&settings, &look), None);
        std::fs::write(&look, "{").unwrap();
        assert_eq!(host_look_in(&settings, &look), None);
    }
}
