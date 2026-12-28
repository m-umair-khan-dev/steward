// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Resize: a picture at a new size, its proportions kept. By the longest
//! side (presets such as Full HD, or exact pixels), by width, by height, or
//! by a percentage. Photos are turned upright first, and by default a
//! picture is never made larger.

use std::ffi::OsString;

use super::{OptionSpec, OptionValue, Options, Tool};
use crate::engine::{EngineInfo, Output, Paths, Plan, PlanError, Step, vips};
use crate::format::Format;

pub struct Resize;

/// Pictures Resize takes. GIF is left out: an animated GIF needs every
/// frame resized.
const PICTURES: [Format; 6] = [
    Format::Jpeg,
    Format::Png,
    Format::Webp,
    Format::Heic,
    Format::Avif,
    Format::Tiff,
];

/// A box side no picture reaches: "only the width counts".
const NO_LIMIT: u32 = 10_000_000;

impl Tool for Resize {
    fn name(&self) -> &'static str {
        "resize"
    }
    fn label(&self) -> String {
        "Resize".into()
    }
    fn short_label(&self) -> String {
        "Resize".into()
    }
    fn description(&self) -> String {
        "Makes a copy at a new size, keeping its proportions. The original is kept.".into()
    }
    fn icon(&self) -> &'static str {
        "transform-scale"
    }
    fn order(&self) -> i32 {
        2
    }
    fn suffix(&self) -> &'static str {
        "resized"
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
        vec![
            OptionSpec::choice(
                "by",
                "Resize by",
                &[
                    ("long", "Longest side"),
                    ("width", "Width"),
                    ("height", "Height"),
                    ("percent", "Percentage"),
                ],
                "long",
            ),
            OptionSpec::choice(
                "size",
                "Size",
                &[
                    ("3840", "3840 px (4K)"),
                    ("2560", "2560 px"),
                    ("1920", "1920 px (Full HD)"),
                    ("1280", "1280 px"),
                    ("800", "800 px"),
                    ("custom", "Other size"),
                ],
                "1920",
            )
            .when("by", &["long", "width", "height"]),
            OptionSpec::number("pixels", "Pixels", (16.0, 16384.0, 10.0), "px", 1000.0)
                .when("size", &["custom"]),
            OptionSpec::number("percent", "Percentage", (1.0, 400.0, 5.0), "%", 50.0)
                .when("by", &["percent"]),
            OptionSpec::toggle("no_enlarge", "Never make a picture larger", true),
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
        let text = |k: &str| options.get(k).and_then(OptionValue::as_text).unwrap_or("");
        let number = |k: &str| options.get(k).and_then(OptionValue::as_number);
        let no_enlarge = options
            .get("no_enlarge")
            .and_then(OptionValue::as_bool)
            .unwrap_or(true);
        let name = format!("out.{}", from.ext());
        let mut target = paths.out_dir.join(&name).into_os_string();
        target.push(saver_options(from));

        let steps = if text("by") == "percent" {
            let mut scale = number("percent").unwrap_or(50.0) / 100.0;
            if no_enlarge {
                scale = scale.min(1.0);
            }
            // Upright first: resize does not read the orientation.
            let upright = paths.out_dir.join("upright.v").into_os_string();
            vec![
                run(
                    info,
                    vec![
                        "autorot".into(),
                        paths.input.as_os_str().to_owned(),
                        upright.clone(),
                    ],
                ),
                run(
                    info,
                    vec!["resize".into(), upright, target, format!("{scale}").into()],
                ),
            ]
        } else {
            let side = match text("size") {
                "custom" => number("pixels").unwrap_or(1000.0),
                preset => preset.parse().unwrap_or(1920.0),
            }
            .round() as u32;
            let (width, height) = match text("by") {
                "width" => (side, NO_LIMIT),
                "height" => (NO_LIMIT, side),
                _ => (side, side),
            };
            vec![run(
                info,
                vec![
                    "thumbnail".into(),
                    paths.input.as_os_str().to_owned(),
                    target,
                    width.to_string().into(),
                    "--height".into(),
                    height.to_string().into(),
                    "--size".into(),
                    (if no_enlarge { "down" } else { "both" }).into(),
                ],
            )]
        };
        Ok(Plan {
            steps,
            output: Output::File(name),
        })
    }
}

