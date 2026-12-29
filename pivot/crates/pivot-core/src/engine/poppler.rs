// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Poppler's `pdftoppm`: PDF pages to JPEG or PNG at 300 DPI. One page gives
//! one picture; several pages give a folder of them. Its `pdftotext`, where
//! installed beside it, gives the text, laid out as on the page; its
//! `pdftohtml -xml` gives each run of text with its place and size, from
//! which Pivot writes Markdown ([`crate::pdf_markdown`]).

use std::collections::BTreeSet;
use std::ffi::OsString;
use std::path::PathBuf;

use super::{
    Engine, EngineInfo, Output, Paths, Plan, PlanError, ProgressState, Step, find_program,
    probe_output,
};
use crate::format::Format;

pub struct Poppler;

const RESULT_DIR: &str = "pages";

/// Poppler's text extractor, found beside `pdftoppm`.
const TEXT: &str = "pdftotext";

/// Poppler's cairo renderer, for SVG, and its page counter.
const CAIRO: &str = "pdftocairo";
const INFO: &str = "pdfinfo";

/// A PDF's pages as SVG drawings, one each. SVG holds one page, and how
/// many there are is known only once the file is read, so a fixed script
/// (the files are its arguments, never part of it) asks pdfinfo and draws
/// each page with pdftocairo, inside the sandbox like any engine.
fn svg_plan(info: &EngineInfo, paths: &Paths) -> Plan {
    const SCRIPT: &str = r#"set -eu
pages=$("$1" "$3" | sed -n 's/^Pages: *//p')
i=1
while [ "$i" -le "${pages:-0}" ]; do
  "$2" -svg -f "$i" -l "$i" "$3" "$4/page-$(printf %04d "$i").svg"
  i=$((i + 1))
done"#;
    Plan {
        steps: vec![
            Step::MakeDir(RESULT_DIR),
            Step::Run {
                program: "/usr/bin/sh".into(),
                args: vec![
                    "-c".into(),
                    SCRIPT.into(),
                    "pages".into(),
                    info.program.with_file_name(INFO).into_os_string(),
                    info.program.with_file_name(CAIRO).into_os_string(),
                    paths.input.as_os_str().to_owned(),
                    paths.out_dir.join(RESULT_DIR).into_os_string(),
                ],
            },
        ],
        output: Output::Collect(RESULT_DIR.to_string()),
    }
}

/// Poppler's converter whose XML gives text with its place and size.
pub(crate) const HTML: &str = "pdftohtml";

/// The Markdown [`markdown_steps`] leave in the work folder.
pub(crate) const MARKDOWN: &str = "text.md";

/// Pivot's PDF to Markdown helper, `pivot-pdf-markdown` (pdf_oxide). It
/// finds headings, lists and tables that Pivot's own converter misses
/// (tests/quality/pdf-markdown.md), and runs in the sandbox like any engine.
pub(crate) const HELPER: &str = "pivot-pdf-markdown";

/// Where [`HELPER`] is, if it is installed: beside Pivot's program (and one
/// folder up, for test programs in Cargo's `deps`), in `../libexec/pivot`
/// beside it (`/usr/libexec/pivot`, `~/.local/libexec/pivot`), or on `PATH`.
/// `PIVOT_PDF_MARKDOWN` names another file, or `builtin` for Pivot's own
/// converter.
pub(crate) fn markdown_helper() -> Option<PathBuf> {
    match std::env::var_os("PIVOT_PDF_MARKDOWN") {
        Some(v) if v == "builtin" => return None,
        Some(v) => return Some(PathBuf::from(v)).filter(|p| p.is_file()),
        None => {}
    }
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?;
    let mut places = vec![dir.join(HELPER), dir.join("../libexec/pivot").join(HELPER)];
    if let Some(up) = dir.parent() {
        places.push(up.join(HELPER));
    }
    places
        .into_iter()
        .find(|p| p.is_file())
        .and_then(|p| p.canonicalize().ok())
        .or_else(|| find_program(HELPER))
}

/// Steps that leave the PDF's text as Markdown in [`MARKDOWN`]: by
/// [`HELPER`] where it is installed, else `pdftohtml` (`program`) reports
/// the text and Pivot writes the Markdown.
pub(crate) fn markdown_steps(program: PathBuf, paths: &Paths) -> Vec<Step> {
    markdown_steps_with(markdown_helper(), program, paths)
}

fn markdown_steps_with(helper: Option<PathBuf>, program: PathBuf, paths: &Paths) -> Vec<Step> {
    if let Some(helper) = helper {
        return vec![Step::Run {
            program: helper,
            args: vec![
                paths.input.as_os_str().to_owned(),
                paths.out_dir.join(MARKDOWN).into_os_string(),
            ],
        }];
    }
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
        for tool in [TEXT, HTML, CAIRO, INFO] {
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
        if info.features.contains(CAIRO) && info.features.contains(INFO) {
            pairs.push((Format::Pdf, Format::Svg));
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
        if (from, to) == (Format::Pdf, Format::Svg)
            && info.features.contains(CAIRO)
            && info.features.contains(INFO)
        {
            return Ok(svg_plan(info, paths));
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

    fn program_of(steps: &[Step]) -> Option<&std::path::Path> {
        match steps.first()? {
            Step::Run { program, .. } => Some(program),
            _ => None,
        }
    }

    #[test]
    fn markdown_comes_from_the_helper_when_it_is_installed() {
        let paths = Paths {
            input: std::path::Path::new("/in/a.pdf"),
            out_dir: std::path::Path::new("/out"),
        };
        let helper = PathBuf::from("/usr/libexec/pivot").join(HELPER);
        let steps = markdown_steps_with(Some(helper.clone()), "/usr/bin/pdftohtml".into(), &paths);
        assert_eq!(steps.len(), 1);
        assert_eq!(program_of(&steps), Some(helper.as_path()));
        let Step::Run { args, .. } = &steps[0] else {
            unreachable!()
        };
        assert_eq!(args, &["/in/a.pdf", "/out/text.md"]);

        // Without it, pdftohtml reports the text and Pivot writes Markdown.
        let steps = markdown_steps_with(None, "/usr/bin/pdftohtml".into(), &paths);
        assert_eq!(steps.len(), 2);
        assert_eq!(
            program_of(&steps),
            Some(std::path::Path::new("/usr/bin/pdftohtml"))
        );
        assert!(matches!(steps[1], Step::Native(_)));
    }
}
