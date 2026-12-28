// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Speed: a slower or faster copy of a video. Its sound keeps its pitch
//! (FFmpeg's atempo, chained where one step is not enough); a silent video
//! works the same.

use std::ffi::OsString;

use super::compress::VIDEOS;
use super::{OptionSpec, OptionValue, Options, Tool};
use crate::engine::ffmpeg::file_url;
use crate::engine::{EngineInfo, Output, Paths, Plan, PlanError, Step};
use crate::format::Format;

pub struct Speed;

/// The speeds offered, as the window's marks show them.
const SPEEDS: [(&str, &str, &str); 7] = [
    ("0.25", "0.25× (much slower)", "speed 0.25x"),
    ("0.5", "0.5× (half speed)", "speed 0.5x"),
    ("0.75", "0.75×", "speed 0.75x"),
    ("1.25", "1.25×", "speed 1.25x"),
    ("1.5", "1.5×", "speed 1.5x"),
    ("2", "2× (double speed)", "speed 2x"),
    ("4", "4× (much faster)", "speed 4x"),
];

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

impl Speed {
    fn factor(options: &Options) -> &'static str {
        let given = options
            .get("speed")
            .and_then(OptionValue::as_text)
            .unwrap_or("2");
        SPEEDS
            .iter()
            .find(|(v, _, _)| *v == given)
            .map_or("2", |(v, _, _)| v)
    }
}

/// atempo steps that multiply to `factor`, each between 0.5 and 2, which
/// every FFmpeg accepts.
fn tempo_steps(mut factor: f64) -> Vec<String> {
    let mut steps = Vec::new();
    while factor > 2.0 {
        steps.push("atempo=2".to_string());
        factor /= 2.0;
    }
    while factor < 0.5 {
        steps.push("atempo=0.5".to_string());
        factor /= 0.5;
    }
    if (factor - 1.0).abs() > 1e-9 {
        steps.push(format!("atempo={factor}"));
    }
    steps
}

impl Tool for Speed {
    fn name(&self) -> &'static str {
        "speed"
    }
    fn label(&self) -> String {
        "Change Speed".into()
    }
    fn short_label(&self) -> String {
        "Speed".into()
    }
    fn description(&self) -> String {
        "Makes a slower or faster copy. The sound keeps its pitch. The original is kept.".into()
    }
    fn icon(&self) -> &'static str {
        "media-seek-forward"
    }
    fn order(&self) -> i32 {
        5
    }
    fn suffix(&self) -> &'static str {
        "speed"
    }
    fn suffix_for(&self, options: &Options) -> &'static str {
        let factor = Self::factor(options);
        SPEEDS
            .iter()
            .find(|(v, _, _)| *v == factor)
            .map_or("speed", |(_, _, s)| s)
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
        let choices: Vec<(&str, &str)> = SPEEDS.iter().map(|(v, l, _)| (*v, *l)).collect();
        vec![OptionSpec::choice("speed", "Speed", &choices, "2")]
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
        let factor_text = Self::factor(options);
        let factor: f64 = factor_text.parse().map_err(|_| PlanError::Unsupported)?;
        let (video_codec, audio_codec) = codecs(from);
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
        let mut rest: Vec<String> = ["-map", "0:v:0", "-map", "0:a?"].map(String::from).to_vec();
        rest.extend(video_codec.iter().map(|s| s.to_string()));
        rest.extend(audio_codec.iter().map(|s| s.to_string()));
        rest.push("-pix_fmt".into());
        rest.push("yuv420p".into());
        rest.push("-filter:v".into());
        rest.push(format!("setpts=PTS/{factor_text}"));
        // Ignored when there is no sound.
        rest.push("-filter:a".into());
        rest.push(tempo_steps(factor).join(","));
        rest.extend(["-map_metadata", "0"].map(String::from));
        if matches!(from, Format::Mp4 | Format::Mov) {
            rest.extend(["-movflags", "+faststart"].map(String::from));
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
    use crate::tool::resolve;

    fn args(set: &[(&str, &str)]) -> Vec<String> {
        let info = EngineInfo {
            id: "ffmpeg",
            program: "/usr/bin/ffmpeg".into(),
            version: "7.1".into(),
            features: ["libx264", "aac"].iter().map(|s| s.to_string()).collect(),
        };
        let given = set
            .iter()
            .map(|(k, v)| (k.to_string(), OptionValue::parse(v)))
            .collect();
        let options = resolve(&Speed.options(&[Format::Mp4]), &given).unwrap();
        match &Speed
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
            .unwrap()
            .steps[0]
        {
            Step::Run { args, .. } => args.iter().map(|a| a.to_string_lossy().into()).collect(),
            _ => panic!("a command"),
        }
    }

    fn after<'a>(a: &'a [String], flag: &str) -> &'a str {
        &a[a.iter().position(|x| x == flag).expect(flag) + 1]
    }

    #[test]
    fn faster_pictures_and_sound_at_its_pitch() {
        let a = args(&[]);
        assert_eq!(after(&a, "-filter:v"), "setpts=PTS/2");
        assert_eq!(after(&a, "-filter:a"), "atempo=2");
        let a = args(&[("speed", "0.25")]);
        assert_eq!(after(&a, "-filter:v"), "setpts=PTS/0.25");
        assert_eq!(after(&a, "-filter:a"), "atempo=0.5,atempo=0.5");
        let a = args(&[("speed", "4")]);
        assert_eq!(after(&a, "-filter:a"), "atempo=2,atempo=2");
        assert_eq!(
            after(&args(&[("speed", "0.75")]), "-filter:a"),
            "atempo=0.75"
        );
    }

    #[test]
    fn the_name_says_the_speed() {
        let o = |v: &str| {
            resolve(
                &Speed.options(&[]),
                &[("speed".to_string(), OptionValue::parse(v))].into(),
            )
            .unwrap()
        };
        assert_eq!(Speed.suffix_for(&o("1.5")), "speed 1.5x");
        assert_eq!(Speed.suffix_for(&o("2")), "speed 2x");
        assert!(
            resolve(
                &Speed.options(&[]),
                &[("speed".to_string(), OptionValue::parse("3"))].into()
            )
            .is_err()
        );
    }
}
