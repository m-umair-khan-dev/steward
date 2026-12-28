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

use super::{Engine, EngineInfo, Output, Paths, Plan, PlanError, Step, find_program, probe_output};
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

    fn conversions(&self, _info: &EngineInfo) -> Vec<(Format, Format)> {
        DOCUMENTS
            .iter()
            .flat_map(|from| {
                crate::matrix::targets(*from)
                    .into_iter()
                    .filter(|to| writer(*to).is_some())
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
        let (Some(read), Some(write)) = (reader(from), writer(to)) else {
            return Err(PlanError::Unsupported);
        };
        if from == to {
            return Err(PlanError::Unsupported);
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
        args.push(paths.input.as_os_str().to_owned());
        Ok(Plan {
            steps: vec![Step::Run {
                program: info.program.clone(),
                args,
            }],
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
