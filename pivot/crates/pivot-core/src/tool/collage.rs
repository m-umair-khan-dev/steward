// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Collage: pictures in a grid, one picture, in the order given. Each is
//! turned upright and cut to a square (or kept whole on a square), then
//! vips joins them with even gaps and a border.

use std::ffi::OsString;

use super::{Facts, OptionSpec, OptionValue, Options, Tool};
use crate::engine::{EngineInfo, Output, Paths, Plan, PlanError, Step, vips};
use crate::format::Format;

pub struct Collage;

const PICTURES: [Format; 7] = [
    Format::Jpeg,
    Format::Png,
    Format::Webp,
    Format::Heic,
    Format::Avif,
    Format::Tiff,
    Format::Gif,
];

const CELLS: &str = "cells";

/// Each picture's square, in pixels.
const CELL: u32 = 800;

/// Columns for `n` pictures: as square a grid as fits.
fn columns(n: usize) -> usize {
    (n as f64).sqrt().ceil().max(1.0) as usize
}

impl Tool for Collage {
    fn name(&self) -> &'static str {
        "collage"
    }
    fn label(&self) -> String {
        "Make Collage".into()
    }
    fn short_label(&self) -> String {
        "Make".into()
    }
    fn description(&self) -> String {
        "Makes one picture of these in a grid, in this order.".into()
    }
    fn icon(&self) -> &'static str {
        "view-grid"
    }
    fn order(&self) -> i32 {
        15
    }
    fn suffix(&self) -> &'static str {
        "collage"
    }
    fn output(&self, _from: Format) -> Format {
        Format::Jpeg
    }
    fn combines(&self) -> bool {
        true
    }
    fn min_inputs(&self) -> usize {
        2
    }

    fn engines(&self, from: Format) -> &'static [&'static str] {
        if PICTURES.contains(&from) {
            &["vips"]
        } else {
            &[]
        }
    }

    fn supports(&self, from: Format, info: &EngineInfo) -> bool {
        info.id == "vips"
            && PICTURES.contains(&from)
            && vips::loader(from).is_some_and(|l| info.features.contains(l))
            && info.features.contains("jpegsave")
    }

    fn options(&self, _formats: &[Format]) -> Vec<OptionSpec> {
        vec![
            OptionSpec::choice(
                "fit",
                "Each picture",
                &[("fill", "Fills its square"), ("whole", "Shown whole")],
                "fill",
            ),
            OptionSpec::choice(
                "gap",
                "Gaps",
                &[("none", "None"), ("thin", "Thin"), ("wide", "Wide")],
                "thin",
            ),
            OptionSpec::choice(
                "background",
                "Background",
                &[("white", "White"), ("black", "Black")],
                "white",
            ),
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
        if !self.supports(from, info) || facts.inputs.len() < 2 {
            return Err(PlanError::Unsupported);
        }
        let text = |k: &str, d: &'static str| {
            options
                .get(k)
                .and_then(OptionValue::as_text)
                .unwrap_or(d)
                .to_string()
        };
        let gap: u32 = match text("gap", "thin").as_str() {
            "none" => 0,
            "wide" => 48,
            _ => 16,
        };
        let background = if text("background", "white") == "black" {
            "0 0 0"
        } else {
            "255 255 255"
        };
        let whole = text("fit", "fill") == "whole";
        let n = facts.inputs.len();
        let across = columns(n);
        let down = n.div_ceil(across);
        // See-through parts take the background.
        let flat = if background == "0 0 0" { 0 } else { 255 };
        // A JPEG cell lays any see-through part on the background, so every
        // cell ends with the same bands and they join.
        let cell = |i: usize| paths.out_dir.join(CELLS).join(format!("{:04}.jpg", i + 1));
        let run = |args: Vec<OsString>| Step::Run {
            program: info.program.clone(),
            args,
        };
        let mut steps = vec![Step::MakeDir(CELLS)];
        for (i, input) in facts.inputs.iter().enumerate() {
            let size = CELL.to_string();
            let mut saved = cell(i).into_os_string();
            saved.push(format!("[Q=95,background={flat}]"));
            let mut args: Vec<OsString> = vec![
                "thumbnail".into(),
                input.as_os_str().to_owned(),
                saved,
                size.clone().into(),
                "--height".into(),
                size.into(),
            ];
            if !whole {
                args.extend(["--crop".into(), "centre".into()]);
            }
            steps.push(run(args));
            // Whole pictures sit in the middle of their square; grey cells
            // are made RGB so they join.
            let squared = paths.out_dir.join(CELLS).join(format!("{:04}s.v", i + 1));
            steps.push(run(vec![
                "gravity".into(),
                cell(i).into_os_string(),
                squared.clone().into_os_string(),
                "centre".into(),
                CELL.to_string().into(),
                CELL.to_string().into(),
                "--extend".into(),
                "background".into(),
                "--background".into(),
                background.into(),
            ]));
            steps.push(run(vec![
                "colourspace".into(),
                squared.into_os_string(),
                paths
                    .out_dir
                    .join(CELLS)
                    .join(format!("{:04}c.v", i + 1))
                    .into_os_string(),
                "srgb".into(),
            ]));
        }
        let list: Vec<String> = (0..n)
            .map(|i| {
                paths
                    .out_dir
                    .join(CELLS)
                    .join(format!("{:04}c.v", i + 1))
                    .to_string_lossy()
                    .into_owned()
            })
            .collect();
        let joined = paths.out_dir.join("joined.v");
        steps.push(run(vec![
            "arrayjoin".into(),
            list.join(" ").into(),
            joined.clone().into_os_string(),
            "--across".into(),
            across.to_string().into(),
            "--shim".into(),
            gap.to_string().into(),
            "--background".into(),
            background.into(),
        ]));
        // A border as wide as the gaps.
        let width = across as u32 * CELL + (across as u32 - 1) * gap + 2 * gap;
        let height = down as u32 * CELL + (down as u32 - 1) * gap + 2 * gap;
        let mut target = paths.out_dir.join("out.jpg").into_os_string();
        target.push(format!("[Q=90,optimize_coding,strip,background={flat}]"));
        steps.push(run(vec![
            "embed".into(),
            joined.into_os_string(),
            target,
            gap.to_string().into(),
            gap.to_string().into(),
            width.to_string().into(),
            height.to_string().into(),
            "--extend".into(),
            "background".into(),
            "--background".into(),
            background.into(),
        ]));
        Ok(Plan {
            steps,
            output: Output::File("out.jpg".into()),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn as_square_a_grid_as_fits() {
        assert_eq!(columns(2), 2);
        assert_eq!(columns(4), 2);
        assert_eq!(columns(5), 3);
        assert_eq!(columns(9), 3);
        assert_eq!(columns(10), 4);
    }
}
