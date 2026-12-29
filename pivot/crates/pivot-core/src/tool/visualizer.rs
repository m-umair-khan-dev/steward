// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Visualizer: a recording made into an MP4 video that moves with it, a
//! waveform or a spectrum, landscape, portrait or square, to share where
//! only video goes.

use std::ffi::OsString;

use super::normalize::sound_codec;
use super::{OptionSpec, OptionValue, Options, Tool};
use crate::engine::ffmpeg::file_url;
use crate::engine::{EngineInfo, Output, Paths, Plan, PlanError, Step};
use crate::format::Format;

pub struct Visualizer;

/// The picture's colour: Pivot's orange on near black.
const INK: &str = "0xF28C28";
const BACKGROUND: &str = "0x16161a";

fn size(shape: &str) -> (u32, u32) {
    match shape {
        "portrait" => (1080, 1920),
        "square" => (1080, 1080),
        _ => (1920, 1080),
    }
}

/// The filter graph: the picture from the sound, on a dark background.
fn graph(style: &str, (w, h): (u32, u32)) -> String {
    let picture = match style {
        "spectrum" => format!("showfreqs=s={w}x{h}:mode=bar:ascale=sqrt:fscale=log:colors={INK}"),
        _ => format!("showwaves=s={w}x{h}:mode=cline:rate=30:colors={INK}"),
    };
    format!(
        "color=c={BACKGROUND}:s={w}x{h}:r=30[bg];[0:a:0]{picture},format=rgba[fg];\
         [bg][fg]overlay=shortest=1:format=auto,format=yuv420p[v]"
    )
}

impl Tool for Visualizer {
    fn name(&self) -> &'static str {
        "visualizer"
    }
    fn label(&self) -> String {
        "Audio Visualizer".into()
    }
    fn short_label(&self) -> String {
        "Make Video".into()
    }
    fn description(&self) -> String {
        "Makes an MP4 video that moves with the sound, to share where only video goes.".into()
    }
    fn icon(&self) -> &'static str {
        "video-x-generic"
    }
    fn order(&self) -> i32 {
        13
    }
    fn suffix(&self) -> &'static str {
        "visualizer"
    }
    fn output(&self, _from: Format) -> Format {
        Format::Mp4
    }

    fn engines(&self, from: Format) -> &'static [&'static str] {
        if sound_codec(from).is_some() {
            &["ffmpeg"]
        } else {
            &[]
        }
    }

    fn supports(&self, from: Format, info: &EngineInfo) -> bool {
        info.id == "ffmpeg"
            && sound_codec(from).is_some()
            && ["libx264", "aac"]
                .iter()
                .all(|e| info.features.contains(*e))
    }

    fn options(&self, _formats: &[Format]) -> Vec<OptionSpec> {
        vec![
            OptionSpec::choice(
                "style",
                "Style",
                &[("waveform", "Waveform"), ("spectrum", "Spectrum bars")],
                "waveform",
            ),
            OptionSpec::choice(
                "shape",
                "Shape",
                &[
                    ("landscape", "Landscape 16:9"),
                    ("portrait", "Portrait 9:16"),
                    ("square", "Square 1:1"),
                ],
                "landscape",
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
        let text = |k: &str, d: &'static str| {
            options
                .get(k)
                .and_then(OptionValue::as_text)
                .unwrap_or(d)
                .to_string()
        };
        let graph = graph(
            &text("style", "waveform"),
            size(&text("shape", "landscape")),
        );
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
        args.extend(["-filter_complex".into(), OsString::from(graph)]);
        args.extend(
            [
                "-map",
                "[v]",
                "-map",
                "0:a:0",
                "-c:v",
                "libx264",
                "-preset",
                "medium",
                "-crf",
                "23",
                "-tune",
                "animation",
                "-c:a",
                "aac",
                "-b:a",
                "192k",
                "-shortest",
                "-movflags",
                "+faststart",
            ]
            .map(OsString::from),
        );
        let name = "out.mp4".to_string();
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
    use super::*;

    #[test]
    fn a_wave_or_bars_at_the_chosen_shape() {
        let g = graph("waveform", size("portrait"));
        assert!(g.contains("showwaves=s=1080x1920"));
        assert!(g.contains("color=c=0x16161a:s=1080x1920"));
        assert!(graph("spectrum", size("square")).contains("showfreqs=s=1080x1080"));
        assert_eq!(Visualizer.output(Format::Flac), Format::Mp4);
    }
}
