// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Steward's engine: everything that is not widgets.
//!
//! This crate must never depend on GTK, so it can be tested headlessly and
//! shared by the app, the indexer and the command-line tool (DESIGN.md §7.1).
//! It uses GLib and GIO for files, mounts and models.

pub mod agents;
pub mod bookmarks;
pub mod clean;
pub mod cli;
pub mod clip;
pub mod desktop;
pub mod dupes;
pub mod entry;
pub mod extract;
pub mod folder;
pub mod gate;
pub mod git;
pub mod guard;
pub mod index;
pub mod kind;
pub mod log;
pub mod markdown;
pub mod meaning;
pub mod natural;
pub mod openin;
pub mod ops;
pub mod packages;
pub mod pattern;
pub mod places;
pub mod plain;
pub mod plan;
pub mod platform;
pub mod recent;
pub mod sandbox;
pub mod servers;
pub mod shelf;
pub mod sort;
pub mod store;
pub mod suggest;
pub mod sysinfo;
pub mod tags;
pub mod tools;
#[cfg(feature = "observe")]
pub mod trace;
pub mod update;
pub mod versions;
pub mod workspace;

pub use entry::{EntryData, FileEntry};
pub use folder::{FolderModel, LoadState};
pub use kind::Kind;

/// The application ID, also used as the D-Bus name.
pub const APP_ID: &str = "io.github.m_umair_khan_dev.steward";

/// The D-Bus object path matching [`APP_ID`].
pub const APP_OBJECT_PATH: &str = "/io/github/m_umair_khan_dev/steward";
