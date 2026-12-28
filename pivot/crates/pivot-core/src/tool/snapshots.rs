// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Snapshots: chosen frames of a video as full-size PNG pictures. One frame
//! is saved beside the video; several go in a folder, each named for its
//! time.

use std::ffi::OsString;

use super::compress::VIDEOS;
use super::{OptionSpec, OptionValue, Options, Tool};
use crate::engine::ffmpeg::file_url;
use crate::engine::{EngineInfo, Output, Paths, Plan, PlanError, Step};
use crate::format::Format;

pub struct Snapshots;

/// The times option's key; windows draw a scrubber for it.
pub const TIMES: &str = "times";

const FRAMES: &str = "frames";

impl Snapshots {
    fn times(options: &Options) -> &[f64] {
        options
            .get(TIMES)
            .and_then(OptionValue::as_times)
            .unwrap_or(&[])
    }
}

/// 75.5 → `1m15.50s`, a name every file system takes.
fn stamp(t: f64) -> String {
    let minutes = (t / 60.0).floor();
    let rest = t - minutes * 60.0;
    format!("{minutes}m{rest:05.2}s")
}

impl Tool for Snapshots {
    fn name(&self) -> &'static str {
        "snapshots"
    }
    fn label(&self) -> String {
        "Save Frames".into()
    }
    fn short_label(&self) -> String {
        "Save".into()
    }
    fn description(&self) -> String {
        "Saves the frames you choose as full-size pictures.".into()
    }
    fn icon(&self) -> &'static str {
        "camera-photo"
    }
    fn order(&self) -> i32 {
        7
    }
    fn suffix(&self) -> &'static str {
        "snapshots"
    }
    fn suffix_for(&self, options: &Options) -> &'static str {
        if Self::times(options).len() == 1 {
            "snapshot"
        } else {
            "snapshots"
        }
    }
    fn output(&self, _from: Format) -> Format {
        Format::Png
    }

    fn check(&self, options: &Options) -> Result<(), String> {
        if Self::times(options).is_empty() {
            return Err("Add at least one frame".into());
        }
        Ok(())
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
        vec![OptionSpec::times(TIMES, "Frames")]
    }

    fn plan(
        &self,
        from: Format,
        info: &EngineInfo,
        options: &Options,
        _facts: &super::Facts,
        paths: &Paths,
    ) -> Result<Plan, PlanError> {
        if !self.supports(from, info) {
            return Err(PlanError::Unsupported);
        }
        let times = Self::times(options);
        let mut steps = vec![Step::MakeDir(FRAMES)];
        for (i, t) in times.iter().enumerate() {
            let mut args: Vec<OsString> = ["-nostdin", "-hide_banner", "-nostats", "-n", "-ss"]
                .map(OsString::from)
                .to_vec();
            args.push(format!("{t:.3}").into());
            args.push("-i".into());
            args.push(file_url(paths.input));
            args.extend(
                [
                    "-map",
                    "0:v:0",
                    "-frames:v",
                    "1",
                    "-update",
                    "1",
                    "-c:v",
                    "png",
                ]
                .map(OsString::from),
            );
            let mut target = OsString::from("file:");
            target.push(paths.out_dir.join(FRAMES).join(format!(
                "{:02} at {}.png",
                i + 1,
                stamp(*t)
            )));
            args.push(target);
            steps.push(Step::Run {
                program: info.program.clone(),
                args,
            });
        }
        Ok(Plan {
            steps,
            output: Output::Collect(FRAMES.into()),
        })
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;
    use crate::tool::resolve;

    #[test]
    fn one_command_per_frame_into_a_folder() {
        let info = EngineInfo {
            id: "ffmpeg",
            program: "/usr/bin/ffmpeg".into(),
            version: "7.1".into(),
            features: Default::default(),
        };
        let given = [(TIMES.to_string(), OptionValue::Text("75.5, 0:01, 1".into()))].into();
        let options = resolve(&Snapshots.options(&[]), &given).unwrap();
        assert_eq!(Snapshots::times(&options), [1.0, 75.5], "sorted, once each");
        assert_eq!(Snapshots.suffix_for(&options), "snapshots");
        let plan = Snapshots
            .plan(
                Format::Mp4,
                &info,
                &options,
                &Default::default(),
                &Paths {
                    input: Path::new("/in/input.mp4"),
                    out_dir: Path::new("/out"),
                },
            )
            .unwrap();
        assert_eq!(plan.steps.len(), 3);
        let Step::Run { args, .. } = &plan.steps[2] else {
            panic!("a command")
        };
        let a: Vec<String> = args.iter().map(|a| a.to_string_lossy().into()).collect();
        assert_eq!(a[a.iter().position(|x| x == "-ss").unwrap() + 1], "75.500");
        assert_eq!(a.last().unwrap(), "file:/out/frames/02 at 1m15.50s.png");
        assert!(
            Snapshots
                .check(&resolve(&Snapshots.options(&[]), &Options::new()).unwrap())
                .is_err()
        );
    }
}
