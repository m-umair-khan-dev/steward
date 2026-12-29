// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! FFmpeg: audio, video and GIF, and the simple image formats libvips does
//! not write (BMP). Offers only what this FFmpeg build can encode: builds
//! differ by distribution (patents and licences).

use std::collections::BTreeSet;
use std::ffi::OsString;

use super::{
    Engine, EngineInfo, Output, Paths, Plan, PlanError, ProgressState, Step, find_program, out,
    probe_output,
};
use crate::format::{Family, Format};
use crate::matrix;

pub struct Ffmpeg;

/// Encoders Pivot may use. Probing only looks for these.
const ENCODERS: [&str; 18] = [
    "libx264",
    "mpeg4",
    "libvpx-vp9",
    "wmv2",
    "gif",
    "aac",
    "libmp3lame",
    "flac",
    "libvorbis",
    "libopus",
    "pcm_s16le",
    "pcm_s16be",
    "wmav2",
    "mjpeg",
    "png",
    "bmp",
    "tiff",
    "libwebp",
];

/// Image formats FFmpeg reads well enough to convert a single frame.
const IMAGE_IN: [Format; 5] = [
    Format::Jpeg,
    Format::Png,
    Format::Bmp,
    Format::Tiff,
    Format::Webp,
];

impl Engine for Ffmpeg {
    fn id(&self) -> &'static str {
        "ffmpeg"
    }

    fn probe(&self) -> Option<EngineInfo> {
        let program = find_program("ffmpeg")?;
        let version = probe_output(&program, &["-hide_banner", "-version"])?;
        let version = version
            .lines()
            .next()?
            .split_whitespace()
            .nth(2)?
            .to_string();
        let list = probe_output(&program, &["-hide_banner", "-encoders"])?;
        Some(EngineInfo {
            id: "ffmpeg",
            program,
            version,
            features: encoders_in(&list),
        })
    }

    fn conversions(&self, info: &EngineInfo) -> Vec<(Format, Format)> {
        let mut pairs = Vec::new();
        for from in Format::ALL {
            let readable = match from.family() {
                Family::Video | Family::Audio => true,
                Family::Image => from == Format::Gif || IMAGE_IN.contains(&from),
                _ => false,
            };
            if !readable {
                continue;
            }
            for to in matrix::targets(from) {
                let image_to_image = from.family() == Family::Image && from != Format::Gif;
                if image_to_image && !IMAGE_IN.contains(&to) {
                    continue;
                }
                if args_for(to, from, &info.features).is_some() {
                    pairs.push((from, to));
                }
            }
        }
        pairs
    }

    fn plan(
        &self,
        info: &EngineInfo,
        from: Format,
        to: Format,
        paths: &Paths,
    ) -> Result<Plan, PlanError> {
        let codec = args_for(to, from, &info.features).ok_or(PlanError::Unsupported)?;
        let name = format!("out.{}", to.ext());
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
        args.extend(codec.into_iter().map(OsString::from));
        let mut target = OsString::from("file:");
        target.push(out(paths, &name));
        args.push(target);
        Ok(Plan {
            steps: vec![Step::Run {
                program: info.program.clone(),
                args,
            }],
            output: Output::File(name),
        })
    }

    fn progress(&self, line: &str, state: &mut ProgressState) -> Option<f64> {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("Duration:") {
            state.total_seconds = rest.split(',').next().and_then(|t| clock_seconds(t.trim()));
            return None;
        }
        let micros: f64 = line.strip_prefix("out_time_us=")?.parse().ok()?;
        let total = state.total_seconds.filter(|t| *t > 0.0)?;
        Some((micros / 1e6 / total).clamp(0.0, 1.0))
    }
}

/// `file:` in front, so a name with a colon is never read as a protocol.
pub(crate) fn file_url(path: &std::path::Path) -> OsString {
    let mut s = OsString::from("file:");
    s.push(path);
    s
}

fn encoders_in(list: &str) -> BTreeSet<String> {
    list.lines()
        .filter_map(|l| l.split_whitespace().nth(1))
        .filter(|name| ENCODERS.contains(name))
        .map(str::to_string)
        .collect()
}

