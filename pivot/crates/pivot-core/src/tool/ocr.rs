// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Recognize Text: the text in a photo of a page, a screenshot or a scanned
//! PDF, read by Tesseract. It gives a searchable PDF (the page as it looks,
//! with the text selectable and found by search) or the text alone. A PDF's
//! pages are drawn at 300 dpi by Poppler first and read as one document.

use std::ffi::OsString;

use super::{Facts, OptionSpec, OptionValue, Options, Tool};
use crate::engine::tesseract::{language_name, languages};
use crate::engine::{EngineInfo, Output, Paths, Plan, PlanError, Step, find_program};
use crate::format::Format;

pub struct Ocr;

const READS: [Format; 6] = [
    Format::Jpeg,
    Format::Png,
    Format::Tiff,
    Format::Bmp,
    Format::Webp,
    Format::Pdf,
];

const PAGES: &str = "pages";

fn wants_text(options: &Options) -> bool {
    options.get("result").and_then(OptionValue::as_text) == Some("text")
}

impl Tool for Ocr {
    fn name(&self) -> &'static str {
        "ocr"
    }
    fn label(&self) -> String {
        "Recognize Text".into()
    }
    fn short_label(&self) -> String {
        "Recognize".into()
    }
    fn description(&self) -> String {
        "Reads the text in a scan or a photo of a page, so it can be searched and copied.".into()
    }
    fn icon(&self) -> &'static str {
        "tool:ocr"
    }
    fn order(&self) -> i32 {
        19
    }
    fn suffix(&self) -> &'static str {
        "searchable"
    }
    fn suffix_for(&self, options: &Options) -> &'static str {
        if wants_text(options) {
            "text"
        } else {
            "searchable"
        }
    }
    fn output(&self, _from: Format) -> Format {
        Format::Pdf
    }
    fn output_for(&self, _from: Format, options: &Options) -> Format {
        if wants_text(options) {
            Format::Txt
        } else {
            Format::Pdf
        }
    }

    fn engines(&self, from: Format) -> &'static [&'static str] {
        if READS.contains(&from) {
            &["tesseract"]
        } else {
            &[]
        }
    }

    fn supports(&self, from: Format, info: &EngineInfo) -> bool {
        info.id == "tesseract"
            && READS.contains(&from)
            && (from != Format::Pdf || find_program("pdftoppm").is_some())
    }

    fn options(&self, _formats: &[Format]) -> Vec<OptionSpec> {
        let installed = languages();
        let mut codes: Vec<&str> = installed.iter().map(String::as_str).collect();
        if codes.is_empty() {
            codes.push("eng");
        }
        let default = if codes.contains(&"eng") {
            "eng"
        } else {
            codes[0]
        };
        let choices: Vec<(&str, &str)> = codes.iter().map(|c| (*c, language_name(c))).collect();
        vec![
            OptionSpec::choice("language", "Language", &choices, default),
            OptionSpec::choice(
                "result",
                "Make",
                &[("pdf", "A searchable PDF"), ("text", "Text only")],
                "pdf",
            ),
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
        let language = options
            .get("language")
            .and_then(OptionValue::as_text)
            .unwrap_or("eng")
            .to_string();
        if !info.features.contains(&format!("lang:{language}")) {
            return Err(PlanError::Unsupported);
        }
        let text = wants_text(options);
        let mut steps = Vec::new();
        let source: OsString = if from == Format::Pdf {
            // Each page as a picture, then a list of them for Tesseract,
            // which reads a list as one document.
            let pdftoppm = find_program("pdftoppm").ok_or(PlanError::Unsupported)?;
            steps.push(Step::MakeDir(PAGES));
            steps.push(Step::Run {
                program: pdftoppm,
                args: vec![
                    "-r".into(),
                    "300".into(),
                    "-png".into(),
                    paths.input.as_os_str().to_owned(),
                    paths.out_dir.join(PAGES).join("page").into_os_string(),
                ],
            });
            // The list holds the paths the engine sees.
            let seen = paths.out_dir.join(PAGES);
            steps.push(Step::Native(Box::new(move |_input, out| {
                let mut names: Vec<String> = std::fs::read_dir(out.join(PAGES))?
                    .filter_map(|e| e.ok())
                    .map(|e| e.file_name().to_string_lossy().into_owned())
                    .filter(|n| n.ends_with(".png"))
                    .collect();
                // pdftoppm pads the numbers, so they sort in page order.
                names.sort();
                let list: String = names
                    .iter()
                    .map(|n| format!("{}\n", seen.join(n).display()))
                    .collect();
                std::fs::write(out.join("pages.txt"), list)
            })));
            paths.out_dir.join("pages.txt").into_os_string()
        } else {
            paths.input.as_os_str().to_owned()
        };
        steps.push(Step::Run {
            program: info.program.clone(),
            args: vec![
                source,
                // Tesseract adds ".pdf" or ".txt".
                paths.out_dir.join("out").into_os_string(),
                "-l".into(),
                language.into(),
                if text { "txt" } else { "pdf" }.into(),
            ],
        });
        Ok(Plan {
            steps,
            output: Output::File(if text { "out.txt" } else { "out.pdf" }.into()),
        })
    }
}
