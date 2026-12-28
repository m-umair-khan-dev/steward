// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Split: a video cut at chosen points into sections; any section can be
//! removed. The kept sections are saved as separate clips (in a folder when
//! there are several) or joined into one video. Sections are named by where
//! they start: 0 for the first, then each cut.

use std::ffi::OsString;

use super::compress::VIDEOS;
use super::{OptionSpec, OptionValue, Options, Tool};
use crate::engine::ffmpeg::file_url;
use crate::engine::{EngineInfo, Output, Paths, Plan, PlanError, Step};
use crate::format::Format;

pub struct Split;

/// The cuts option's key; windows draw split points for it.
pub const CUTS: &str = "cuts";
/// Sections removed, each by the time it starts.
pub const REMOVED: &str = "removed";

const CLIPS: &str = "clips";

fn codecs(from: Format) -> (&'static [&'static str], &'static [&'static str]) {
    if from == Format::Webm {
        (
            &[
                "-c:v",
                "libvpx-vp9",
                "-crf",
                "30",
                "-b:v",
                "0",
                "-row-mt",
                "1",
            ],
            &["-c:a", "libopus", "-b:a", "128k"],
        )
    } else {
        (
            &["-c:v", "libx264", "-preset", "medium", "-crf", "18"],
            &["-c:a", "aac", "-b:a", "192k"],
        )
    }
}

impl Split {
    fn list<'a>(options: &'a Options, key: &str) -> &'a [f64] {
        options
            .get(key)
            .and_then(OptionValue::as_times)
            .unwrap_or(&[])
    }
    fn joined(options: &Options) -> bool {
        options.get("result").and_then(OptionValue::as_text) == Some("join")
    }
    /// The kept sections, each from its start to the next cut (`None`: the end).
    fn kept(options: &Options) -> Vec<(f64, Option<f64>)> {
        let cuts: Vec<f64> = Self::list(options, CUTS)
            .iter()
            .copied()
            .filter(|c| *c > 0.0005)
            .collect();
        let removed = Self::list(options, REMOVED);
        let starts = std::iter::once(0.0).chain(cuts.iter().copied());
        let ends = cuts.iter().copied().map(Some).chain(std::iter::once(None));
        starts
            .zip(ends)
            .filter(|(start, _)| !removed.iter().any(|r| (r - start).abs() < 0.001))
            .collect()
    }
}

