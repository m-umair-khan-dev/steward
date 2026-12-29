// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Join: several videos one after another, in the order given. MP4, MOV,
//! MKV and WebM mix; the first video is the canvas: the others are fitted
//! inside its size (bars where the shape differs) at its frame rate. A
//! video without sound gets silence for its length, so the sound stays in
//! step.

use std::ffi::OsString;

use super::compress::VIDEOS;
use super::{Facts, OptionSpec, Options, Tool};
use crate::engine::ffmpeg::file_url;
use crate::engine::{EngineInfo, Output, Paths, Plan, PlanError, Step};
use crate::format::Format;

pub struct Join;

fn codecs(to: Format) -> (&'static [&'static str], &'static [&'static str]) {
    if to == Format::Webm {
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

/// The filter graph: each video fitted to the canvas, each sound (or a
/// silence as long as its video) made alike, then all joined.
fn graph(media: &[super::Media]) -> Option<(String, bool)> {
    let first = media.first()?;
    let even = |n: u32| (n / 2 * 2).max(2);
    let (w, h) = (even(first.width), even(first.height));
    let fps = if first.fps > 0.0 { first.fps } else { 30.0 };
    let sound = media.iter().any(|m| m.audio);
    let mut parts = Vec::new();
    let mut joined = String::new();
    for (i, m) in media.iter().enumerate() {
        if !m.video {
            return None;
        }
        parts.push(format!(
            "[{i}:v:0]scale={w}:{h}:force_original_aspect_ratio=decrease,\
             pad={w}:{h}:(ow-iw)/2:(oh-ih)/2,setsar=1,fps={fps},format=yuv420p[v{i}]"
        ));
        joined.push_str(&format!("[v{i}]"));
        if sound {
            if m.audio {
                parts.push(format!(
                    "[{i}:a:0]aformat=sample_rates=48000:channel_layouts=stereo[a{i}]"
                ));
            } else {
                parts.push(format!(
                    "anullsrc=r=48000:cl=stereo:d={:.3}[a{i}]",
                    m.duration.max(0.04)
                ));
            }
            joined.push_str(&format!("[a{i}]"));
        }
    }
    parts.push(format!(
        "{joined}concat=n={}:v=1:a={}[v]{}",
        media.len(),
        u8::from(sound),
        if sound { "[a]" } else { "" }
    ));
    Some((parts.join(";"), sound))
}

impl Tool for Join {
    fn name(&self) -> &'static str {
        "join"
    }
    fn label(&self) -> String {
        "Join Videos".into()
    }
    fn short_label(&self) -> String {
        "Join".into()
    }
    fn description(&self) -> String {
        "Makes one video of these, one after another in this order. The first sets the size.".into()
    }
    fn icon(&self) -> &'static str {
        "list-add"
    }
    fn order(&self) -> i32 {
        9
    }
    fn suffix(&self) -> &'static str {
        "joined"
    }
    fn combines(&self) -> bool {
        true
    }
    fn min_inputs(&self) -> usize {
        2
    }
    fn needs_media(&self, _from: Format) -> bool {
        true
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
        Vec::new()
    }

    fn plan(
        &self,
        from: Format,
        info: &EngineInfo,
        _options: &Options,
        facts: &Facts,
        paths: &Paths,
    ) -> Result<Plan, PlanError> {
        if !self.supports(from, info)
            || facts.inputs.len() < 2
            || facts.media.len() != facts.inputs.len()
        {
            return Err(PlanError::Unsupported);
        }
        let (graph, sound) = graph(&facts.media).ok_or(PlanError::Unsupported)?;
        let (video_codec, audio_codec) = codecs(from);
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
        for input in &facts.inputs {
            args.push("-i".into());
            args.push(file_url(input));
        }
        args.extend(["-filter_complex".into(), OsString::from(graph)]);
        args.extend(["-map", "[v]"].map(OsString::from));
        args.extend(video_codec.iter().map(OsString::from));
        if sound {
            args.extend(["-map", "[a]"].map(OsString::from));
            args.extend(audio_codec.iter().map(OsString::from));
        }
        args.extend(["-map_metadata", "0"].map(OsString::from));
        if matches!(from, Format::Mp4 | Format::Mov) {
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
}

#[cfg(test)]
mod tests {
    use super::super::Media;
    use super::*;

    fn clip(width: u32, height: u32, audio: bool) -> Media {
        Media {
            width,
            height,
            audio,
            video: true,
            fps: 25.0,
            duration: 2.0,
            ..Default::default()
        }
    }

    #[test]
    fn the_first_is_the_canvas_and_silence_fills_in() {
        let (g, sound) = graph(&[clip(1280, 720, true), clip(640, 640, false)]).unwrap();
        assert!(sound);
        assert!(
            g.contains("[1:v:0]scale=1280:720:force_original_aspect_ratio=decrease,pad=1280:720")
        );
        assert!(g.contains("fps=25"));
        assert!(g.contains("anullsrc=r=48000:cl=stereo:d=2.000[a1]"));
        assert!(g.ends_with("[v0][a0][v1][a1]concat=n=2:v=1:a=1[v][a]"));
    }

    #[test]
    fn all_silent_joins_pictures_only() {
        let (g, sound) = graph(&[clip(321, 241, false), clip(320, 240, false)]).unwrap();
        assert!(!sound);
        assert!(g.contains("scale=320:240"), "the canvas is even");
        assert!(g.ends_with("[v0][v1]concat=n=2:v=1:a=0[v]"));
    }

    #[test]
    fn offered_only_for_two_or_more() {
        assert!(Join.combines());
        assert_eq!(Join.min_inputs(), 2);
    }
}
