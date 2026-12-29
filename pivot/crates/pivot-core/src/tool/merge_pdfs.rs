// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Merge PDFs: several PDFs made into one, in the order given. qpdf copies
//! the pages as they are, so text stays text and pictures keep their
//! quality.

use std::ffi::OsString;

use super::{Facts, OptionSpec, Options, Tool};
use crate::engine::{EngineInfo, Output, Paths, Plan, PlanError, Step};
use crate::format::Format;

pub struct MergePdfs;

impl Tool for MergePdfs {
    fn name(&self) -> &'static str {
        "merge-pdfs"
    }
    fn label(&self) -> String {
        "Merge PDFs".into()
    }
    fn short_label(&self) -> String {
        "Merge".into()
    }
    fn description(&self) -> String {
        "Makes one PDF of these, in this order, without changing their pages.".into()
    }
    fn icon(&self) -> &'static str {
        "tool:merge-pdfs"
    }
    fn order(&self) -> i32 {
        16
    }
    fn suffix(&self) -> &'static str {
        "merged"
    }
    fn output(&self, _from: Format) -> Format {
        Format::Pdf
    }
    fn combines(&self) -> bool {
        true
    }
    fn min_inputs(&self) -> usize {
        2
    }

    fn engines(&self, from: Format) -> &'static [&'static str] {
        if from == Format::Pdf { &["qpdf"] } else { &[] }
    }

    fn supports(&self, from: Format, info: &EngineInfo) -> bool {
        info.id == "qpdf" && from == Format::Pdf
    }

    fn options(&self, _formats: &[Format]) -> Vec<OptionSpec> {
        Vec::new()
    }

    fn plan(
        &self,
        from: Format,
        info: &EngineInfo,
        _options: &Options,
        facts: &Facts,
        paths: &Paths,
    ) -> Result<Plan, PlanError> {
        if !self.supports(from, info) || facts.inputs.len() < 2 {
            return Err(PlanError::Unsupported);
        }
        let mut args: Vec<OsString> = vec!["--empty".into(), "--pages".into()];
        args.extend(facts.inputs.iter().map(|p| p.as_os_str().to_owned()));
        args.push("--".into());
        args.push(paths.out_dir.join("out.pdf").into_os_string());
        Ok(Plan {
            steps: vec![Step::Run {
                program: info.program.clone(),
                args,
            }],
            output: Output::File("out.pdf".into()),
        })
    }
}
