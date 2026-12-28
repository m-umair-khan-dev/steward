// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Pivot's engine (working name). Knows what can be done with a file, and
//! does it without ever overwriting or losing anything.
//!
//! No UI, no Qt, no GIO, and nothing from Steward: the boundary rule in
//! `docs/tangerine-integration/repository-strategy.md`.
//!
//! - [`format`]: what a file is, by its content.
//! - [`matrix`]: which conversions Pivot wants to offer.
//! - [`engine`]: the external programs that do the work, behind a trait.
//! - [`registry`]: what this machine can do, as the capabilities document.
//! - [`sandbox`]: running engines with no network and no home.
//! - [`place`]: putting a finished file in place under a free name.
//! - [`job`]: running one request from start to finish.

#![forbid(unsafe_code)]

pub mod engine;
pub mod format;
pub mod job;
pub mod matrix;
pub mod pdf_markdown;
pub mod place;
pub mod queue;
pub mod registry;
pub mod sandbox;
pub mod subtitles;
pub mod tool;
pub mod uri;

pub use format::Format;
pub use job::{Cancel, JobResult, Request, Runner};
pub use queue::{JobId, JobInfo, JobState, Queue};
pub use registry::{Capabilities, Operation, OperationId};
