// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The jobs that differ between operating systems (ADR 0026).
//!
//! Steward is one codebase. The screens (QML), the plans (Tidy, Clean Up),
//! search ranking and translations are shared; only the jobs listed in
//! [`Job`] are done differently on each system. Each system has a file here
//! naming the jobs its build has done so far:
//!
//! - `linux.rs`: all of them (Ubuntu, Debian, Fedora, Arch, … and the Snap
//!   and Flatpak: one Linux, packaged several ways).
//! - `macos.rs`, `windows.rs`: being written. A job moves into the list once
//!   its code is in and tested on that system.
//!
//! The rest of Steward asks [`has`] before it offers something that needs a
//! job, and hides it when the answer is no, as it already does for the Snap
//! and Flatpak (`sandbox::available`, AGENTS.md rule 13).
//!
//! This module only answers questions. A job that changes files (the Trash)
//! is written inside `ops`, like every file change (AGENTS.md rule 10).

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
use linux as this;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
use macos as this;
#[cfg(target_os = "windows")]
mod windows;
#[cfg(target_os = "windows")]
use windows as this;

/// The operating systems Steward is built for, or being ported to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Os {
    Linux,
    MacOs,
    Windows,
}

impl Os {
    /// The system this build is for.
    pub const fn current() -> Os {
        this::OS
    }

    pub fn name(self) -> &'static str {
        match self {
            Os::Linux => "Linux",
            Os::MacOs => "macOS",
            Os::Windows => "Windows",
        }
    }
}

/// A job each system does its own way. The comment on each says where the
/// Linux code is today: the place to start when writing it for another
/// system.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Job {
    /// Move to the Trash and back. Linux: `ops/trash.rs` (FreeDesktop
    /// Trash). macOS: `~/.Trash` through `NSFileManager.trashItem`.
    Trash,
    /// Notice files that change in an open folder. Linux: GIO file monitors
    /// (core `folder.rs`). macOS: FSEvents.
    WatchFolders,
    /// Keep the person's preferences. Linux: GSettings (`data/*.gschema.xml`,
    /// app `settings.rs`). macOS: `NSUserDefaults` or a file in
    /// `~/Library/Application Support`.
    Settings,
    /// Thumbnails of videos and documents. Linux: the system thumbnailers,
    /// run in `bwrap` (app `thumbnails.rs`). macOS: QuickLook.
    Thumbnails,
    /// The search index running in the background. Linux: `steward-indexer`,
    /// started by D-Bus and systemd (`crates/indexer`). macOS: a launchd
    /// agent, or an XPC service.
    BackgroundIndexer,
    /// Earlier copies of a file. Linux: Btrfs and ZFS snapshots
    /// (core `versions.rs`). macOS: Time Machine local snapshots.
    PreviousVersions,
    /// The Shelf's key from anywhere. Linux: a GNOME custom keybinding that
    /// runs `steward shelf` (core `desktop.rs`). macOS: a global hotkey.
    GlobalShortcut,
    /// The icon in the top bar. Linux: StatusNotifierItem over D-Bus (app
    /// `tray.rs`). macOS: an `NSStatusItem` in the menu bar.
    StatusIcon,
    /// Which app opens a file, and opening it. Linux: GIO app info and
    /// `.desktop` files (app `controller.rs`, core `openin.rs`). macOS:
    /// Launch Services.
    OpenWith,
    /// Disks and mounts in the sidebar. Linux: GIO volume monitor (app
    /// `sidebar.rs`). macOS: `/Volumes` and Disk Arbitration.
    Places,
    /// Memory, processor and disk facts (the search model's choice, System
    /// Info, Local Servers). Linux: `/proc` (`sysinfo.rs`, `servers.rs`).
    /// macOS: `sysctl` and `libproc`.
    SystemFacts,
}

impl Job {
    /// Every job, in the order above.
    pub const ALL: [Job; 11] = [
        Job::Trash,
        Job::WatchFolders,
        Job::Settings,
        Job::Thumbnails,
        Job::BackgroundIndexer,
        Job::PreviousVersions,
        Job::GlobalShortcut,
        Job::StatusIcon,
        Job::OpenWith,
        Job::Places,
        Job::SystemFacts,
    ];

    /// A stable name, for logs and tests.
    pub fn id(self) -> &'static str {
        match self {
            Job::Trash => "trash",
            Job::WatchFolders => "watch-folders",
            Job::Settings => "settings",
            Job::Thumbnails => "thumbnails",
            Job::BackgroundIndexer => "background-indexer",
            Job::PreviousVersions => "previous-versions",
            Job::GlobalShortcut => "global-shortcut",
            Job::StatusIcon => "status-icon",
            Job::OpenWith => "open-with",
            Job::Places => "places",
            Job::SystemFacts => "system-facts",
        }
    }
}

/// Whether this build has done `job`.
pub fn has(job: Job) -> bool {
    this::DONE.contains(&job)
}

/// The jobs this build has not done yet: what is left to port.
pub fn missing() -> Vec<Job> {
    Job::ALL.into_iter().filter(|job| !has(*job)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_unique_and_all_is_complete() {
        let mut ids: Vec<_> = Job::ALL.iter().map(|job| job.id()).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), Job::ALL.len());
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn linux_does_every_job() {
        assert_eq!(Os::current(), Os::Linux);
        assert!(missing().is_empty(), "{:?}", missing());
    }
}
