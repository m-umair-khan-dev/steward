// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! libvips (the `vips` program): raster images, HEIC and AVIF through
//! libheif, SVG through librsvg. Fast and light on memory.
//!
//! Camera raw pictures are read by vips' own `dcrawload` where vips was built
//! with LibRaw, and otherwise decoded first by LibRaw's `dcraw_emu`
//! (libraw-bin), which Ubuntu's vips needs.
//!
//! HEIC and AVIF *writing* depends on libheif's encoder plugins, which
//! distributions package separately, so the probe makes a tiny image of its
//! own in each format rather than trusting the saver list.

use std::collections::BTreeSet;
use std::ffi::OsString;

use super::{
    Engine, EngineInfo, Output, Paths, Plan, PlanError, Step, find_program, out, probe_output,
};
use crate::format::Format;
use crate::matrix;

pub struct Vips;

/// LibRaw's decoder, for vips built without it.
const DCRAW: &str = "dcraw_emu";

pub(crate) fn loader(f: Format) -> Option<&'static str> {
    Some(match f {
        Format::Jpeg => "jpegload",
        Format::Png => "pngload",
        Format::Webp => "webpload",
        Format::Heic | Format::Avif => "heifload",
        Format::Tiff => "tiffload",
        Format::Svg => "svgload",
        // Set by `probe` when vips or dcraw_emu can read them.
        Format::Raw => "raw",
        _ => return None,
    })
}

pub(crate) fn saver(f: Format) -> Option<&'static str> {
    Some(match f {
        Format::Jpeg => "jpegsave",
        Format::Png => "pngsave",
        Format::Webp => "webpsave",
        Format::Tiff => "tiffsave",
        // Proven by a test encode in `probe`, not by the list.
        Format::Heic => "encode:heic",
        Format::Avif => "encode:avif",
        _ => return None,
    })
}

impl Engine for Vips {
    fn id(&self) -> &'static str {
        "vips"
    }

    fn probe(&self) -> Option<EngineInfo> {
        let program = find_program("vips")?;
        let version = probe_output(&program, &["--version"])?;
        let version = version.trim().trim_start_matches("vips-").to_string();
        let list = probe_output(&program, &["-l", "foreign"])?;
        let mut features = operations_in(&list);
        // A palette PNG needs vips built with a quantiser; Compress uses it.
        if features.contains("pngsave") && test_encode(&program, "png", "[palette]") {
            features.insert("palette".into());
        }
        if features.contains("dcrawload") {
            features.insert("raw".into());
        } else if find_program(DCRAW).is_some() {
            features.insert("raw".into());
            features.insert(DCRAW.into());
        }
        if features.contains("heifsave") {
            for ext in ["heic", "avif"] {
                if test_encode(&program, ext, "") {
                    features.insert(format!("encode:{ext}"));
                }
            }
        }
        Some(EngineInfo {
            id: "vips",
            program,
            version,
            features,
        })
    }

    fn conversions(&self, info: &EngineInfo) -> Vec<(Format, Format)> {
        let has = |op: Option<&str>| op.is_some_and(|o| info.features.contains(o));
        Format::ALL
            .into_iter()
            .filter(|f| has(loader(*f)))
            .flat_map(|from| {
                matrix::targets(from)
                    .into_iter()
                    .filter(|to| has(saver(*to)))
                    .map(move |to| (from, to))
            })
            .collect()
    }

    fn plan(
        &self,
        info: &EngineInfo,
        from: Format,
        to: Format,
        paths: &Paths,
    ) -> Result<Plan, PlanError> {
        if !self.conversions(info).contains(&(from, to)) {
            return Err(PlanError::Unsupported);
        }
        let name = format!("out.{}", to.ext());
        // Saver options go in brackets after the name. JPEG has no alpha:
        // flatten on white, not black.
        let options = match to {
            Format::Jpeg => "[Q=90,background=255]",
            Format::Webp => "[Q=90]",
            Format::Heic | Format::Avif => "[Q=70]",
            Format::Tiff => "[compression=deflate]",
            _ => "",
        };
        let mut target = out(paths, &name);
        target.push(options);
        let mut steps = Vec::new();
        let mut source = paths.input.as_os_str().to_owned();
        if from == Format::Raw && info.features.contains(DCRAW) {
            // Camera white balance, upright, 8-bit sRGB TIFF.
            let program = find_program(DCRAW).ok_or(PlanError::Unsupported)?;
            let decoded = out(paths, "decoded.tiff");
            steps.push(Step::Run {
                program,
                args: vec![
                    "-w".into(),
                    "-T".into(),
                    "-Z".into(),
                    decoded.clone(),
                    paths.input.as_os_str().to_owned(),
                ],
            });
            source = decoded;
        }
        steps.push(Step::Run {
            program: info.program.clone(),
            args: vec![OsString::from("copy"), source, target],
        });
        Ok(Plan {
            steps,
            output: Output::File(name),
        })
    }
}

