// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! `Pivot.Ui`: Pivot's QML module and its presenter, for the standalone app
//! and for Qt apps that embed Pivot (interfaces/pivot-ui.md).
//!
//! - [`bridge`]: `PivotHost`, the one QObject.
//! - [`host`]: the job queue and requests that need a window, shared with
//!   the app's D-Bus service.
//! - [`wheel`]: which petals, where; plain Rust.
//!
//! Components draw with a `theme` object holding the token names in
//! interfaces/appearance.schema.json (`PivotTheme` is the default), so a host
//! makes Pivot match its own look by passing its own.

pub mod access;
pub mod appearance;
pub mod bridge;
pub mod host;
pub mod reads;
pub mod service;
pub mod settings;
pub mod wheel;
