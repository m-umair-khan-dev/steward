// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Redact: boxes painted over a picture in one solid colour, so what was
//! under them is gone from the copy. Blur is never offered: it can be
//! undone, and a redaction is for what must stay hidden.
//!
//! The picture is turned upright first (the boxes are drawn on what the
//! person sees), each box is rounded outward to whole pixels so no edge
//! of the hidden part is left, and the copy is saved without the details
//! stored in the file: a camera's preview picture inside them would still
//! show what was covered.

use std::ffi::OsString;

use super::{Cover, Facts, OptionSpec, OptionValue, Options, Tool};
use crate::engine::{EngineInfo, Output, Paths, Plan, PlanError, Step, vips};
use crate::format::Format;

pub struct Redact;

const PICTURES: [Format; 6] = [
    Format::Jpeg,
    Format::Png,
    Format::Webp,
    Format::Heic,
    Format::Avif,
    Format::Tiff,
];

pub const COVERS: &str = "covers";

/// The colours offered, as Tangerine's swatches are: value, label, sRGB.
const COLOURS: [(&str, &str, [u8; 3]); 8] = [
    ("black", "Black", [0, 0, 0]),
    ("white", "White", [255, 255, 255]),
    ("red", "Red", [224, 49, 49]),
    ("orange", "Orange", [247, 103, 7]),
    ("yellow", "Yellow", [250, 204, 21]),
    ("green", "Green", [47, 158, 68]),
    ("blue", "Blue", [28, 126, 214]),
    ("purple", "Purple", [132, 94, 247]),
];

impl Redact {
    fn covers(options: &Options) -> &[Cover] {
        options
            .get(COVERS)
            .and_then(OptionValue::as_covers)
            .unwrap_or(&[])
    }

    fn colour(options: &Options) -> [u8; 3] {
        let name = options
            .get("color")
            .and_then(OptionValue::as_text)
            .unwrap_or("black");
        COLOURS
            .iter()
            .find(|c| c.0 == name)
            .map(|c| c.2)
            .unwrap_or([0, 0, 0])
    }
}

impl Tool for Redact {
    fn name(&self) -> &'static str {
        "redact"
    }
    fn label(&self) -> String {
        "Redact".into()
    }
    fn short_label(&self) -> String {
        "Redact".into()
    }
    fn description(&self) -> String {
        "Covers the parts you mark with a solid colour in a copy, and leaves out the details stored in the file. The original is kept.".into()
    }
    fn icon(&self) -> &'static str {
        "tool:redact"
    }
    fn order(&self) -> i32 {
        9
    }
    fn suffix(&self) -> &'static str {
        "redacted"
    }
    fn output(&self, from: Format) -> Format {
        from
    }
    fn needs_size(&self, from: Format) -> bool {
        PICTURES.contains(&from)
    }

    fn engines(&self, from: Format) -> &'static [&'static str] {
        if PICTURES.contains(&from) {
            &["vips"]
        } else {
            &[]
        }
    }

    fn supports(&self, from: Format, info: &EngineInfo) -> bool {
        let has = |op: Option<&str>| op.is_some_and(|o| info.features.contains(o));
        info.id == "vips"
            && PICTURES.contains(&from)
            && has(vips::loader(from))
            && has(vips::saver(from))
            && (!matches!(from, Format::Heic | Format::Avif)
                || info.features.contains(&format!("encode:{}", from.ext())))
    }

    fn options(&self, _formats: &[Format]) -> Vec<OptionSpec> {
        let colours: Vec<(&str, &str)> = COLOURS.iter().map(|c| (c.0, c.1)).collect();
        vec![
            OptionSpec::covers(COVERS, "Parts to cover"),
            OptionSpec::choice("color", "Colour", &colours, "black"),
        ]
    }

    fn check(&self, options: &Options) -> Result<(), String> {
        if Self::covers(options).is_empty() {
            return Err("Mark at least one part to cover".into());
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
        let Some((width, height)) = facts.size else {
            return Err(PlanError::Unsupported);
        };
        let covers = Self::covers(options);
        if covers.is_empty() {
            return Err(PlanError::Unsupported);
        }
        let [r, g, b] = Self::colour(options);
        // sRGB, 8 bits, and opaque where covered.
        let ink = if facts.alpha {
            format!("{r} {g} {b} 255")
        } else {
            format!("{r} {g} {b}")
        };

        let upright = paths.out_dir.join("upright.v").into_os_string();
        let canvas = paths.out_dir.join("canvas.v").into_os_string();
        let mut steps = vec![
            run(
                info,
                vec![
                    "autorot".into(),
                    paths.input.as_os_str().to_owned(),
                    upright.clone(),
                ],
            ),
            // One 8-bit sRGB canvas whatever the picture was (grey, 16-bit,
            // CMYK), so the colour means the same everywhere.
            run(
                info,
                vec!["colourspace".into(), upright, canvas.clone(), "srgb".into()],
            ),
        ];
        for cover in covers {
            let (left, top, w, h) = outward(cover, width, height);
            steps.push(run(
                info,
                vec![
                    "draw_rect".into(),
                    canvas.clone(),
                    ink.clone().into(),
                    left.to_string().into(),
                    top.to_string().into(),
                    w.to_string().into(),
                    h.to_string().into(),
                    "--fill".into(),
                ],
            ));
        }
        let name = format!("out.{}", from.ext());
        let mut target = paths.out_dir.join(&name).into_os_string();
        target.push(saver(from, info));
        steps.push(run(info, vec!["copy".into(), canvas, target]));
        Ok(Plan {
            steps,
            output: Output::File(name),
        })
    }
}

