// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! LibreOffice, without a window (`soffice --headless --convert-to`):
//! office files to PDF and between office formats, keeping their layout
//! (pages, fonts, columns, sheets, slides) where Pandoc keeps only the
//! structure. Word 97–2003, Excel and PowerPoint files are read here only.
//!
//! Each run gets its own LibreOffice profile in the work folder, so it never
//! touches the person's profile and never hands the file to a LibreOffice
//! they have open.

use std::collections::BTreeSet;
use std::ffi::OsString;

use super::{Engine, EngineInfo, Output, Paths, Plan, PlanError, Step, find_program, probe_output};
use crate::format::Format::{self, *};

pub struct LibreOffice;

const TEXTS: [Format; 4] = [Docx, Odt, Rtf, Doc];
const SHEETS: [Format; 5] = [Xlsx, Xls, Ods, Csv, Tsv];
const SLIDES: [Format; 3] = [Pptx, Ppt, Odp];

/// What LibreOffice writes for `to`, as `--convert-to` takes it.
fn export(to: Format) -> Option<&'static str> {
    Some(match to {
        Pdf => "pdf",
        Docx => "docx:MS Word 2007 XML",
        Odt => "odt",
        Rtf => "rtf",
        // UTF-8 text.
        Txt => "txt:Text (encoded):UTF8",
        Xlsx => "xlsx:Calc MS Excel 2007 XML",
        Ods => "ods",
        // Comma or tab, double quotes, UTF-8 (76), first line; quotes only
        // where a cell needs them (newer LibreOffice quotes every text cell
        // unless told not to), numbers as shown.
        Csv => "csv:Text - txt - csv (StarCalc):44,34,76,1,,0,false,true,true",
        Tsv => "csv:Text - txt - csv (StarCalc):9,34,76,1,,0,false,true,true",
        Pptx => "pptx:Impress MS PowerPoint 2007 XML",
        Odp => "odp",
        _ => return None,
    })
}

/// The extension LibreOffice gives what it writes for `to`.
fn written_ext(to: Format) -> &'static str {
    if to == Tsv { "csv" } else { to.ext() }
}

impl Engine for LibreOffice {
    fn id(&self) -> &'static str {
        "libreoffice"
    }

    fn probe(&self) -> Option<EngineInfo> {
        let program = find_program("soffice").or_else(|| find_program("libreoffice"))?;
        // "LibreOffice 26.8.2.2 680(Build:2)"
        let version = probe_output(&program, &["--version"])?
            .lines()
            .find_map(|l| l.strip_prefix("LibreOffice "))?
            .split_whitespace()
            .next()?
            .to_string();
        Some(EngineInfo {
            id: "libreoffice",
            program,
            version,
            features: BTreeSet::new(),
        })
    }

    fn conversions(&self, _info: &EngineInfo) -> Vec<(Format, Format)> {
        let mut pairs = Vec::new();
        for from in TEXTS {
            for to in [Pdf, Docx, Odt, Rtf] {
                pairs.push((from, to));
            }
            if from == Doc {
                pairs.push((Doc, Txt));
            }
        }
        for from in SHEETS {
            for to in [Pdf, Xlsx, Ods, Csv, Tsv] {
                // CSV and TSV between themselves are done inside Pivot.
                if !(matches!(from, Csv | Tsv) && matches!(to, Csv | Tsv)) {
                    pairs.push((from, to));
                }
            }
        }
        for from in SLIDES {
            for to in [Pdf, Pptx, Odp] {
                pairs.push((from, to));
            }
        }
        pairs.retain(|(f, t)| f != t);
        pairs
    }

    fn plan(
        &self,
        info: &EngineInfo,
        from: Format,
        to: Format,
        paths: &Paths,
    ) -> Result<Plan, PlanError> {
        if !self.conversions(info).contains(&(from, to)) {
            return Err(PlanError::Unsupported);
        }
        let filter = export(to).ok_or(PlanError::Unsupported)?;
        let stem = paths
            .input
            .file_stem()
            .ok_or(PlanError::Unsupported)?
            .to_string_lossy()
            .into_owned();
        let mut profile = OsString::from("-env:UserInstallation=");
        profile.push(crate::uri::from_path(&paths.out_dir.join("profile")));
        let mut args: Vec<OsString> = vec![
            profile,
            "--headless".into(),
            "--norestore".into(),
            "--nolockcheck".into(),
            "--nodefault".into(),
            "--nologo".into(),
        ];
        // Text tables are read as UTF-8 with their own separator.
        match from {
            Csv => args.push("--infilter=CSV:44,34,76,1".into()),
            Tsv => args.push("--infilter=CSV:9,34,76,1".into()),
            _ => {}
        }
        args.extend([
            "--convert-to".into(),
            filter.into(),
            "--outdir".into(),
            paths.out_dir.join("result").into_os_string(),
            paths.input.as_os_str().to_owned(),
        ]);
        Ok(Plan {
            steps: vec![
                Step::MakeDir("result"),
                Step::Run {
                    program: info.program.clone(),
                    args,
                },
            ],
            output: Output::File(format!("result/{stem}.{}", written_ext(to))),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn info() -> EngineInfo {
        EngineInfo {
            id: "libreoffice",
            program: "/usr/bin/soffice".into(),
            version: "26.8.2.2".into(),
            features: BTreeSet::new(),
        }
    }

    #[test]
    fn office_files_to_pdf_and_between_their_own_kind() {
        let pairs = LibreOffice.conversions(&info());
        for pair in [
            (Docx, Pdf),
            (Doc, Docx),
            (Xls, Xlsx),
            (Csv, Pdf),
            (Ppt, Pptx),
            (Odp, Pdf),
        ] {
            assert!(pairs.contains(&pair), "{pair:?}");
        }
        assert!(!pairs.contains(&(Csv, Tsv)), "done inside Pivot");
        assert!(!pairs.contains(&(Docx, Xlsx)), "a letter is not a sheet");
        assert!(!pairs.iter().any(|(f, t)| f == t));
    }

    #[test]
    fn its_own_profile_and_a_tab_separated_import() {
        let paths = Paths {
            input: Path::new("/in/input.tsv"),
            out_dir: Path::new("/out"),
        };
        let plan = LibreOffice.plan(&info(), Tsv, Xlsx, &paths).unwrap();
        let Step::Run { args, .. } = &plan.steps[1] else {
            panic!("a run")
        };
        let args: Vec<_> = args
            .iter()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        assert_eq!(args[0], "-env:UserInstallation=file:///out/profile");
        assert!(
            args.contains(&"--infilter=CSV:9,34,76,1".into()),
            "{args:?}"
        );
        assert_eq!(args.last().unwrap(), "/in/input.tsv");
        assert!(matches!(&plan.output, Output::File(n) if n == "result/input.xlsx"));
        let tsv = LibreOffice.plan(&info(), Xlsx, Tsv, &paths).unwrap();
        assert!(matches!(&tsv.output, Output::File(n) if n == "result/input.csv"));
    }
}
