// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Trim: one stretch of a video or recording, to the frame. FFmpeg seeks to
//! the start and stops at the end, encoding again so the cut is exact. A
//! recording can also lose the silence at its two ends.

use std::ffi::OsString;

use super::compress::VIDEOS;
use super::{OptionSpec, OptionValue, Options, Span, Tool};
use crate::engine::ffmpeg::file_url;
use crate::engine::{EngineInfo, Output, Paths, Plan, PlanError, Step};
use crate::format::{Family, Format};

pub struct Trim;

/// Recordings Trim takes.
const SOUNDS: [Format; 6] = [
    Format::Mp3,
    Format::M4a,
    Format::Wav,
    Format::Flac,
    Format::Ogg,
    Format::Opus,
];

/// The span option's key; windows draw a timeline for it.
pub const SPAN: &str = "span";

/// Quieter than this is silence.
const SILENCE: &str = "-50dB";

/// Encoder and its settings for a format: picture, then sound.
fn codecs(from: Format) -> (&'static [&'static str], &'static [&'static str]) {
    match from {
        Format::Mp4 | Format::Mov | Format::Mkv => (
            &["-c:v", "libx264", "-preset", "medium", "-crf", "18"],
            &["-c:a", "aac", "-b:a", "192k"],
        ),
        Format::Webm => (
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
        ),
        Format::Mp3 => (&[], &["-c:a", "libmp3lame", "-q:a", "2"]),
        Format::M4a => (&[], &["-c:a", "aac", "-b:a", "192k"]),
        Format::Wav => (&[], &["-c:a", "pcm_s16le"]),
        Format::Flac => (&[], &["-c:a", "flac"]),
        Format::Ogg => (&[], &["-c:a", "libvorbis", "-q:a", "5"]),
        Format::Opus => (&[], &["-c:a", "libopus", "-b:a", "128k"]),
        _ => (&[], &[]),
    }
}

/// The encoders named in `codecs`.
fn encoders(from: Format) -> Vec<&'static str> {
    let (v, a) = codecs(from);
    [v, a]
        .iter()
        .filter_map(|args| {
            args.iter()
                .position(|x| x.starts_with("-c:"))
                .map(|i| args[i + 1])
        })
        .collect()
}

impl Trim {
    fn span(options: &Options) -> Span {
        options
            .get(SPAN)
            .and_then(OptionValue::as_span)
            .unwrap_or(Span::ALL)
    }
    fn silence(options: &Options) -> bool {
        options
            .get("silence")
            .and_then(OptionValue::as_bool)
            .unwrap_or(false)
    }
}

