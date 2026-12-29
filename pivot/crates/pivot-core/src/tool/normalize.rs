// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Normalize: a recording at an even, standard loudness (EBU R128 through
//! FFmpeg's loudnorm): a target loudness, how much it may vary, and a
//! ceiling for peaks. The sample rate is kept.

use std::ffi::OsString;

use super::{Facts, OptionSpec, OptionValue, Options, Tool};
use crate::engine::ffmpeg::file_url;
use crate::engine::{EngineInfo, Output, Paths, Plan, PlanError, Step};
use crate::format::Format;

pub struct Normalize;

/// Recordings Normalize takes, with their encoder settings.
pub(super) fn sound_codec(from: Format) -> Option<&'static [&'static str]> {
    Some(match from {
        Format::Mp3 => &["-c:a", "libmp3lame", "-q:a", "2"],
        Format::M4a => &["-c:a", "aac", "-b:a", "192k"],
        Format::Wav => &["-c:a", "pcm_s16le"],
        Format::Flac => &["-c:a", "flac"],
        Format::Ogg => &["-c:a", "libvorbis", "-q:a", "5"],
        Format::Opus => &["-c:a", "libopus", "-b:a", "128k"],
        _ => return None,
    })
}

/// Runs FFmpeg on one recording with this sound filter; the sample rate is
/// put back (some filters raise it) and details are kept.
pub(super) fn sound_plan(
    from: Format,
    info: &EngineInfo,
    filter: &str,
    sample_rate: u32,
    paths: &Paths,
) -> Result<Plan, PlanError> {
    let codec = sound_codec(from).ok_or(PlanError::Unsupported)?;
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
    args.extend(["-map", "0:a:0", "-af", filter].map(OsString::from));
    args.extend(codec.iter().map(OsString::from));
    // Opus works at 48 kHz whatever it was given.
    if sample_rate > 0 && from != Format::Opus {
        args.extend(["-ar".into(), OsString::from(sample_rate.to_string())]);
    }
    args.extend(["-map_metadata", "0"].map(OsString::from));
    if from == Format::M4a {
        args.extend(["-movflags", "+faststart"].map(OsString::from));
    }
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

/// Whether this FFmpeg can write `from`.
pub(super) fn can_write(from: Format, info: &EngineInfo) -> bool {
    info.id == "ffmpeg" && sound_codec(from).is_some_and(|c| info.features.contains(c[1]))
}

impl Tool for Normalize {
    fn name(&self) -> &'static str {
        "normalize"
    }
    fn label(&self) -> String {
        "Normalize Volume".into()
    }
    fn short_label(&self) -> String {
        "Normalize".into()
    }
    fn description(&self) -> String {
        "Makes a copy at an even, standard loudness, easier to hear. The original is kept.".into()
    }
    fn icon(&self) -> &'static str {
        "audio-volume-high"
    }
    fn order(&self) -> i32 {
        10
    }
    fn suffix(&self) -> &'static str {
        "normalized"
    }
    fn needs_media(&self, _from: Format) -> bool {
        true
    }

    fn engines(&self, from: Format) -> &'static [&'static str] {
        if sound_codec(from).is_some() {
            &["ffmpeg"]
        } else {
            &[]
        }
    }

    fn supports(&self, from: Format, info: &EngineInfo) -> bool {
        can_write(from, info)
    }

    fn options(&self, _formats: &[Format]) -> Vec<OptionSpec> {
        vec![
            OptionSpec::number(
                "loudness",
                "Target loudness",
                (-30.0, -9.0, 1.0),
                "LUFS",
                -16.0,
            ),
            OptionSpec::number("range", "Loudness range", (3.0, 20.0, 1.0), "LU", 11.0),
            OptionSpec::number("peak", "True peak", (-6.0, 0.0, 0.5), "dBTP", -1.5),
        ]
    }

    fn plan(
        &self,
        from: Format,
        info: &EngineInfo,
        options: &Options,
        facts: &Facts,
        paths: &Paths,
    ) -> Result<Plan, PlanError> {
        if !self.supports(from, info) {
            return Err(PlanError::Unsupported);
        }
        let number = |k: &str, d: f64| options.get(k).and_then(OptionValue::as_number).unwrap_or(d);
        let filter = format!(
            "loudnorm=I={}:LRA={}:TP={}",
            number("loudness", -16.0),
            number("range", 11.0),
            number("peak", -1.5)
        );
        let rate = facts.media.first().map_or(0, |m| m.sample_rate);
        sound_plan(from, info, &filter, rate, paths)
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::super::{Media, resolve};
    use super::*;

    #[test]
    fn loudnorm_to_the_targets_at_the_same_rate() {
        let info = EngineInfo {
            id: "ffmpeg",
            program: "/usr/bin/ffmpeg".into(),
            version: "7.1".into(),
            features: ["libmp3lame", "flac"]
                .iter()
                .map(|s| s.to_string())
                .collect(),
        };
        assert!(Normalize.supports(Format::Flac, &info));
        assert!(!Normalize.supports(Format::Ogg, &info));
        assert!(!Normalize.supports(Format::Mp4, &info));
        let given = [("loudness".to_string(), OptionValue::Number(-23.0))].into();
        let options = resolve(&Normalize.options(&[]), &given).unwrap();
        let facts = Facts {
            media: vec![Media {
                audio: true,
                sample_rate: 44100,
                ..Default::default()
            }],
            ..Default::default()
        };
        let plan = Normalize
            .plan(
                Format::Mp3,
                &info,
                &options,
                &facts,
                &Paths {
                    input: Path::new("/in/input.mp3"),
                    out_dir: Path::new("/out"),
                },
            )
            .unwrap();
        let Step::Run { args, .. } = &plan.steps[0] else {
            panic!("a command")
        };
        let a: Vec<String> = args.iter().map(|a| a.to_string_lossy().into()).collect();
        let at = |f: &str| a[a.iter().position(|x| x == f).unwrap() + 1].clone();
        assert_eq!(at("-af"), "loudnorm=I=-23:LRA=11:TP=-1.5");
        assert_eq!(at("-ar"), "44100");
        assert_eq!(at("-c:a"), "libmp3lame");
    }
}