/// Codec arguments to make `to`, or `None` when this build lacks an encoder.
fn args_for(to: Format, from: Format, enc: &BTreeSet<String>) -> Option<Vec<String>> {
    let has = |e: &str| enc.contains(e);
    let pick = |a: &str, b: &str| {
        if has(a) {
            Some(a.to_string())
        } else if has(b) {
            Some(b.to_string())
        } else {
            None
        }
    };
    let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    // Video encoders need even sizes; GIFs often have odd ones.
    let even = "scale=trunc(iw/2)*2:trunc(ih/2)*2";
    let h264 = |audio: &str| -> Option<Vec<String>> {
        let video = pick("libx264", "mpeg4")?;
        let mut a = if video == "libx264" {
            s(&["-c:v", "libx264", "-preset", "medium", "-crf", "23"])
        } else {
            s(&["-c:v", "mpeg4", "-q:v", "3"])
        };
        a.extend(s(&["-pix_fmt", "yuv420p", "-vf", even]));
        a.extend(audio_args(audio, enc)?);
        Some(a)
    };
    let audio_only = |codec: &str| -> Option<Vec<String>> {
        let mut a = s(&["-vn"]);
        a.extend(audio_args(codec, enc)?);
        Some(a)
    };
    match to {
        Format::Mp4 | Format::Mov => {
            let mut a = h264("aac")?;
            a.extend(s(&["-movflags", "+faststart"]));
            Some(a)
        }
        Format::Mkv => h264("aac"),
        Format::Webm => {
            if !has("libvpx-vp9") {
                return None;
            }
            let mut a = s(&["-c:v", "libvpx-vp9", "-crf", "32", "-b:v", "0", "-pix_fmt", "yuv420p", "-vf", even]);
            a.extend(audio_args("libopus", enc)?);
            Some(a)
        }
        Format::Avi => {
            if !has("mpeg4") {
                return None;
            }
            let mut a = s(&["-c:v", "mpeg4", "-q:v", "3", "-pix_fmt", "yuv420p", "-vf", even]);
            a.extend(audio_args("libmp3lame", enc)?);
            Some(a)
        }
        Format::Wmv => {
            if !has("wmv2") {
                return None;
            }
            let mut a = s(&["-c:v", "wmv2", "-q:v", "3", "-vf", even]);
            a.extend(audio_args("wmav2", enc)?);
            Some(a)
        }
        Format::Gif if from.family() == Family::Video => has("gif").then(|| {
            s(&[
                "-an",
                "-vf",
                "fps=12,scale='min(640,iw)':-2:flags=lanczos,split[a][b];[a]palettegen[p];[b][p]paletteuse",
                "-loop",
                "0",
            ])
        }),
        Format::Mp3 => audio_only("libmp3lame"),
        Format::M4a => audio_only("aac"),
        Format::Wav => audio_only("pcm_s16le"),
        Format::Flac => audio_only("flac"),
        Format::Ogg => audio_only("libvorbis"),
        Format::Opus => audio_only("libopus"),
        Format::Aiff => audio_only("pcm_s16be"),
        Format::Wma => audio_only("wmav2"),
        Format::Jpeg if from.family() == Family::Image => {
            has("mjpeg").then(|| s(&["-frames:v", "1", "-q:v", "2", "-pix_fmt", "yuvj444p"]))
        }
        Format::Png if from.family() == Family::Image => has("png").then(|| s(&["-frames:v", "1"])),
        Format::Bmp if from.family() == Family::Image => has("bmp").then(|| s(&["-frames:v", "1"])),
        Format::Tiff if from.family() == Family::Image => has("tiff").then(|| s(&["-frames:v", "1"])),
        Format::Webp if from.family() == Family::Image => {
            has("libwebp").then(|| s(&["-frames:v", "1", "-c:v", "libwebp", "-quality", "90"]))
        }
        _ => None,
    }
}

/// Audio codec arguments, with sensible quality. `None` if missing.
fn audio_args(codec: &str, enc: &BTreeSet<String>) -> Option<Vec<String>> {
    if !enc.contains(codec) {
        return None;
    }
    let quality: &[&str] = match codec {
        "libmp3lame" => &["-q:a", "2"],
        "aac" => &["-b:a", "192k"],
        "libvorbis" => &["-q:a", "5"],
        "libopus" => &["-b:a", "128k"],
        "wmav2" => &["-b:a", "192k"],
        _ => &[],
    };
    let mut a = vec!["-c:a".to_string(), codec.to_string()];
    a.extend(quality.iter().map(|q| q.to_string()));
    Some(a)
}

