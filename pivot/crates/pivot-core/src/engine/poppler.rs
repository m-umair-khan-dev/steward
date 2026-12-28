// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Poppler's `pdftoppm`: PDF pages to JPEG or PNG at 300 DPI. One page gives
//! one picture; several pages give a folder of them. Its `pdftotext`, where
//! installed beside it, gives the text, laid out as on the page; its
//! `pdftohtml -xml` gives each run of text with its place and size, from
//! which Pivot writes Markdown ([`crate::pdf_markdown`]).

use std::collections::BTreeSet;
use std::ffi::OsString;

use super::{
    Engine, EngineInfo, Output, Paths, Plan, PlanError, ProgressState, Step, find_program,
    probe_output,
};
use crate::format::Format;

pub struct Poppler;

const RESULT_DIR: &str = "pages";

/// Poppler's text extractor, found beside `pdftoppm`.
const TEXT: &str = "pdftotext";

/// Poppler's converter whose XML gives text with its place and size.
pub(crate) const HTML: &str = "pdftohtml";

/// The Markdown [`markdown_steps`] leave in the work folder.
pub(crate) const MARKDOWN: &str = "text.md";

/// Steps that leave the PDF's text as Markdown in [`MARKDOWN`]: `pdftohtml`
/// (`program`) reports the text, Pivot writes the Markdown.
pub(crate) fn markdown_steps(program: std::path::PathBuf, paths: &Paths) -> Vec<Step> {
    vec![
        Step::Run {
            program,
            args: vec![
                "-xml".into(),
                // Text only; pictures are not kept.
                "-i".into(),
                "-q".into(),
                "-enc".into(),
                "UTF-8".into(),
                paths.input.as_os_str().to_owned(),
                // pdftohtml adds ".xml".
                paths.out_dir.join("text").into_os_string(),
            ],
        },
        Step::Native(Box::new(|_input, out| {
            let xml = std::fs::read_to_string(out.join("text.xml"))?;
            std::fs::write(
                out.join(MARKDOWN),
                crate::pdf_markdown::from_pdftohtml_xml(&xml),
            )
        })),
    ]
}

impl Engine for Poppler {
    fn id(&self) -> &'static str {
        "poppler"
    }

    fn probe(&self) -> Option<EngineInfo> {
        let program = find_program("pdftoppm")?;
        let text = probe_output(&program, &["-v"])?;
        let version = text
            .lines()
            .find_map(|l| l.strip_prefix("pdftoppm version "))?
            .trim()
            .to_string();
        let mut features = BTreeSet::new();
        for tool in [TEXT, HTML] {
            if program.with_file_name(tool).is_file() {
                features.insert(tool.to_string());
            }
        }
        Some(EngineInfo {
            id: "poppler",
            program,
            version,
            features,
        })
    }

    fn conversions(&self, info: &EngineInfo) -> Vec<(Format, Format)> {
        let mut pairs = vec![(Format::Pdf, Format::Jpeg), (Format::Pdf, Format::Png)];
        if info.features.contains(TEXT) {
            pairs.push((Format::Pdf, Format::Txt));
        }
        if info.features.contains(HTML) {
            pairs.push((Format::Pdf, Format::Md));
        }
        pairs
    }

    fn plan(
        &self,
        info: &EngineInfo,
        from: Format,
        to: Format,
        paths: &Paths,
    ) -> Result<Plan, PlanError> {
        if (from, to) == (Format::Pdf, Format::Txt) && info.features.contains(TEXT) {
            // Columns and tables kept in place; pages apart by form feeds.
            return Ok(Plan {
                steps: vec![Step::Run {
                    program: info.program.with_file_name(TEXT),
                    args: vec![
                        "-layout".into(),
                        "-enc".into(),
                        "UTF-8".into(),
                        paths.input.as_os_str().to_owned(),
                        paths.out_dir.join("out.txt").into_os_string(),
                    ],
                }],
                output: Output::File("out.txt".into()),
            });
        }
        if (from, to) == (Format::Pdf, Format::Md) && info.features.contains(HTML) {
            return Ok(Plan {
                steps: markdown_steps(info.program.with_file_name(HTML), paths),
                output: Output::File(MARKDOWN.into()),
            });
        }
        let kind = match (from, to) {
            (Format::Pdf, Format::Jpeg) => "-jpeg",
            (Format::Pdf, Format::Png) => "-png",
            _ => return Err(PlanError::Unsupported),
        };
        let args = vec![
            OsString::from("-r"),
            OsString::from("300"),
            OsString::from(kind),
            OsString::from("-progress"),
            paths.input.as_os_str().to_owned(),
            paths.out_dir.join(RESULT_DIR).join("page").into_os_string(),
        ];
        Ok(Plan {
            steps: vec![
                Step::MakeDir(RESULT_DIR),
                Step::Run {
                    program: info.program.clone(),
                    args,
                },
            ],
            output: Output::Collect(RESULT_DIR.to_string()),
        })
    }

    /// `-progress` prints "page total file" after each page.
    fn progress(&self, line: &str, _state: &mut ProgressState) -> Option<f64> {
        let mut parts = line.split_whitespace();
        let page: f64 = parts.next()?.parse().ok()?;
        let total: f64 = parts.next()?.parse().ok()?;
        (total > 0.0).then(|| (page / total).clamp(0.0, 1.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progress_per_page() {
        let mut s = ProgressState::default();
        assert_eq!(
            Poppler.progress("2 4 /out/pages/page-2.jpg", &mut s),
            Some(0.5)
        );
        assert_eq!(Poppler.progress("Syntax Error: x", &mut s), None);
    }
}