/// The box in whole pixels, its edges moved outward: what is partly
/// covered is covered.
fn outward(cover: &Cover, width: u32, height: u32) -> (u32, u32, u32, u32) {
    let side = |start: f64, length: f64, full: u32| {
        let full_f = f64::from(full);
        let a = (start * full_f).floor().clamp(0.0, full_f - 1.0) as u32;
        let b = ((start + length) * full_f).ceil().clamp(0.0, full_f) as u32;
        (a, b.max(a + 1) - a)
    };
    let (left, w) = side(cover.x, cover.w, width);
    let (top, h) = side(cover.y, cover.h, height);
    (left, top, w, h)
}

/// Good quality, and no stored details: nothing but the colour profile is
/// kept (vips 8.15 has `keep`; older versions strip the profile too).
fn saver(from: Format, info: &EngineInfo) -> String {
    let quality = match from {
        Format::Jpeg => "Q=92,optimize_coding,",
        Format::Webp => "Q=92,",
        Format::Heic | Format::Avif => "Q=75,",
        Format::Png => "compression=6,",
        _ => "",
    };
    let keep = if vips::at_least(info, 8, 15) {
        "keep=icc"
    } else {
        "strip"
    };
    format!("[{quality}{keep}]")
}

fn run(info: &EngineInfo, args: Vec<OsString>) -> Step {
    Step::Run {
        program: info.program.clone(),
        args,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cover(x: f64, y: f64, w: f64, h: f64) -> Cover {
        Cover {
            x,
            y,
            w,
            h,
            start: None,
            end: None,
        }
    }

    #[test]
    fn a_box_is_rounded_outward_to_whole_pixels() {
        // 10.5 → 10 and 20.2 → 21 across 100 pixels.
        assert_eq!(
            outward(&cover(0.105, 0.0, 0.097, 1.0), 100, 50),
            (10, 0, 11, 50)
        );
        // Never empty, never past the edge.
        assert_eq!(
            outward(&cover(0.999, 0.999, 0.001, 0.001), 100, 100),
            (99, 99, 1, 1)
        );
    }

    #[test]
    fn blur_is_never_a_choice() {
        let options = Redact.options(&[Format::Jpeg]);
        let colour = options.iter().find(|o| o.key == "color").unwrap();
        let text = serde_json::to_string(colour).unwrap().to_lowercase();
        assert!(!text.contains("blur") && !text.contains("pixel"), "{text}");
    }
}
