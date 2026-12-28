// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tesseract: reads the text in pictures and scanned pages. It converts
//! nothing; Recognize Text plans its runs. The languages it can read are
//! the ones whose data is installed (tesseract-ocr-eng, -deu, …).

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::OnceLock;

use super::{Engine, EngineInfo, Plan, PlanError, find_program, probe_output};
use crate::format::Format;

pub struct Tesseract;

/// Installed languages from `tesseract --list-langs`, "osd" (page layout
/// only) left out.
fn list_langs(program: &Path) -> Vec<String> {
    probe_output(program, &["--list-langs"])
        .map(|text| {
            text.lines()
                .skip_while(|l| !l.starts_with("List of available languages"))
                .skip(1)
                .map(str::trim)
                .filter(|l| !l.is_empty() && *l != "osd" && !l.contains(' '))
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

/// The installed languages, found once. Empty without Tesseract.
pub fn languages() -> &'static [String] {
    static FOUND: OnceLock<Vec<String>> = OnceLock::new();
    FOUND.get_or_init(|| {
        find_program("tesseract")
            .map(|p| list_langs(&p))
            .unwrap_or_default()
    })
}

/// A language's name for people, by its Tesseract code.
pub fn language_name(code: &str) -> &str {
    match code {
        "eng" => "English",
        "deu" => "German",
        "fra" => "French",
        "spa" => "Spanish",
        "ita" => "Italian",
        "por" => "Portuguese",
        "nld" => "Dutch",
        "swe" => "Swedish",
        "dan" => "Danish",
        "nor" => "Norwegian",
        "fin" => "Finnish",
        "pol" => "Polish",
        "ces" => "Czech",
        "tur" => "Turkish",
        "rus" => "Russian",
        "ukr" => "Ukrainian",
        "ell" => "Greek",
        "ara" => "Arabic",
        "heb" => "Hebrew",
        "fas" => "Persian",
        "urd" => "Urdu",
        "hin" => "Hindi",
        "ben" => "Bengali",
        "chi_sim" => "Chinese (Simplified)",
        "chi_tra" => "Chinese (Traditional)",
        "jpn" => "Japanese",
        "kor" => "Korean",
        "vie" => "Vietnamese",
        "tha" => "Thai",
        "ind" => "Indonesian",
        other => other,
    }
}

impl Engine for Tesseract {
    fn id(&self) -> &'static str {
        "tesseract"
    }

    fn probe(&self) -> Option<EngineInfo> {
        let program = find_program("tesseract")?;
        // "tesseract 5.5.0" on the first line.
        let version = probe_output(&program, &["--version"])?
            .lines()
            .find_map(|l| l.strip_prefix("tesseract "))?
            .trim()
            .to_string();
        let features: BTreeSet<String> = list_langs(&program)
            .into_iter()
            .map(|l| format!("lang:{l}"))
            .collect();
        // Nothing to read with: no language installed.
        if features.is_empty() {
            return None;
        }
        Some(EngineInfo {
            id: "tesseract",
            program,
            version,
            features,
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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_for_codes_and_codes_kept_when_unknown() {
        assert_eq!(language_name("deu"), "German");
        assert_eq!(language_name("chi_sim"), "Chinese (Simplified)");
        assert_eq!(language_name("xyz"), "xyz");
    }
}
