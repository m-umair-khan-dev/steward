// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Linux: every distribution and package (.deb, Snap, Flatpak). What a
//! sandbox takes away is answered by `sandbox::available`, not here.

use super::{Job, Os};

pub(super) const OS: Os = Os::Linux;

pub(super) const DONE: &[Job] = &Job::ALL;
