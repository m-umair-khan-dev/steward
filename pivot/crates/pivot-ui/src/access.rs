// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Which programs may run jobs without showing Pivot's window first
//! (`Run` with `interactive: false`). The person allows each one once, in
//! the window; the answer is kept in `$XDG_CONFIG_HOME/pivot/allowed-apps.json`.

use std::collections::BTreeSet;
use std::io;
use std::path::{Path, PathBuf};

/// The file the answers are kept in.
pub fn file() -> PathBuf {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("pivot").join("allowed-apps.json")
}

fn read(path: &Path) -> BTreeSet<String> {
    std::fs::read(path)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

pub fn is_allowed_in(path: &Path, app: &str) -> bool {
    !app.is_empty() && read(path).contains(app)
}

/// Adds `app`, writing the file whole and then renaming it into place.
pub fn allow_in(path: &Path, app: &str) -> io::Result<()> {
    let mut apps = read(path);
    if !apps.insert(app.to_string()) {
        return Ok(());
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_vec_pretty(&apps)?)?;
    std::fs::rename(&tmp, path)
}

pub fn is_allowed(app: &str) -> bool {
    is_allowed_in(&file(), app)
}

pub fn allow(app: &str) -> io::Result<()> {
    allow_in(&file(), app)
}

/// A name for the program at the other end of a D-Bus call, from its
/// process: the Flatpak or Snap app id when it has one, else the name of
/// its executable. Empty when it cannot be told.
pub fn app_of_pid(pid: u32) -> String {
    let proc = PathBuf::from(format!("/proc/{pid}"));
    if let Ok(info) = std::fs::read_to_string(proc.join("root/.flatpak-info"))
        && let Some(name) = flatpak_name(&info)
    {
        return name;
    }
    if let Ok(cgroup) = std::fs::read_to_string(proc.join("cgroup"))
        && let Some(name) = snap_name(&cgroup)
    {
        return name;
    }
    std::fs::read_link(proc.join("exe"))
        .ok()
        .and_then(|exe| exe.file_name().map(|n| n.to_string_lossy().into_owned()))
        .map(|n| n.trim_end_matches(" (deleted)").to_string())
        .unwrap_or_default()
}

/// Whether the process runs in a Flatpak or a snap (PX-T03). Such a
/// program may see only some of the person's files, so Pivot reads nothing
/// it names for it until the person has allowed it.
pub fn sandboxed_pid(pid: u32) -> bool {
    let proc = PathBuf::from(format!("/proc/{pid}"));
    proc.join("root/.flatpak-info").exists()
        || std::fs::read_to_string(proc.join("cgroup"))
            .ok()
            .and_then(|cgroup| snap_name(&cgroup))
            .is_some()
}

fn flatpak_name(info: &str) -> Option<String> {
    let mut in_app = false;
    for line in info.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_app = line == "[Application]";
        } else if in_app && let Some(name) = line.strip_prefix("name=") {
            return Some(name.trim().to_string()).filter(|n| !n.is_empty());
        }
    }
    None
}

/// `snap.<name>.<app>-….scope` in the process's cgroup.
fn snap_name(cgroup: &str) -> Option<String> {
    cgroup.lines().find_map(|line| {
        let unit = line.rsplit('/').next()?;
        let rest = unit.strip_prefix("snap.")?;
        let name = rest.split('.').next()?;
        (!name.is_empty()).then(|| format!("snap:{name}"))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_app_is_allowed_once_and_stays_allowed() {
        let dir = std::env::temp_dir().join(format!("pivot-access-{}", std::process::id()));
        let path = dir.join("pivot/allowed-apps.json");
        assert!(!is_allowed_in(&path, "steward"));
        allow_in(&path, "steward").unwrap();
        allow_in(&path, "steward").unwrap();
        assert!(is_allowed_in(&path, "steward"));
        assert!(!is_allowed_in(&path, "other"));
        assert!(!is_allowed_in(&path, ""));
        let saved: Vec<String> = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(saved, ["steward"]);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn sandboxed_callers_are_named_by_their_app_id() {
        let info = "[Application]\nname=org.example.Editor\nruntime=x\n[Instance]\nname=no\n";
        assert_eq!(flatpak_name(info).as_deref(), Some("org.example.Editor"));
        let cgroup = "0::/user.slice/user-1000.slice/user@1000.service/app.slice/snap.editor.editor-1234.scope\n";
        assert_eq!(snap_name(cgroup).as_deref(), Some("snap:editor"));
        assert_eq!(
            snap_name("0::/user.slice/app.slice/app-gnome-x.scope"),
            None
        );
    }

    #[test]
    fn this_process_has_a_name() {
        assert!(!app_of_pid(std::process::id()).is_empty());
    }
}
