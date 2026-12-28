// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Compress: a smaller file in the same format. Pictures go through vips,
//! turned upright first so removing the details never leaves a photo on its
//! side, and keeping the colour profile so colours do not shift.

use std::ffi::OsString;

use super::{OptionSpec, Options, Tool};
use crate::engine::{EngineInfo, Output, Paths, Plan, PlanError, Step, vips};
use crate::format::Format;

pub struct Compress;

/// Pictures Compress makes smaller. GIF and TIFF are left out: GIF is already
/// a palette, and lossy TIFF breaks the programs that open TIFF.
const PICTURES: [Format; 5] = [
    Format::Jpeg,
    Format::Png,
    Format::Webp,
    Format::Heic,
    Format::Avif,
];

impl Tool for Compress {
    fn name(&self) -> &'static str {
        "compress"
    }
    fn label(&self) -> String {
        "Compress".into()
    }
    fn short_label(&self) -> String {
        "Compress".into()
    }
    fn description(&self) -> String {
        "Makes a smaller copy in the same format. The original is kept.".into()
    }
    fn icon(&self) -> &'static str {
        "zoom-out"
    }
    fn order(&self) -> i32 {
        0
    }
    fn suffix(&self) -> &'static str {
        "compressed"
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

    fn options(&self) -> Vec<OptionSpec> {
        vec![
            OptionSpec::choice(
                "level",
                "How much",
                &[
                    ("light", "A little, best quality"),
                    ("balanced", "Balanced"),
                    ("strong", "As small as possible"),
                ],
                "balanced",
            ),
            OptionSpec::toggle(
                "strip_metadata",
                "Remove hidden details such as location and camera",
                true,
            ),
        ]
    }

    fn plan(
        &self,
        from: Format,
        info: &EngineInfo,
        options: &Options,
        paths: &Paths,
    ) -> Result<Plan, PlanError> {
        if !self.supports(from, info) {
            return Err(PlanError::Unsupported);
        }
        let level = match options.get("level").and_then(|v| v.as_text()) {
            Some("light") => 0,
            Some("strong") => 2,
            _ => 1,
        };
        let strip = options
            .get("strip_metadata")
            .and_then(|v| v.as_bool())
            .unwrap_or(true);
        let mut saver: Vec<String> = match from {
            Format::Jpeg => vec![
                format!("Q={}", [85, 72, 55][level]),
                "optimize_coding".into(),
                "interlace".into(),
            ],
            Format::Webp => vec![format!("Q={}", [85, 72, 55][level]), "effort=6".into()],
            Format::Heic | Format::Avif => vec![format!("Q={}", [60, 45, 30][level])],
            // Lossless at "light"; a palette after that, where vips has one.
            Format::Png if level > 0 && info.features.contains("palette") => vec![
                "compression=9".into(),
                "palette".into(),
                format!("Q={}", [100, 90, 70][level]),
            ],
            Format::Png => vec!["compression=9".into()],
            _ => return Err(PlanError::Unsupported),
        };
        if strip {
            // keep= arrived in vips 8.15 and keeps the colour profile; older
            // versions only have strip, which removes it too.
            saver.push(if vips::at_least(info, 8, 15) {
                "keep=icc".into()
            } else {
                "strip".into()
            });
        }
        let name = format!("out.{}", from.ext());
        let mut target = paths.out_dir.join(&name).into_os_string();
        target.push(format!("[{}]", saver.join(",")));
        Ok(Plan {
            steps: vec![Step::Run {
                program: info.program.clone(),
                args: vec![
                    OsString::from("autorot"),
                    paths.input.as_os_str().to_owned(),
                    target,
                ],
            }],
            output: Output::File(name),
        })
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;
    use crate::tool::{OptionValue, resolve};

    fn info(version: &str, features: &[&str]) -> EngineInfo {
        EngineInfo {
            id: "vips",
            program: "/usr/bin/vips".into(),
            version: version.into(),
            features: features.iter().map(|s| s.to_string()).collect(),
        }
    }

    fn full() -> EngineInfo {
        info(
            "8.18.5",
            &[
                "jpegload",
                "jpegsave",
                "pngload",
                "pngsave",
                "webpload",
                "webpsave",
                "heifload",
                "heifsave",
                "encode:avif",
                "palette",
            ],
        )
    }

    fn args(from: Format, info: &EngineInfo, set: &[(&str, &str)]) -> Vec<String> {
        let given = set
            .iter()
            .map(|(k, v)| (k.to_string(), OptionValue::parse(v)))
            .collect();
        let options = resolve(&Compress.options(), &given).unwrap();
        let plan = Compress
            .plan(
                from,
                info,
                &options,
                &Paths {
                    input: Path::new("/in/input.x"),
                    out_dir: Path::new("/out"),
                },
            )
            .unwrap();
        let Step::Run { args, .. } = &plan.steps[0] else {
            panic!("a command")
        };
        args.iter()
            .map(|a| a.to_string_lossy().into_owned())
            .collect()
    }

    #[test]
    fn a_photo_is_turned_upright_and_keeps_its_colours() {
        assert_eq!(
            args(Format::Jpeg, &full(), &[]),
            [
                "autorot",
                "/in/input.x",
                "/out/out.jpg[Q=72,optimize_coding,interlace,keep=icc]"
            ]
        );
    }

    #[test]
    fn levels_and_details_change_the_saver() {
        let a = args(
            Format::Webp,
            &full(),
            &[("level", "strong"), ("strip_metadata", "no")],
        );
        assert_eq!(a[2], "/out/out.webp[Q=55,effort=6]");
        let a = args(Format::Png, &full(), &[("level", "light")]);
        assert_eq!(a[2], "/out/out.png[compression=9,keep=icc]");
        let a = args(Format::Png, &full(), &[]);
        assert_eq!(a[2], "/out/out.png[compression=9,palette,Q=90,keep=icc]");
    }

    #[test]
    fn older_vips_strips_and_png_without_a_palette_stays_lossless() {
        let old = info("8.14.1", &["pngload", "pngsave", "jpegload", "jpegsave"]);
        assert_eq!(
            args(Format::Jpeg, &old, &[])[2].rsplit(',').next(),
            Some("strip]")
        );
        assert_eq!(
            args(Format::Png, &old, &[("level", "strong")])[2],
            "/out/out.png[compression=9,strip]"
        );
    }

    #[test]
    fn heic_needs_its_encoder_and_gif_is_not_offered() {
        let i = full();
        assert!(Compress.supports(Format::Avif, &i));
        assert!(!Compress.supports(Format::Heic, &i), "no encode:heic");
        assert!(!Compress.supports(Format::Gif, &i));
        assert!(Compress.engines(Format::Mp3).is_empty());
    }
}