/// "00:01:02.50" in seconds.
fn clock_seconds(text: &str) -> Option<f64> {
    let mut parts = text.split(':').rev();
    let s: f64 = parts.next()?.parse().ok()?;
    let m: f64 = parts
        .next()
        .map(str::parse)
        .transpose()
        .ok()?
        .unwrap_or(0.0);
    let h: f64 = parts
        .next()
        .map(str::parse)
        .transpose()
        .ok()?
        .unwrap_or(0.0);
    Some(h * 3600.0 + m * 60.0 + s)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all_encoders() -> BTreeSet<String> {
        ENCODERS.iter().map(|e| e.to_string()).collect()
    }

    #[test]
    fn finds_only_encoders_pivot_uses() {
        let list = " V....D libx264              libx264 H.264\n A....D aac                  AAC\n V....D a64multi             C64\n";
        let found = encoders_in(list);
        assert_eq!(
            found,
            ["aac", "libx264"].iter().map(|s| s.to_string()).collect()
        );
    }

    #[test]
    fn missing_encoders_remove_targets() {
        let info = EngineInfo {
            id: "ffmpeg",
            program: "/usr/bin/ffmpeg".into(),
            version: "8".into(),
            features: ["aac", "libx264", "pcm_s16le"]
                .iter()
                .map(|s| s.to_string())
                .collect(),
        };
        let pairs = Ffmpeg.conversions(&info);
        assert!(pairs.contains(&(Format::Mov, Format::Mp4)));
        assert!(pairs.contains(&(Format::Flac, Format::Wav)));
        assert!(
            !pairs.contains(&(Format::Wav, Format::Mp3)),
            "no lame, no mp3"
        );
        assert!(
            !pairs.contains(&(Format::Mp4, Format::Webm)),
            "no vp9, no webm"
        );
    }

    #[test]
    fn images_only_to_formats_ffmpeg_writes() {
        let info = EngineInfo {
            id: "ffmpeg",
            program: "/usr/bin/ffmpeg".into(),
            version: "8".into(),
            features: all_encoders(),
        };
        let pairs = Ffmpeg.conversions(&info);
        assert!(pairs.contains(&(Format::Png, Format::Bmp)));
        assert!(!pairs.contains(&(Format::Png, Format::Heic)));
        assert!(
            !pairs.contains(&(Format::Heic, Format::Png)),
            "HEIC is read by libvips"
        );
        assert!(pairs.contains(&(Format::Gif, Format::Mp4)));
    }

    #[test]
    fn plan_never_overwrites_and_guards_names() {
        let info = Ffmpeg.probe_like_test();
        let plan = Ffmpeg
            .plan(
                &info,
                Format::Wav,
                Format::Mp3,
                &Paths {
                    input: "/in/a:b.wav".as_ref(),
                    out_dir: "/out".as_ref(),
                },
            )
            .unwrap();
        let Step::Run { args, .. } = &plan.steps[0] else {
            panic!("expected a command")
        };
        let args: Vec<_> = args
            .iter()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        assert!(args.contains(&"-n".to_string()));
        assert!(args.contains(&"file:/in/a:b.wav".to_string()));
        assert_eq!(args.last().unwrap(), "file:/out/out.mp3");
        assert_eq!(plan.output, Output::File("out.mp3".into()));
    }

    #[test]
    fn progress_from_duration_and_out_time() {
        let mut state = ProgressState::default();
        assert_eq!(
            Ffmpeg.progress("  Duration: 00:00:10.00, start: 0.0", &mut state),
            None
        );
        assert_eq!(
            Ffmpeg.progress("out_time_us=5000000", &mut state),
            Some(0.5)
        );
        assert_eq!(Ffmpeg.progress("out_time_us=N/A", &mut state), None);
        assert_eq!(clock_seconds("01:02:03.5"), Some(3723.5));
    }

    impl Ffmpeg {
        fn probe_like_test(&self) -> EngineInfo {
            EngineInfo {
                id: "ffmpeg",
                program: "/usr/bin/ffmpeg".into(),
                version: "8".into(),
                features: all_encoders(),
            }
        }
    }
}