impl Tool for Split {
    fn name(&self) -> &'static str {
        "split"
    }
    fn label(&self) -> String {
        "Split Video".into()
    }
    fn short_label(&self) -> String {
        "Split".into()
    }
    fn description(&self) -> String {
        "Cuts a video into clips, or removes parts and joins the rest. The original is kept.".into()
    }
    fn icon(&self) -> &'static str {
        "edit-cut"
    }
    fn order(&self) -> i32 {
        8
    }
    fn suffix(&self) -> &'static str {
        "clips"
    }
    fn suffix_for(&self, options: &Options) -> &'static str {
        if Self::joined(options) {
            "edited"
        } else if Self::kept(options).len() == 1 {
            "clip"
        } else {
            "clips"
        }
    }

    fn check(&self, options: &Options) -> Result<(), String> {
        let kept = Self::kept(options);
        if kept.is_empty() {
            return Err("Keep at least one part".into());
        }
        let cut = !Self::list(options, CUTS).is_empty();
        let removed = !Self::list(options, REMOVED).is_empty();
        if Self::joined(options) && !removed {
            return Err("Remove a part to join the rest".into());
        }
        if !cut {
            return Err("Add a split point".into());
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
        let (v, a) = codecs(from);
        info.id == "ffmpeg"
            && VIDEOS.contains(&from)
            && info.features.contains(v[1])
            && info.features.contains(a[1])
    }

    fn options(&self, _formats: &[Format]) -> Vec<OptionSpec> {
        vec![
            OptionSpec::times(CUTS, "Split points"),
            OptionSpec::times(REMOVED, "Removed parts"),
            OptionSpec::choice(
                "result",
                "Save as",
                &[
                    ("clips", "Separate clips"),
                    ("join", "One video of the kept parts"),
                ],
                "clips",
            ),
        ]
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
        let kept = Self::kept(options);
        let (video_codec, audio_codec) = codecs(from);
        let start = |extra: &[String]| {
            let mut args: Vec<OsString> = [
                "-nostdin",
                "-hide_banner",
                "-nostats",
                "-progress",
                "pipe:2",
                "-n",
            ]
            .map(OsString::from)
            .to_vec();
            args.extend(extra.iter().map(OsString::from));
            args.push("-i".into());
            args.push(file_url(paths.input));
            args
        };
        let finish = |args: &mut Vec<OsString>, extra: Vec<String>, target: &std::path::Path| {
            args.extend(["-map", "0:v:0", "-map", "0:a?"].map(OsString::from));
            args.extend(video_codec.iter().map(OsString::from));
            args.extend(audio_codec.iter().map(OsString::from));
            args.extend(["-pix_fmt", "yuv420p"].map(OsString::from));
            args.extend(extra.into_iter().map(OsString::from));
            args.extend(["-map_metadata", "0"].map(OsString::from));
            if matches!(from, Format::Mp4 | Format::Mov) {
                args.extend(["-movflags", "+faststart"].map(OsString::from));
            }
            let mut out = OsString::from("file:");
            out.push(target);
            args.push(out);
        };
        let ext = from.ext();

        if Self::joined(options) {
            // One pass: keep the frames and samples inside the kept parts,
            // then close the gaps.
            let inside: Vec<String> = kept
                .iter()
                .map(|(a, b)| format!("between(t,{a:.3},{:.3})", b.unwrap_or(86_400.0)))
                .collect();
            let inside = inside.join("+");
            let mut args = start(&[]);
            let name = format!("out.{ext}");
            finish(
                &mut args,
                vec![
                    "-filter:v".into(),
                    format!("select='{inside}',setpts=N/FRAME_RATE/TB"),
                    // Ignored when there is no sound.
                    "-filter:a".into(),
                    format!("aselect='{inside}',asetpts=N/SR/TB"),
                ],
                &paths.out_dir.join(&name),
            );
            return Ok(Plan {
                steps: vec![Step::Run {
                    program: info.program.clone(),
                    args,
                }],
                output: Output::File(name),
            });
        }

        let mut steps = vec![Step::MakeDir(CLIPS)];
        for (i, (a, b)) in kept.iter().enumerate() {
            let mut seek = Vec::new();
            if *a > 0.0 {
                seek.extend(["-ss".to_string(), format!("{a:.3}")]);
            }
            if let Some(b) = b {
                seek.extend(["-to".to_string(), format!("{b:.3}")]);
            }
            let mut args = start(&seek);
            finish(
                &mut args,
                Vec::new(),
                &paths
                    .out_dir
                    .join(CLIPS)
                    .join(format!("clip {}.{ext}", i + 1)),
            );
            steps.push(Step::Run {
                program: info.program.clone(),
                args,
            });
        }
        Ok(Plan {
            steps,
            output: Output::Collect(CLIPS.into()),
        })
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;
    use crate::tool::resolve;

    fn options(set: &[(&str, &str)]) -> Options {
        let given = set
            .iter()
            .map(|(k, v)| (k.to_string(), OptionValue::Text(v.to_string())))
            .collect();
        resolve(&Split.options(&[]), &given).unwrap()
    }

    fn steps(set: &[(&str, &str)]) -> Vec<Vec<String>> {
        let info = EngineInfo {
            id: "ffmpeg",
            program: "/usr/bin/ffmpeg".into(),
            version: "7.1".into(),
            features: ["libx264", "aac"].iter().map(|s| s.to_string()).collect(),
        };
        Split
            .plan(
                Format::Mp4,
                &info,
                &options(set),
                &Default::default(),
                &Paths {
                    input: Path::new("/in/input.mp4"),
                    out_dir: Path::new("/out"),
                },
            )
            .unwrap()
            .steps
            .iter()
            .filter_map(|s| match s {
                Step::Run { args, .. } => {
                    Some(args.iter().map(|a| a.to_string_lossy().into()).collect())
                }
                _ => None,
            })
            .collect()
    }

    #[test]
    fn sections_between_cuts_minus_the_removed() {
        let o = options(&[("cuts", "2,5"), ("removed", "2")]);
        assert_eq!(Split::kept(&o), [(0.0, Some(2.0)), (5.0, None)]);
        let s = steps(&[("cuts", "2,5"), ("removed", "2")]);
        assert_eq!(s.len(), 2);
        assert!(!s[0].contains(&"-ss".to_string()));
        assert_eq!(
            s[0][s[0].iter().position(|x| x == "-to").unwrap() + 1],
            "2.000"
        );
        assert_eq!(
            s[1][s[1].iter().position(|x| x == "-ss").unwrap() + 1],
            "5.000"
        );
        assert_eq!(s[1].last().unwrap(), "file:/out/clips/clip 2.mp4");
        assert_eq!(Split.suffix_for(&o), "clips");
    }

    #[test]
    fn joined_keeps_the_parts_in_one_pass() {
        let s = steps(&[("cuts", "2,5"), ("removed", "2"), ("result", "join")]);
        assert_eq!(s.len(), 1);
        let vf = &s[0][s[0].iter().position(|x| x == "-filter:v").unwrap() + 1];
        assert_eq!(
            vf,
            "select='between(t,0.000,2.000)+between(t,5.000,86400.000)',setpts=N/FRAME_RATE/TB"
        );
        assert_eq!(s[0].last().unwrap(), "file:/out/out.mp4");
    }

    #[test]
    fn something_must_be_cut_and_something_kept() {
        assert!(Split.check(&options(&[])).is_err());
        assert!(Split.check(&options(&[("cuts", "2")])).is_ok());
        assert!(
            Split
                .check(&options(&[("cuts", "2"), ("result", "join")]))
                .is_err()
        );
        assert!(
            Split
                .check(&options(&[("cuts", "2"), ("removed", "0,2")]))
                .is_err()
        );
        assert_eq!(
            Split.suffix_for(&options(&[("cuts", "2"), ("removed", "0")])),
            "clip"
        );
    }
}
