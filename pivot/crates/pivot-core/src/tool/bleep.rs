// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Bleep: chosen stretches of a recording replaced by a tone, the rest
//! untouched. FFmpeg's aeval swaps the samples inside the stretches for a
//! 1 kHz tone.

use super::normalize::{can_write, sound_codec, sound_plan};
use super::{Facts, OptionSpec, OptionValue, Options, Span, Tool};
use crate::engine::{EngineInfo, Paths, Plan, PlanError};
use crate::format::Format;

pub struct Bleep;

/// The bleeps option's key; windows draw a bleep lane for it.
pub const BLEEPS: &str = "bleeps";

impl Bleep {
    fn bleeps(options: &Options) -> &[Span] {
        options
            .get(BLEEPS)
            .and_then(OptionValue::as_spans)
            .unwrap_or(&[])
    }
}

/// Inside any stretch: a tone at a third of full scale; outside: the sound.
fn filter(bleeps: &[Span]) -> String {
    let inside: Vec<String> = bleeps
        .iter()
        .map(|s| format!("between(t,{:.3},{:.3})", s.start, s.end.unwrap_or(s.start)))
        .collect();
    format!(
        "aeval='if(gt({},0),0.3*sin(2*PI*1000*t),val(ch))':c=same",
        inside.join("+")
    )
}

impl Tool for Bleep {
    fn name(&self) -> &'static str {
        "bleep"
    }
    fn label(&self) -> String {
        "Bleep Audio".into()
    }
    fn short_label(&self) -> String {
        "Bleep".into()
    }
    fn description(&self) -> String {
        "Makes a copy with the parts you mark replaced by a bleep. The original is kept.".into()
    }
    fn icon(&self) -> &'static str {
        "audio-volume-muted"
    }
    fn order(&self) -> i32 {
        12
    }
    fn suffix(&self) -> &'static str {
        "bleeped"
    }
    fn needs_media(&self, _from: Format) -> bool {
        true
    }

    fn check(&self, options: &Options) -> Result<(), String> {
        if Self::bleeps(options).is_empty() {
            return Err("Mark at least one part to bleep".into());
        }
        Ok(())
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
        vec![OptionSpec::spans(BLEEPS, "Bleeps")]
    }

    fn plan(
        &self,
        from: Format,
        info: &EngineInfo,
        options: &Options,
        facts: &Facts,
        paths: &Paths,
    ) -> Result<Plan, PlanError> {
        if !self.supports(from, info) || Self::bleeps(options).is_empty() {
            return Err(PlanError::Unsupported);
        }
        let rate = facts.media.first().map_or(0, |m| m.sample_rate);
        sound_plan(from, info, &filter(Self::bleeps(options)), rate, paths)
    }
}

#[cfg(test)]
mod tests {
    use super::super::resolve;
    use super::*;

    #[test]
    fn a_tone_inside_the_marked_parts() {
        let given = [(BLEEPS.to_string(), OptionValue::Text("3-4, 1-1.5".into()))].into();
        let options = resolve(&Bleep.options(&[]), &given).unwrap();
        assert_eq!(
            filter(Bleep::bleeps(&options)),
            "aeval='if(gt(between(t,1.000,1.500)+between(t,3.000,4.000),0),0.3*sin(2*PI*1000*t),val(ch))':c=same"
        );
        assert!(
            Bleep
                .check(&resolve(&Bleep.options(&[]), &Options::new()).unwrap())
                .is_err()
        );
        for bad in ["3-", "4-3", "x"] {
            let given = [(BLEEPS.to_string(), OptionValue::Text(bad.into()))].into();
            assert!(resolve(&Bleep.options(&[]), &given).is_err(), "{bad}");
        }
    }
}
