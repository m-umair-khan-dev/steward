// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Split PDF: a PDF cut into several, a page each or every few pages, in a
//! folder beside it. qpdf copies the pages as they are.

use std::ffi::OsString;

use super::{Facts, OptionSpec, OptionValue, Options, Tool};
use crate::engine::{EngineInfo, Output, Paths, Plan, PlanError, Step};
use crate::format::Format;

pub struct SplitPdf;

const PARTS: &str = "parts";

impl Tool for SplitPdf {
    fn name(&self) -> &'static str {
        "split-pdf"
    }
    fn label(&self) -> String {
        "Split PDF".into()
    }
    fn short_label(&self) -> String {
        "Split".into()
    }
    fn description(&self) -> String {
        "Cuts this PDF into several, a page each or every few pages.".into()
    }
    fn icon(&self) -> &'static str {
        "tool:split-pdf"
    }
    fn order(&self) -> i32 {
        17
    }
    fn suffix(&self) -> &'static str {
        "pages"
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
        vec![
            OptionSpec::choice(
                "by",
                "Split into",
                &[
                    ("page", "A PDF for each page"),
                    ("every", "Every few pages"),
                ],
                "page",
            ),
            OptionSpec::number("pages", "Pages in each", (2.0, 1000.0, 1.0), "", 2.0)
                .when("by", &["every"]),
        ]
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
        let every = options.get("by").and_then(OptionValue::as_text) == Some("every");
        let pages = if every {
            options
                .get("pages")
                .and_then(OptionValue::as_number)
                .unwrap_or(2.0)
                .round()
                .max(1.0) as u32
        } else {
            1
        };
        // qpdf numbers the parts: "page-01.pdf", or "pages-01-02.pdf".
        let name = if pages == 1 { "page.pdf" } else { "pages.pdf" };
        let args: Vec<OsString> = vec![
            format!("--split-pages={pages}").into(),
            paths.input.as_os_str().to_owned(),
            paths.out_dir.join(PARTS).join(name).into_os_string(),
        ];
        Ok(Plan {
            steps: vec![
                Step::MakeDir(PARTS),
                Step::Run {
                    program: info.program.clone(),
                    args,
                },
            ],
            output: Output::Collect(PARTS.into()),
        })
    }
}
