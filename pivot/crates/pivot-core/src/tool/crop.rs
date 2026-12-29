// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Crop: a part of a picture or a video, turned and flipped as asked. It is
//! turned upright first, then turned, then flipped, and the box is cut from
//! what that shows, so it matches what the person saw in the tool window.
//! Pictures go through vips; videos through FFmpeg, their sound copied as
//! it is.

use std::ffi::OsString;

use super::compress::{VIDEOS, encoders};
use super::{Area, Facts, OptionSpec, OptionValue, Options, Tool};
use crate::engine::ffmpeg::file_url;
use crate::engine::{EngineInfo, Output, Paths, Plan, PlanError, Step, vips};
use crate::format::Format;

pub struct Crop;

/// Pictures Crop takes; the same as Resize, for the same reason.
const PICTURES: [Format; 6] = [
    Format::Jpeg,
    Format::Png,
    Format::Webp,
    Format::Heic,
    Format::Avif,
    Format::Tiff,
];

/// The area option's key; windows draw a box editor for it.
pub const AREA: &str = "area";

impl Crop {
    fn area(options: &Options) -> Area {
        options
            .get(AREA)
            .and_then(OptionValue::as_area)
            .unwrap_or(Area::ALL)
    }
    fn text<'a>(options: &'a Options, key: &str, default: &'a str) -> &'a str {
        options
            .get(key)
            .and_then(OptionValue::as_text)
            .unwrap_or(default)
    }
}

