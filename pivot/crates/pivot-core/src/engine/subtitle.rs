// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Subtitles, converted inside Pivot ([`crate::subtitles`]): small,
//! well-specified text formats, parsed in memory-safe Rust.

use std::collections::BTreeSet;
use std::path::Path;

use super::{Engine, EngineInfo, Output, Paths, Plan, PlanError, Step};
use crate::format::Format;
use crate::subtitles;

pub struct Subtitles;

const MAX_BYTES: u64 = 16 * 1024 * 1024;

impl Engine for Subtitles {
    fn id(&self) -> &'static str {
        "subtitles"
    }

    fn probe(&self) -> Option<EngineInfo> {
        Some(EngineInfo {
            id: "subtitles",
            program: Default::default(),
            version: env!("CARGO_PKG_VERSION").to_string(),
            features: BTreeSet::new(),
        })
    }

    fn conversions(&self, _info: &EngineInfo) -> Vec<(Format, Format)> {
        vec![
            (Format::Srt, Format::Vtt),
            (Format::Srt, Format::Txt),
            (Format::Vtt, Format::Srt),
            (Format::Vtt, Format::Txt),
        ]
    }

    fn plan(
        &self,
        _info: &EngineInfo,
        from: Format,
        to: Format,
        _paths: &Paths,
    ) -> Result<Plan, PlanError> {
        let step: fn(&Path, &Path) -> std::io::Result<()> = match (from, to) {
            (Format::Srt, Format::Vtt) | (Format::Vtt, Format::Vtt) => {
                |i, o| convert(i, o, "out.vtt", subtitles::to_vtt)
            }
            (Format::Srt | Format::Vtt, Format::Srt) => {
                |i, o| convert(i, o, "out.srt", subtitles::to_srt)
            }
            (Format::Srt | Format::Vtt, Format::Txt) => {
                |i, o| convert(i, o, "out.txt", subtitles::to_text)
            }
            _ => return Err(PlanError::Unsupported),
        };
        Ok(Plan {
            steps: vec![Step::Native(Box::new(step))],
            output: Output::File(format!("out.{}", to.ext())),
        })
    }
}

fn convert(
    input: &Path,
    out_dir: &Path,
    name: &str,
    write: fn(&[subtitles::Cue]) -> String,
) -> std::io::Result<()> {
    if std::fs::metadata(input)?.len() > MAX_BYTES {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "subtitle file too large",
        ));
    }
    let text = String::from_utf8_lossy(&std::fs::read(input)?).into_owned();
    let cues = subtitles::parse(&text);
    if cues.is_empty() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "no subtitles found",
        ));
    }
    std::fs::write(out_dir.join(name), write(&cues))
}
