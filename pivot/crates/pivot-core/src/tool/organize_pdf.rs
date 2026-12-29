// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Organise PDF: a PDF's pages turned, put in a new order or left out.
//! qpdf moves the pages as they are, so text stays text and pictures keep
//! their quality; a turn is added to whatever turn a page already has.

use std::ffi::OsString;

use super::{Facts, OptionSpec, Options, Tool};
use crate::engine::{EngineInfo, Output, Paths, Plan, PlanError, Step};
use crate::format::Format;

pub struct OrganizePdf;

impl Tool for OrganizePdf {
    fn name(&self) -> &'static str {
        "organize-pdf"
    }
    fn label(&self) -> String {
        "Organize Pages".into()
    }
    fn short_label(&self) -> String {
        "Organize".into()
    }
    fn description(&self) -> String {
        "Turns, reorders or removes this PDF's pages.".into()
    }
    fn icon(&self) -> &'static str {
        "tool:organize-pdf"
    }
    fn order(&self) -> i32 {
        17
    }
    fn suffix(&self) -> &'static str {
        "organized"
    }
    fn output(&self, _from: Format) -> Format {
        Format::Pdf
    }

    fn engines(&self, from: Format) -> &'static [&'static str] {
        if from == Format::Pdf { &["qpdf"] } else { &[] }
    }

    fn supports(&self, from: Format, info: &EngineInfo) -> bool {
        info.id == "qpdf" && from == Format::Pdf
    }

    fn options(&self, _formats: &[Format]) -> Vec<OptionSpec> {
        vec![OptionSpec::pages("order", "Pages")]
    }

    fn plan(
        &self,
        from: Format,
        info: &EngineInfo,
        options: &Options,
        _facts: &Facts,
        paths: &Paths,
    ) -> Result<Plan, PlanError> {
        if !self.supports(from, info) {
            return Err(PlanError::Unsupported);
        }
        let out = paths.out_dir.join("out.pdf");
        let pages = options
            .get("order")
            .and_then(|v| v.as_pages())
            .unwrap_or(&[]);
        let mut args: Vec<OsString> = vec![paths.input.as_os_str().to_owned()];
        if !pages.is_empty() {
            let order = pages
                .iter()
                .map(|c| c.page.to_string())
                .collect::<Vec<_>>()
                .join(",");
            args.extend(["--pages".into(), ".".into(), order.into(), "--".into()]);
            // The turns name pages of the new document, by their new place.
            for (place, choice) in pages.iter().enumerate() {
                if choice.rotate != 0 {
                    args.push(format!("--rotate=+{}:{}", choice.rotate, place + 1).into());
                }
            }
        }
        args.push(out.into_os_string());
        Ok(Plan {
            steps: vec![Step::Run {
                program: info.program.clone(),
                args,
            }],
            output: Output::File("out.pdf".into()),
        })
    }
}