fn run(info: &EngineInfo, args: Vec<OsString>) -> Step {
    Step::Run {
        program: info.program.clone(),
        args,
    }
}

/// Good quality for the saved copy; it is about size on screen, not bytes.
pub(super) fn saver_options(from: Format) -> &'static str {
    match from {
        Format::Jpeg => "[Q=90,optimize_coding]",
        Format::Webp => "[Q=90]",
        Format::Heic | Format::Avif => "[Q=70]",
        Format::Png => "[compression=6]",
        _ => "",
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;
    use crate::tool::resolve;

    fn info() -> EngineInfo {
        EngineInfo {
            id: "vips",
            program: "/usr/bin/vips".into(),
            version: "8.18.5".into(),
            features: [
                "jpegload", "jpegsave", "pngload", "pngsave", "tiffload", "tiffsave",
            ]
            .iter()
            .map(|s| s.to_string())
            .collect(),
        }
    }

    fn steps(from: Format, set: &[(&str, &str)]) -> Vec<Vec<String>> {
        let given = set
            .iter()
            .map(|(k, v)| (k.to_string(), OptionValue::parse(v)))
            .collect();
        let options = resolve(&Resize.options(&[from]), &given).unwrap();
        let plan = Resize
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
        plan.steps
            .iter()
            .map(|s| match s {
                Step::Run { args, .. } => args
                    .iter()
                    .map(|a| a.to_string_lossy().into_owned())
                    .collect(),
                _ => panic!("a command"),
            })
            .collect()
    }

    #[test]
    fn longest_side_by_default_never_larger() {
        let s = steps(Format::Jpeg, &[]);
        assert_eq!(
            s,
            [[
                "thumbnail",
                "/in/input.x",
                "/out/out.jpg[Q=90,optimize_coding]",
                "1920",
                "--height",
                "1920",
                "--size",
                "down"
            ]]
        );
    }

    #[test]
    fn width_height_and_other_sizes() {
        let s = steps(Format::Png, &[("by", "width"), ("size", "800")]);
        assert_eq!(&s[0][3..6], ["800", "--height", "10000000"]);
        let s = steps(
            Format::Tiff,
            &[
                ("by", "height"),
                ("size", "custom"),
                ("pixels", "333"),
                ("no_enlarge", "no"),
            ],
        );
        assert_eq!(
            &s[0][3..],
            ["10000000", "--height", "333", "--size", "both"]
        );
        assert_eq!(s[0][2], "/out/out.tiff", "TIFF keeps vips' own settings");
    }

    #[test]
    fn percent_turns_upright_then_scales() {
        let s = steps(Format::Jpeg, &[("by", "percent"), ("percent", "25")]);
        assert_eq!(s[0], ["autorot", "/in/input.x", "/out/upright.v"]);
        assert_eq!(s[1][..2], ["resize", "/out/upright.v"]);
        assert_eq!(s[1][3], "0.25");
        let s = steps(Format::Jpeg, &[("by", "percent"), ("percent", "200")]);
        assert_eq!(s[1][3], "1", "never larger unless asked");
    }

    #[test]
    fn hidden_options_say_when_they_show() {
        let o = Resize.options(&[Format::Jpeg]);
        let when = |k: &str| o.iter().find(|x| x.key == k).unwrap().when.clone();
        assert_eq!(when("percent").unwrap().values, ["percent"]);
        assert_eq!(when("pixels").unwrap().key, "size");
        assert!(when("by").is_none());
        assert!(
            resolve(
                &o,
                &[("pixels".to_string(), OptionValue::Number(5.0))].into()
            )
            .is_err()
        );
    }
}