impl Tool for Crop {
    fn name(&self) -> &'static str {
        "crop"
    }
    fn label(&self) -> String {
        "Crop".into()
    }
    fn short_label(&self) -> String {
        "Crop".into()
    }
    fn description(&self) -> String {
        "Makes a copy of the part you choose, turned or flipped if you like. The original is kept."
            .into()
    }
    fn icon(&self) -> &'static str {
        "transform-crop"
    }
    fn order(&self) -> i32 {
        3
    }
    fn suffix(&self) -> &'static str {
        "cropped"
    }

    fn check(&self, options: &Options) -> Result<(), String> {
        if Self::area(options).is_all()
            && Self::text(options, "rotate", "0") == "0"
            && Self::text(options, "flip", "none") == "none"
        {
            return Err("Choose a part of the picture, or turn or flip it".into());
        }
        Ok(())
    }

    fn engines(&self, from: Format) -> &'static [&'static str] {
        if PICTURES.contains(&from) {
            &["vips"]
        } else if VIDEOS.contains(&from) {
            &["ffmpeg"]
        } else {
            &[]
        }
    }

    fn supports(&self, from: Format, info: &EngineInfo) -> bool {
        match info.id {
            "vips" => {
                let has = |op: Option<&str>| op.is_some_and(|o| info.features.contains(o));
                PICTURES.contains(&from)
                    && has(vips::loader(from))
                    && has(vips::saver(from))
                    && (!matches!(from, Format::Heic | Format::Avif)
                        || info.features.contains(&format!("encode:{}", from.ext())))
            }
            // The sound is copied, so only the picture's encoder is needed.
            "ffmpeg" => {
                VIDEOS.contains(&from)
                    && encoders(from)
                        .first()
                        .is_some_and(|e| info.features.contains(*e))
            }
            _ => false,
        }
    }

    fn needs_size(&self, from: Format) -> bool {
        PICTURES.contains(&from)
    }

    fn options(&self, _formats: &[Format]) -> Vec<OptionSpec> {
        vec![
            OptionSpec::area(AREA, "Area"),
            OptionSpec::choice(
                "rotate",
                "Turn",
                &[
                    ("0", "Not turned"),
                    ("90", "A quarter turn right"),
                    ("180", "Upside down"),
                    ("270", "A quarter turn left"),
                ],
                "0",
            ),
            OptionSpec::choice(
                "flip",
                "Flip",
                &[
                    ("none", "Not flipped"),
                    ("horizontal", "Left to right"),
                    ("vertical", "Top to bottom"),
                ],
                "none",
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
        if !self.supports(from, info) {
            return Err(PlanError::Unsupported);
        }
        if info.id == "ffmpeg" {
            return Ok(video_plan(from, info, options, paths));
        }
        let Some((width, height)) = facts.size else {
            return Err(PlanError::Unsupported);
        };
        let rotate = Self::text(options, "rotate", "0");
        let flip = Self::text(options, "flip", "none");
        let area = Self::area(options);
        // What the box is drawn on: the picture after turning.
        let (width, height) = match rotate {
            "90" | "270" => (height, width),
            _ => (width, height),
        };

        let mut ops: Vec<Vec<OsString>> = Vec::new();
        match rotate {
            "90" => ops.push(vec!["rot".into(), "d90".into()]),
            "180" => ops.push(vec!["rot".into(), "d180".into()]),
            "270" => ops.push(vec!["rot".into(), "d270".into()]),
            _ => {}
        }
        if matches!(flip, "horizontal" | "vertical") {
            ops.push(vec!["flip".into(), flip.into()]);
        }
        if !area.is_all() {
            let (left, top, w, h) = pixels(area, width, height);
            ops.push(vec![
                "crop".into(),
                left.to_string().into(),
                top.to_string().into(),
                w.to_string().into(),
                h.to_string().into(),
            ]);
        }
        if ops.is_empty() {
            // `check` refuses this; kept safe all the same.
            ops.push(vec!["copy".into()]);
        }

        let name = format!("out.{}", from.ext());
        let mut target = paths.out_dir.join(&name).into_os_string();
        target.push(super::resize::saver_options(from));

        // Upright first: rot, flip and crop do not read the orientation.
        let upright = paths.out_dir.join("step0.v").into_os_string();
        let mut steps = vec![run(
            info,
            vec![
                "autorot".into(),
                paths.input.as_os_str().to_owned(),
                upright.clone(),
            ],
        )];
        let mut from_file = upright;
        let last = ops.len() - 1;
        for (i, op) in ops.into_iter().enumerate() {
            let to = if i == last {
                target.clone()
            } else {
                paths
                    .out_dir
                    .join(format!("step{}.v", i + 1))
                    .into_os_string()
            };
            let mut args = op;
            let rest = args.split_off(1);
            args.push(from_file);
            args.push(to.clone());
            args.extend(rest);
            steps.push(run(info, args));
            from_file = to;
        }
        Ok(Plan {
            steps,
            output: Output::File(name),
        })
    }
}

/// FFmpeg turns a video upright as it reads it; then it is turned, flipped
/// and cut, with sizes kept even for the encoder.
fn video_plan(from: Format, info: &EngineInfo, options: &Options, paths: &Paths) -> Plan {
    let mut filters: Vec<String> = Vec::new();
    match Crop::text(options, "rotate", "0") {
        "90" => filters.push("transpose=clock".into()),
        "180" => filters.push("hflip,vflip".into()),
        "270" => filters.push("transpose=cclock".into()),
        _ => {}
    }
    match Crop::text(options, "flip", "none") {
        "horizontal" => filters.push("hflip".into()),
        "vertical" => filters.push("vflip".into()),
        _ => {}
    }
    let area = Crop::area(options);
    if !area.is_all() {
        filters.push(format!(
            "crop=w='max(2,trunc(iw*{w}/2)*2)':h='max(2,trunc(ih*{h}/2)*2)':x='trunc(iw*{x})':y='trunc(ih*{y})'",
            x = area.x,
            y = area.y,
            w = area.w,
            h = area.h
        ));
    }
    filters.push("scale=trunc(iw/2)*2:trunc(ih/2)*2".into());

    let codec: &[&str] = if from == Format::Webm {
        &[
            "-c:v",
            "libvpx-vp9",
            "-crf",
            "30",
            "-b:v",
            "0",
            "-row-mt",
            "1",
        ]
    } else {
        &["-c:v", "libx264", "-preset", "medium", "-crf", "18"]
    };
    let name = format!("out.{}", from.ext());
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
    let mut rest: Vec<&str> = vec!["-map", "0:v:0", "-map", "0:a?", "-c:a", "copy"];
    rest.extend_from_slice(codec);
    let vf = filters.join(",");
    rest.extend_from_slice(&["-pix_fmt", "yuv420p", "-vf", &vf, "-map_metadata", "0"]);
    if matches!(from, Format::Mp4 | Format::Mov) {
        rest.extend_from_slice(&["-movflags", "+faststart"]);
    }
    args.extend(rest.into_iter().map(OsString::from));
    let mut target = OsString::from("file:");
    target.push(paths.out_dir.join(&name));
    args.push(target);
    Plan {
        steps: vec![run(info, args)],
        output: Output::File(name),
    }
}

/// The box in whole pixels, at least one pixel, inside the picture.
fn pixels(area: Area, width: u32, height: u32) -> (u32, u32, u32, u32) {
    let side = |start: f64, length: f64, full: u32| {
        let full_f = f64::from(full);
        let a = (start * full_f).round().clamp(0.0, full_f - 1.0) as u32;
        let b = ((start + length) * full_f).round().clamp(0.0, full_f) as u32;
        (a, b.max(a + 1) - a)
    };
    let (left, w) = side(area.x, area.w, width);
    let (top, h) = side(area.y, area.h, height);
    (left, top, w, h)
}

fn run(info: &EngineInfo, args: Vec<OsString>) -> Step {
    Step::Run {
        program: info.program.clone(),
        args,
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
            features: ["jpegload", "jpegsave", "pngload", "pngsave"]
                .iter()
                .map(|s| s.to_string())
                .collect(),
        }
    }

    fn options(set: &[(&str, &str)]) -> Options {
        let given = set
            .iter()
            .map(|(k, v)| (k.to_string(), OptionValue::parse(v)))
            .collect();
        resolve(&Crop.options(&[Format::Jpeg]), &given).unwrap()
    }

    fn steps(set: &[(&str, &str)], size: (u32, u32)) -> Vec<Vec<String>> {
        let plan = Crop
            .plan(
                Format::Jpeg,
                &info(),
                &options(set),
                &Facts {
                    size: Some(size),
                    ..Default::default()
                },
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
    fn crops_the_upright_picture() {
        let s = steps(&[("area", "0.25,0,0.5,1")], (960, 640));
        assert_eq!(s[0], ["autorot", "/in/input.x", "/out/step0.v"]);
        assert_eq!(
            s[1],
            [
                "crop",
                "/out/step0.v",
                "/out/out.jpg[Q=90,optimize_coding]",
                "240",
                "0",
                "480",
                "640"
            ]
        );
    }

    #[test]
    fn turns_then_flips_then_crops_what_that_shows() {
        let s = steps(
            &[
                ("rotate", "90"),
                ("flip", "horizontal"),
                ("area", "0,0,1,0.5"),
            ],
            (960, 640),
        );
        assert_eq!(s.len(), 4);
        assert_eq!(s[1], ["rot", "/out/step0.v", "/out/step1.v", "d90"]);
        assert_eq!(s[2], ["flip", "/out/step1.v", "/out/step2.v", "horizontal"]);
        // Turned, the picture is 640 wide and 960 high.
        assert_eq!(&s[3][3..], ["0", "0", "640", "480"]);
    }

    #[test]
    fn a_whole_area_is_not_cut() {
        let s = steps(&[("rotate", "180")], (10, 10));
        assert_eq!(s.len(), 2);
        assert_eq!(s[1][0], "rot");
        assert!(s[1][2].starts_with("/out/out.jpg"));
    }

    #[test]
    fn nothing_to_change_is_refused() {
        assert!(Crop.check(&options(&[])).is_err());
        assert!(Crop.check(&options(&[("flip", "vertical")])).is_ok());
        assert!(Crop.check(&options(&[("area", "0,0,0.5,0.5")])).is_ok());
    }

    #[test]
    fn areas_outside_the_picture_are_refused() {
        let o = Crop.options(&[Format::Jpeg]);
        for bad in ["0.5,0,0.6,1", "0,0,0,1", "-0.1,0,0.5,0.5", "1,2,3", "x"] {
            let given = [("area".to_string(), OptionValue::Text(bad.into()))].into();
            assert!(resolve(&o, &given).is_err(), "{bad}");
        }
        let json = r#"{"x":0.1,"y":0.2,"w":0.3,"h":0.4}"#;
        let given = [("area".to_string(), OptionValue::Text(json.into()))].into();
        assert!(resolve(&o, &given).is_ok());
    }

    #[test]
    fn a_video_is_turned_flipped_and_cut_by_ffmpeg() {
        let ffmpeg = EngineInfo {
            id: "ffmpeg",
            program: "/usr/bin/ffmpeg".into(),
            version: "7.1".into(),
            features: ["libx264", "aac"].iter().map(|s| s.to_string()).collect(),
        };
        assert!(Crop.supports(Format::Mp4, &ffmpeg));
        assert!(!Crop.supports(Format::Webm, &ffmpeg), "no VP9 encoder");
        assert!(!Crop.needs_size(Format::Mp4));
        let plan = Crop
            .plan(
                Format::Mp4,
                &ffmpeg,
                &options(&[
                    ("rotate", "270"),
                    ("flip", "vertical"),
                    ("area", "0.5,0,0.5,1"),
                ]),
                &Facts::default(),
                &Paths {
                    input: Path::new("/in/input.mp4"),
                    out_dir: Path::new("/out"),
                },
            )
            .unwrap();
        let Step::Run { args, .. } = &plan.steps[0] else {
            panic!("a command")
        };
        let args: Vec<String> = args.iter().map(|a| a.to_string_lossy().into()).collect();
        let vf = &args[args.iter().position(|a| a == "-vf").unwrap() + 1];
        assert_eq!(
            vf,
            "transpose=cclock,vflip,crop=w='max(2,trunc(iw*0.5/2)*2)':h='max(2,trunc(ih*1/2)*2)':x='trunc(iw*0.5)':y='trunc(ih*0)',scale=trunc(iw/2)*2:trunc(ih/2)*2"
        );
        assert!(
            args.windows(2).any(|w| w == ["-c:a", "copy"]),
            "sound as it is"
        );
        assert_eq!(args.last().unwrap(), "file:/out/out.mp4");
    }

    #[test]
    fn tiny_boxes_keep_a_pixel() {
        assert_eq!(
            pixels(
                Area {
                    x: 0.9999,
                    y: 0.0,
                    w: 0.0001,
                    h: 0.0001
                },
                100,
                100
            ),
            (99, 0, 1, 1)
        );
    }
}
