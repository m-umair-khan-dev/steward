// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Pandoc: documents between Word, OpenDocument, RTF, EPUB, Markdown, HTML
//! and plain text, keeping headings, lists, tables, links and emphasis.
//! Pictures inside are kept where the target can hold them (Word,
//! OpenDocument, EPUB, HTML). Its own `--sandbox`, which stops a document
//! from reading other files or the network, is used where it works: Debian
//! and Ubuntu build Pandoc with its templates outside the program, and
//! there `--sandbox` cannot write Word, OpenDocument or EPUB. Pivot's own
//! sandbox (no home folder, no network) holds it either way.

use std::collections::BTreeSet;
use std::ffi::OsString;

use super::{
    Engine, EngineInfo, Output, Paths, Plan, PlanError, Step, find_program, poppler, probe_output,
};
use crate::format::Format;

pub struct Pandoc;

/// Pandoc's own sandbox works in this build.
const SANDBOX: &str = "sandbox";

const DOCUMENTS: [Format; 6] = [
    Format::Docx,
    Format::Odt,
    Format::Rtf,
    Format::Epub,
    Format::Md,
    Format::Html,
];

/// Pandoc's reader for `f`.
fn reader(f: Format) -> Option<&'static str> {
    Some(match f {
        Format::Docx => "docx",
        Format::Odt => "odt",
        Format::Rtf => "rtf",
        Format::Epub => "epub",
        Format::Md => "markdown",
        Format::Html => "html",
        _ => return None,
    })
}

/// Pandoc's writer for `f`. Markdown is GitHub's, which most programs read.
fn writer(f: Format) -> Option<&'static str> {
    Some(match f {
        Format::Docx => "docx",
        Format::Odt => "odt",
        Format::Rtf => "rtf",
        Format::Epub => "epub3",
        Format::Md => "gfm",
        Format::Html => "html5",
        Format::Txt => "plain",
        _ => return None,
    })
}

impl Engine for Pandoc {
    fn id(&self) -> &'static str {
        "pandoc"
    }

    fn probe(&self) -> Option<EngineInfo> {
        let program = find_program("pandoc")?;
        // "pandoc 3.11" on the first line.
        let version = probe_output(&program, &["--version"])?
            .lines()
            .next()?
            .strip_prefix("pandoc ")?
            .trim()
            .to_string();
        let mut features = BTreeSet::new();
        // A PDF's text, as Markdown, goes on to the other formats.
        if find_program(poppler::HTML).is_some() {
            features.insert(poppler::HTML.to_string());
        }
        // Our own arguments and an empty document; no user file.
        let tried = probe_output(
            &program,
            &[
                "--sandbox",
                "--from",
                "markdown",
                "--to",
                "docx",
                "--output",
                "/dev/null",
            ],
        )?;
        if !tried.contains("Could not find data file") {
            features.insert(SANDBOX.to_string());
        }
        Some(EngineInfo {
            id: "pandoc",
            program,
            version,
            features,
        })
    }

    fn conversions(&self, info: &EngineInfo) -> Vec<(Format, Format)> {
        let from_pdf = info.features.contains(poppler::HTML).then_some(Format::Pdf);
        DOCUMENTS
            .iter()
            .chain(from_pdf.iter())
            .flat_map(|from| {
                crate::matrix::targets(*from)
                    .into_iter()
                    .filter(|to| writer(*to).is_some())
                    // Poppler gives a PDF's Markdown and text itself.
                    .filter(move |to| {
                        !(*from == Format::Pdf && matches!(to, Format::Md | Format::Txt))
                    })
                    .map(move |to| (*from, to))
            })
            .collect()
    }

    fn plan(
        &self,
        info: &EngineInfo,
        from: Format,
        to: Format,
        paths: &Paths,
    ) -> Result<Plan, PlanError> {
        let pdf = from == Format::Pdf && info.features.contains(poppler::HTML);
        let read = if pdf { Some("markdown") } else { reader(from) };
        let (Some(read), Some(write)) = (read, writer(to)) else {
            return Err(PlanError::Unsupported);
        };
        if from == to || (pdf && matches!(to, Format::Md | Format::Txt)) {
            return Err(PlanError::Unsupported);
        }
        let mut steps = Vec::new();
        let mut input = paths.input.as_os_str().to_owned();
        if pdf {
            let program = find_program(poppler::HTML).ok_or(PlanError::Unsupported)?;
            steps = poppler::markdown_steps(program, paths);
            input = paths.out_dir.join(poppler::MARKDOWN).into_os_string();
        }
        let name = format!("out.{}", to.ext());
        let mut args: Vec<OsString> = Vec::new();
        if info.features.contains(SANDBOX) {
            args.push("--sandbox".into());
        }
        args.extend([
            "--standalone".into(),
            "--from".into(),
            read.into(),
            "--to".into(),
            write.into(),
        ]);
        if to == Format::Html {
            // One file: pictures go inside it.
            args.push("--embed-resources".into());
        }
        args.push("--output".into());
        args.push(paths.out_dir.join(&name).into_os_string());
        // Everything after "--" is a file, even a name that starts with "-".
        args.push("--".into());
        args.push(input);
        steps.push(Step::Run {
            program: info.program.clone(),
            args,
        });
        Ok(Plan {
            steps,
            output: Output::File(name),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info() -> EngineInfo {
        EngineInfo {
            id: "pandoc",
            program: "/usr/bin/pandoc".into(),
            version: "3.11".into(),
            features: [SANDBOX.to_string()].into(),
        }
    }

    #[test]
    fn every_document_to_every_other_and_text_but_not_pdf() {
        let pairs = Pandoc.conversions(&info());
        assert!(pairs.contains(&(Format::Docx, Format::Md)));
        assert!(pairs.contains(&(Format::Md, Format::Docx)));
        assert!(pairs.contains(&(Format::Html, Format::Txt)));
        assert!(!pairs.iter().any(|(f, t)| f == t));
        // A PDF needs LibreOffice (or LaTeX, which Pivot does not use).
        assert!(!pairs.iter().any(|(_, t)| *t == Format::Pdf));
    }

    #[test]
    fn markdown_is_githubs_and_html_one_file() {
        let paths = Paths {
            input: std::path::Path::new("/in/input.docx"),
            out_dir: std::path::Path::new("/out"),
        };
        let plan = Pandoc
            .plan(&info(), Format::Docx, Format::Html, &paths)
            .unwrap();
        let Step::Run { args, .. } = &plan.steps[0] else {
            panic!("a run")
        };
        let args: Vec<_> = args
            .iter()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        assert!(args.contains(&"--embed-resources".into()), "{args:?}");
        assert!(args.contains(&"--sandbox".into()));
        assert_eq!(args.last().unwrap(), "/in/input.docx");
        let md = Pandoc
            .plan(&info(), Format::Docx, Format::Md, &paths)
            .unwrap();
        let Step::Run { args, .. } = &md.steps[0] else {
            panic!("a run")
        };
        assert!(args.iter().any(|a| a == "gfm"));
    }
}