impl Tool for Trim {
    fn name(&self) -> &'static str {
        "trim"
    }
    fn label(&self) -> String {
        "Trim".into()
    }
    fn short_label(&self) -> String {
        "Trim".into()
    }
    fn description(&self) -> String {
        "Makes a copy of the part you choose, cut to the frame. The original is kept.".into()
    }
    fn icon(&self) -> &'static str {
        "edit-cut"
    }
    fn order(&self) -> i32 {
        4
    }
    fn suffix(&self) -> &'static str {
        "trimmed"
    }

    fn check(&self, options: &Options) -> Result<(), String> {
        if Self::span(options).is_all() && !Self::silence(options) {
            return Err("Choose the part to keep".into());
        }
        Ok(())
    }

    fn engines(&self, from: Format) -> &'static [&'static str] {
        if VIDEOS.contains(&from) || SOUNDS.contains(&from) {
            &["ffmpeg"]
        } else {
            &[]
        }
    }

    fn supports(&self, from: Format, info: &EngineInfo) -> bool {
        info.id == "ffmpeg"
            && (VIDEOS.contains(&from) || SOUNDS.contains(&from))
            && encoders(from).iter().all(|e| info.features.contains(*e))
    }

    fn options(&self, formats: &[Format]) -> Vec<OptionSpec> {
        let mut options = vec![OptionSpec::span(SPAN, "Part to keep")];
        // Only recordings: in a video, silence is often wanted.
        if !formats.is_empty() && formats.iter().all(|f| f.family() == Family::Audio) {
            options.push(OptionSpec::toggle(
                "silence",
                "Trim silent ends automatically",
                false,
            ));
        }
        options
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
        let span = Self::span(options);
        let video = from.family() == Family::Video;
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
        // Before the input: a fast seek that, encoding again, is still exact.
        if span.start > 0.0 {
            args.push("-ss".into());
            args.push(seconds(span.start).into());
        }
        if let Some(end) = span.end {
            args.push("-to".into());
            args.push(seconds(end).into());
        }
        args.push("-i".into());
        args.push(file_url(paths.input));

        let (video_codec, audio_codec) = codecs(from);
        let mut rest: Vec<String> = Vec::new();
        let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        if video {
            rest.extend(s(&["-map", "0:v:0", "-map", "0:a?"]));
            rest.extend(s(video_codec));
            rest.extend(s(&["-pix_fmt", "yuv420p"]));
        } else {
            rest.extend(s(&["-map", "0:a:0"]));
        }
        rest.extend(s(audio_codec));
        if !video && Self::silence(options) {
            // Silence off the start, then (backwards) off the end.
            let cut = format!("silenceremove=start_periods=1:start_threshold={SILENCE}");
            rest.extend(s(&["-af", &format!("{cut},areverse,{cut},areverse")]));
        }
        rest.extend(s(&["-map_metadata", "0"]));
        if matches!(from, Format::Mp4 | Format::Mov | Format::M4a) {
            rest.extend(s(&["-movflags", "+faststart"]));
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

/// Seconds as FFmpeg reads them, to the millisecond.
fn seconds(t: f64) -> String {
    format!("{t:.3}")
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;
    use crate::tool::{clock, resolve};

    fn info() -> EngineInfo {
        EngineInfo {
            id: "ffmpeg",
            program: "/usr/bin/ffmpeg".into(),
            version: "7.1".into(),
            features: ["libx264", "aac", "libmp3lame", "flac"]
                .iter()
                .map(|s| s.to_string())
                .collect(),
        }
    }

    fn args(from: Format, set: &[(&str, &str)]) -> Vec<String> {
        let given = set
            .iter()
            .map(|(k, v)| (k.to_string(), OptionValue::parse(v)))
            .collect();
        let options = resolve(&Trim.options(&[from]), &given).unwrap();
        let plan = Trim
            .plan(
                from,
                &info(),
                &options,
                &Default::default(),
                &Paths {
                    input: Path::new("/in/input.x"),
                    out_dir: Path::new("/out"),
                },
            )
            .unwrap();
        match &plan.steps[0] {
            Step::Run { args, .. } => args.iter().map(|a| a.to_string_lossy().into()).collect(),
            _ => panic!("a command"),
        }
    }

    fn after<'a>(a: &'a [String], flag: &str) -> &'a str {
        &a[a.iter().position(|x| x == flag).expect(flag) + 1]
    }

    #[test]
    fn a_video_from_start_to_end_exactly() {
        let a = args(Format::Mp4, &[("span", "1:02.5-1:10")]);
        assert_eq!(after(&a, "-ss"), "62.500");
        assert_eq!(after(&a, "-to"), "70.000");
        assert!(
            a.iter().position(|x| x == "-ss") < a.iter().position(|x| x == "-i"),
            "seek before reading"
        );
        assert_eq!(after(&a, "-c:v"), "libx264");
        assert_eq!(after(&a, "-c:a"), "aac");
        assert_eq!(a.last().unwrap(), "file:/out/out.mp4");
    }

    #[test]
    fn to_the_end_and_from_the_start() {
        let a = args(Format::Mp3, &[("span", "5-")]);
        assert_eq!(after(&a, "-ss"), "5.000");
        assert!(!a.contains(&"-to".to_string()));
        let a = args(Format::Flac, &[("span", "-3")]);
        assert!(!a.contains(&"-ss".to_string()));
        assert_eq!(after(&a, "-to"), "3.000");
        assert_eq!(after(&a, "-c:a"), "flac");
    }

    #[test]
    fn silent_ends_only_for_recordings() {
        let a = args(Format::Mp3, &[("silence", "yes")]);
        assert!(after(&a, "-af").contains("areverse"));
        assert!(
            !Trim
                .options(&[Format::Mp4])
                .iter()
                .any(|o| o.key == "silence")
        );
        assert!(
            !Trim
                .options(&[Format::Mp3, Format::Mp4])
                .iter()
                .any(|o| o.key == "silence")
        );
    }

    #[test]
    fn nothing_to_cut_is_refused_and_bad_spans_too() {
        let o = Trim.options(&[Format::Mp3]);
        let opts = |set: &[(&str, &str)]| {
            resolve(
                &o,
                &set.iter()
                    .map(|(k, v)| (k.to_string(), OptionValue::Text(v.to_string())))
                    .collect(),
            )
        };
        assert!(Trim.check(&opts(&[]).unwrap()).is_err());
        assert!(Trim.check(&opts(&[("silence", "yes")]).unwrap()).is_ok());
        for bad in ["5-2", "x-3", "1:75-2:00", "3", "-1--2"] {
            assert!(opts(&[("span", bad)]).is_err(), "{bad}");
        }
        assert!(opts(&[("span", r#"{"start": 1, "end": 2.5}"#)]).is_ok());
        assert_eq!(clock("1:01:01.5"), Some(3661.5));
    }

    #[test]
    fn missing_encoders_are_not_offered() {
        assert!(Trim.supports(Format::Mp4, &info()));
        assert!(!Trim.supports(Format::Webm, &info()));
        assert!(!Trim.supports(Format::Ogg, &info()));
        assert!(!Trim.supports(Format::Jpeg, &info()));
    }
}
