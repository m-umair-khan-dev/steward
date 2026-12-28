// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Archive PDF: a copy in PDF/A-2b, the form archives and courts ask for.
//! Ghostscript writes it, with fonts embedded and colours in sRGB; the sRGB
//! profile it bundles is named as the output intent, which PDF/A needs.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use super::{Facts, OptionSpec, Options, Tool};
use crate::engine::{EngineInfo, Output, Paths, Plan, PlanError, Step, ghostscript};
use crate::format::Format;

pub struct ArchivePdf;

/// Where Ghostscript's sRGB profile lives, by its version.
fn srgb_profile(info: &EngineInfo) -> Option<PathBuf> {
    [
        PathBuf::from(format!(
            "/usr/share/ghostscript/{}/iccprofiles/srgb.icc",
            info.version
        )),
        PathBuf::from("/usr/share/color/icc/ghostscript/srgb.icc"),
    ]
    .into_iter()
    .find(|p| p.is_file())
}

/// The PostScript that names the output intent, written beside the work.
fn intent(profile: &Path) -> String {
    // A ( or ) or \ in the path would end the PostScript string early.
    let path = profile
        .to_string_lossy()
        .replace('\\', "\\\\")
        .replace('(', "\\(")
        .replace(')', "\\)");
    format!(
        "%!\n\
         [/_objdef {{icc_PDFA}} /type /stream /OBJ pdfmark\n\
         [{{icc_PDFA}} << /N 3 >> /PUT pdfmark\n\
         [{{icc_PDFA}} ({path}) (r) file /PUT pdfmark\n\
         [/_objdef {{OutputIntent_PDFA}} /type /dict /OBJ pdfmark\n\
         [{{OutputIntent_PDFA}} << /Type /OutputIntent /S /GTS_PDFA1 \
         /DestOutputProfile {{icc_PDFA}} /OutputConditionIdentifier (sRGB) >> /PUT pdfmark\n\
         [{{Catalog}} << /OutputIntents [ {{OutputIntent_PDFA}} ] >> /PUT pdfmark\n"
    )
}

impl Tool for ArchivePdf {
    fn name(&self) -> &'static str {
        "archive-pdf"
    }
    fn label(&self) -> String {
        "Save as PDF/A".into()
    }
    fn short_label(&self) -> String {
        "Save".into()
    }
    fn description(&self) -> String {
        "Makes a copy in PDF/A-2b, the form archives keep for the long term.".into()
    }
    fn icon(&self) -> &'static str {
        "tool:archive-pdf"
    }
    fn order(&self) -> i32 {
        18
    }
    fn suffix(&self) -> &'static str {
        "PDF-A"
    }
    fn output(&self, _from: Format) -> Format {
        Format::Pdf
    }

    fn engines(&self, from: Format) -> &'static [&'static str] {
        if from == Format::Pdf {
            &["ghostscript"]
        } else {
            &[]
        }
    }

    fn supports(&self, from: Format, info: &EngineInfo) -> bool {
        info.id == "ghostscript" && from == Format::Pdf && srgb_profile(info).is_some()
    }

    fn options(&self, _formats: &[Format]) -> Vec<OptionSpec> {
        Vec::new()
    }

    fn plan(
        &self,
        from: Format,
        info: &EngineInfo,
        _options: &Options,
        _facts: &Facts,
        paths: &Paths,
    ) -> Result<Plan, PlanError> {
        if !self.supports(from, info) {
            return Err(PlanError::Unsupported);
        }
        let profile = srgb_profile(info).ok_or(PlanError::Unsupported)?;
        let text = intent(&profile);
        let mut read = OsString::from("--permit-file-read=");
        read.push(&profile);
        let mut args: Vec<OsString> = [
            "-sDEVICE=pdfwrite",
            "-dPDFA=2",
            "-dPDFACompatibilityPolicy=1",
            "-sColorConversionStrategy=RGB",
            "-dNOPAUSE",
            "-dBATCH",
            "-dSAFER",
            "-sstdout=%stderr",
        ]
        .map(OsString::from)
        .to_vec();
        args.push(read);
        args.push(ghostscript::output_file(&paths.out_dir.join("out.pdf")));
        args.push(paths.out_dir.join("intent.ps").into_os_string());
        // Everything after -f is a file, even a name that starts with "-".
        args.push("-f".into());
        args.push(paths.input.as_os_str().to_owned());
        Ok(Plan {
            steps: vec![
                Step::Native(Box::new(move |_input, out| {
                    std::fs::write(out.join("intent.ps"), &text)
                })),
                Step::Run {
                    program: info.program.clone(),
                    args,
                },
            ],
            output: Output::File("out.pdf".into()),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_profile_path_cannot_end_the_postscript_string() {
        let text = intent(Path::new("/opt/odd (1)/srgb.icc"));
        assert!(
            text.contains(r"(/opt/odd \(1\)/srgb.icc) (r) file"),
            "{text}"
        );
    }
}
