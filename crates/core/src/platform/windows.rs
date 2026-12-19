// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Windows: being ported (ADR 0026, docs/porting.md). Add a job to
//! `DONE` in the same pull request that writes and tests it.

use super::{Job, Os};

pub(super) const OS: Os = Os::Windows;

pub(super) const DONE: &[Job] = &[];
