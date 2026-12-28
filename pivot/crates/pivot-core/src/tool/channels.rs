// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Channels: a recording as mono or stereo, with a volume for each side.
//! Stereo to mono mixes both sides; mono to stereo puts the one channel on
//! both. FFmpeg's pan filter does it.

use super::normalize::{can_write, sound_codec, sound_plan};
use super::{Facts, OptionSpec, OptionValue, Options, Tool};
use crate::engine::{EngineInfo, Paths, Plan, PlanError};
use crate::format::Format;

pub struct Channels;

impl Channels {
    fn mono(options: &Options) -> bool {
        options.get("to").and_then(OptionValue::as_text) == Some("mono")
    }
    fn volume(options: &Options, key: &str) -> f64 {
        options
            .get(key)
            .and_then(OptionValue::as_number)
            .unwrap_or(100.0)
            / 100.0
    }
}

/// The pan filter from `inputs` channels to mono or stereo.
fn pan(inputs: u32, mono: bool, left: f64, right: f64) -> String {
    let (l, r) = if inputs >= 2 {
        ("c0", "c1")
    } else {
        ("c0", "c0")
    };
    if mono {
        if inputs >= 2 {
            format!("pan=mono|c0={:.3}*{l}+{:.3}*{r}", left / 2.0, right / 2.0)
        } else {
            format!("pan=mono|c0={left:.3}*{l}")
        }
    } else {
        format!("pan=stereo|c0={left:.3}*{l}|c1={right:.3}*{r}")
    }
}

impl Tool for Channels {
    fn name(&self) -> &'static str {
        "channels"
    }
    fn label(&self) -> String {
        "Audio Channels".into()
    }
    fn short_label(&self) -> String {
        "Channels".into()
    }
    fn description(&self) -> String {
        "Makes a mono or stereo copy, with a volume for each side. The original is kept.".into()
    }
    fn icon(&self) -> &'static str {
        "audio-speakers"
    }
    fn order(&self) -> i32 {
        11
    }
    fn suffix(&self) -> &'static str {
        "stereo"
    }
    fn suffix_for(&self, options: &Options) -> &'static str {
        if Self::mono(options) {
            "mono"
        } else {
            "stereo"
        }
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
            OptionSpec::choice(
                "to",
                "Channels",
                &[("mono", "Mono"), ("stereo", "Stereo")],
                "mono",
            ),
            OptionSpec::number("left", "Left volume", (0.0, 200.0, 10.0), "%", 100.0),
            OptionSpec::number("right", "Right volume", (0.0, 200.0, 10.0), "%", 100.0),
        ]
    }

    fn check(&self, options: &Options) -> Result<(), String> {
        if Self::volume(options, "left") == 0.0 && Self::volume(options, "right") == 0.0 {
            return Err("Both sides at 0% would be silence".into());
        }
        Ok(())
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
        let media = facts.media.first().copied().unwrap_or_default();
        if !media.audio {
            return Err(PlanError::Unsupported);
        }
        let filter = pan(
            media.channels.max(1),
            Self::mono(options),
            Self::volume(options, "left"),
            Self::volume(options, "right"),
        );
        sound_plan(from, info, &filter, media.sample_rate, paths)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pan_mixes_or_spreads() {
        assert_eq!(pan(2, true, 1.0, 1.0), "pan=mono|c0=0.500*c0+0.500*c1");
        assert_eq!(
            pan(1, false, 1.0, 0.5),
            "pan=stereo|c0=1.000*c0|c1=0.500*c0"
        );
        assert_eq!(
            pan(2, false, 0.0, 1.5),
            "pan=stereo|c0=0.000*c0|c1=1.500*c1"
        );
        assert_eq!(pan(1, true, 0.8, 1.0), "pan=mono|c0=0.800*c0");
    }

    #[test]
    fn silence_is_refused_and_the_name_says_the_result() {
        let o = |set: &[(&str, OptionValue)]| {
            super::super::resolve(
                &Channels.options(&[]),
                &set.iter()
                    .map(|(k, v)| (k.to_string(), v.clone()))
                    .collect(),
            )
            .unwrap()
        };
        let silent = o(&[
            ("left", OptionValue::Number(0.0)),
            ("right", OptionValue::Number(0.0)),
        ]);
        assert!(Channels.check(&silent).is_err());
        assert_eq!(Channels.suffix_for(&o(&[])), "mono");
        assert_eq!(
            Channels.suffix_for(&o(&[("to", OptionValue::Text("stereo".into()))])),
            "stereo"
        );
    }
}