/// True when the probed vips is at least `major.minor`.
pub(crate) fn at_least(info: &EngineInfo, major: u32, minor: u32) -> bool {
    let mut parts = info
        .version
        .split('.')
        .map(|p| p.parse::<u32>().unwrap_or(0));
    let found = (parts.next().unwrap_or(0), parts.next().unwrap_or(0));
    found >= (major, minor)
}

/// Operation nicknames in `vips -l foreign`: "VipsForeignSaveJpegFile (jpegsave), …".
fn operations_in(list: &str) -> BTreeSet<String> {
    list.lines()
        .filter_map(|l| {
            let start = l.find('(')? + 1;
            let end = start + l[start..].find(')')?;
            Some(l[start..end].to_string())
        })
        .filter(|op| op.ends_with("load") || op.ends_with("save"))
        .collect()
}

/// Whether vips can write a tiny picture as `ext` with saver `options`.
fn test_encode(program: &std::path::Path, ext: &str, options: &str) -> bool {
    let Some(dir) = super::probe_dir("probe") else {
        return false;
    };
    let file = dir.join(format!("probe.{ext}"));
    let ok = std::process::Command::new(program)
        .arg("black")
        .arg(format!("{}{options}", file.display()))
        .args(["16", "16", "--bands", "3"])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
        && std::fs::metadata(&file).is_ok_and(|m| m.len() > 0);
    let _ = std::fs::remove_dir_all(&dir);
    ok
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info(features: &[&str]) -> EngineInfo {
        EngineInfo {
            id: "vips",
            program: "/usr/bin/vips".into(),
            version: "8.16".into(),
            features: features.iter().map(|s| s.to_string()).collect(),
        }
    }

    #[test]
    fn reads_operation_names() {
        let list = "  VipsForeignLoadJpegFile (jpegload), load jpeg from file (.jpg), priority=50\n  VipsForeignSavePngFile (pngsave), save image to png file (.png), priority=0\n  VipsForeignSaveDz (dzsave_target), save image\n";
        let ops = operations_in(list);
        assert!(ops.contains("jpegload") && ops.contains("pngsave"));
        assert!(!ops.contains("dzsave_target"));
    }

    #[test]
    fn heic_writing_needs_a_proven_encoder() {
        let without = Vips.conversions(&info(&["jpegload", "heifsave"]));
        assert!(!without.contains(&(Format::Jpeg, Format::Heic)));
        let with = Vips.conversions(&info(&["jpegload", "heifsave", "encode:heic"]));
        assert!(with.contains(&(Format::Jpeg, Format::Heic)));
    }

    #[test]
    fn jpeg_flattens_on_white() {
        let plan = Vips
            .plan(
                &info(&["pngload", "jpegsave"]),
                Format::Png,
                Format::Jpeg,
                &Paths {
                    input: "/in/input.png".as_ref(),
                    out_dir: "/out".as_ref(),
                },
            )
            .unwrap();
        let Step::Run { args, .. } = &plan.steps[0] else {
            panic!()
        };
        assert_eq!(args[2], "/out/out.jpg[Q=90,background=255]");
    }
}
