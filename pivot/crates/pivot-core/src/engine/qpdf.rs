// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! qpdf: joins, splits, turns and reorders PDF pages without touching their
//! content, so nothing is drawn again and nothing is lost. It converts
//! nothing; tools such as Merge PDFs plan its runs.

use std::collections::BTreeSet;

use super::{Engine, EngineInfo, Plan, PlanError, find_program, probe_output};
use crate::format::Format;

pub struct Qpdf;

impl Engine for Qpdf {
    fn id(&self) -> &'static str {
        "qpdf"
    }

    fn probe(&self) -> Option<EngineInfo> {
        let program = find_program("qpdf")?;
        // "qpdf version 12.2.0" on the first line.
        let version = probe_output(&program, &["--version"])?
            .lines()
            .find_map(|l| l.strip_prefix("qpdf version "))?
            .trim()
            .to_string();
        Some(EngineInfo {
            id: "qpdf",
            program,
            version,
            features: BTreeSet::new(),
        })
    }

    fn conversions(&self, _info: &EngineInfo) -> Vec<(Format, Format)> {
        Vec::new()
    }

    fn plan(
        &self,
        _info: &EngineInfo,
        _from: Format,
        _to: Format,
        _paths: &super::Paths,
    ) -> Result<Plan, PlanError> {
        Err(PlanError::Unsupported)
    }
}
