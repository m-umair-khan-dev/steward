// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Ghostscript (`gs`): rewrites a PDF with its pictures resampled and
//! recompressed. It converts nothing; tools such as Compress plan its runs.

use std::collections::BTreeSet;
use std::ffi::OsString;
use std::path::Path;

use super::{Engine, EngineInfo, Plan, PlanError, ProgressState, find_program, probe_output};
use crate::format::Format;

pub struct Ghostscript;

impl Engine for Ghostscript {
    fn id(&self) -> &'static str {
        "ghostscript"
    }

    fn probe(&self) -> Option<EngineInfo> {
        let program = find_program("gs")?;
        let version = probe_output(&program, &["--version"])?.trim().to_string();
        // "10.05.1": anything else is not Ghostscript.
        if !version.starts_with(|c: char| c.is_ascii_digit())
            || version.contains(char::is_whitespace)
        {
            return None;
        }
        Some(EngineInfo {
            id: "ghostscript",
            program,
            version,
            features: BTreeSet::new(),
        })
    }

    fn conversions(&self, _info: &EngineInfo) -> Vec<(Format, Format)> {
        Vec::new()
    }

    fn plan(
        &self,
        _info: &EngineInfo,
        _from: Format,
        _to: Format,
        _paths: &super::Paths,
    ) -> Result<Plan, PlanError> {
        Err(PlanError::Unsupported)
    }

    /// Without -dQUIET, gs says "Processing pages 1 through 12." and then
    /// "Page 3" as it starts each page.
    fn progress(&self, line: &str, state: &mut ProgressState) -> Option<f64> {
        if let Some(rest) = line.strip_prefix("Processing pages ") {
            let last = rest.trim_end_matches('.').split_whitespace().last()?;
            state.total_pages = last.parse().ok();
            return Some(0.0);
        }
        let page: f64 = line.strip_prefix("Page ")?.trim().parse().ok()?;
        let total = state.total_pages.filter(|t| *t > 0.0)?;
        // A page is done when the next one starts.
        Some(((page - 1.0) / total).clamp(0.0, 1.0))
    }
}

/// `-sOutputFile=` reads `%d` as a page number, so a `%` in the folder's
/// name is doubled.
pub(crate) fn output_file(path: &Path) -> OsString {
    let mut arg = OsString::from("-sOutputFile=");
    match path.to_str() {
        Some(text) => arg.push(text.replace('%', "%%")),
        // Not UTF-8: no `%` can be found safely, so pass it as it is. The
        // sandbox's /out never has one.
        None => arg.push(path),
    }
    arg
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progress_follows_the_pages() {
        let mut s = ProgressState::default();
        let gs = Ghostscript;
        assert_eq!(gs.progress("Page 1", &mut s), None, "no total yet");
        assert_eq!(
            gs.progress("Processing pages 1 through 4.", &mut s),
            Some(0.0)
        );
        assert_eq!(gs.progress("Page 1", &mut s), Some(0.0));
        assert_eq!(gs.progress("Page 3", &mut s), Some(0.5));
        assert_eq!(gs.progress("GPL Ghostscript 10.05.1", &mut s), None);
    }

    #[test]
    fn a_percent_in_the_folder_is_not_a_page_number() {
        assert_eq!(
            output_file(Path::new("/home/me/100% done/out.pdf")),
            OsString::from("-sOutputFile=/home/me/100%% done/out.pdf")
        );
    }

    #[test]
    fn it_converts_nothing() {
        let info = EngineInfo {
            id: "ghostscript",
            program: "/usr/bin/gs".into(),
            version: "10.05.1".into(),
            features: BTreeSet::new(),
        };
        assert!(Ghostscript.conversions(&info).is_empty());
    }
}
