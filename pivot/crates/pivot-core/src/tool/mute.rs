// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Mute: a silent copy of a video. The pictures (and subtitles) are copied
//! as they are, so nothing is encoded again and it takes moments.

use std::ffi::OsString;

use super::compress::VIDEOS;
use super::{OptionSpec, Options, Tool};
use crate::engine::ffmpeg::file_url;
use crate::engine::{EngineInfo, Output, Paths, Plan, PlanError, Step};
use crate::format::Format;

pub struct Mute;

impl Tool for Mute {
    fn name(&self) -> &'static str {
        "mute"
    }
    fn label(&self) -> String {
        "Remove Sound".into()
    }
    fn short_label(&self) -> String {
        "Mute".into()
    }
    fn description(&self) -> String {
        "Makes a silent copy; the pictures are not changed. The original is kept.".into()
    }
    fn icon(&self) -> &'static str {
        "audio-volume-muted"
    }
    fn order(&self) -> i32 {
        6
    }
    fn suffix(&self) -> &'static str {
        "muted"
    }

    fn engines(&self, from: Format) -> &'static [&'static str] {
        if VIDEOS.contains(&from) {
            &["ffmpeg"]
        } else {
            &[]
        }
    }

    fn supports(&self, from: Format, info: &EngineInfo) -> bool {
        info.id == "ffmpeg" && VIDEOS.contains(&from)
    }

    fn options(&self, _formats: &[Format]) -> Vec<OptionSpec> {
        Vec::new()
    }

    fn plan(
        &self,
        from: Format,
        info: &EngineInfo,
        _options: &Options,
        _facts: &super::Facts,
        paths: &Paths,
    ) -> Result<Plan, PlanError> {
        if !self.supports(from, info) {
            return Err(PlanError::Unsupported);
        }
        let mut args: Vec<OsString> = [
            "-nostdin",
            "-hide_banner",
            "-nostats",
            "-progress",
            "pipe:2",
            "-n",
            "-i",
        ]
        .map(OsString::from)
        .to_vec();
        args.push(file_url(paths.input));
        let mut rest = vec![
            "-map",
            "0:v",
            "-map",
            "0:s?",
            "-c",
            "copy",
            "-an",
            "-map_metadata",
            "0",
        ];
        if matches!(from, Format::Mp4 | Format::Mov) {
            rest.extend(["-movflags", "+faststart"]);
        }
        args.extend(rest.into_iter().map(OsString::from));
        let name = format!("out.{}", from.ext());
        let mut target = OsString::from("file:");
        target.push(paths.out_dir.join(&name));
        args.push(target);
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
    use std::path::Path;

    use super::*;

    #[test]
    fn copies_the_pictures_and_drops_the_sound() {
        let info = EngineInfo {
            id: "ffmpeg",
            program: "/usr/bin/ffmpeg".into(),
            version: "7.1".into(),
            features: Default::default(),
        };
        assert!(Mute.options(&[Format::Mp4]).is_empty());
        assert!(!Mute.supports(Format::Mp3, &info));
        let plan = Mute
            .plan(
                Format::Mkv,
                &info,
                &Options::new(),
                &Default::default(),
                &Paths {
                    input: Path::new("/in/input.mkv"),
                    out_dir: Path::new("/out"),
                },
            )
            .unwrap();
        let Step::Run { args, .. } = &plan.steps[0] else {
            panic!("a command")
        };
        let a: Vec<String> = args.iter().map(|a| a.to_string_lossy().into()).collect();
        assert!(a.windows(2).any(|w| w == ["-c", "copy"]));
        assert!(a.contains(&"-an".to_string()));
        assert_eq!(a.last().unwrap(), "file:/out/out.mkv");
    }
}
