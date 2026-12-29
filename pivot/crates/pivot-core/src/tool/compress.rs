// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Compress: a smaller file in the same format.
//!
//! - Pictures go through vips, turned upright first so removing the details
//!   never leaves a photo on its side, and keeping the colour profile so
//!   colours do not shift.
//! - Video goes through FFmpeg: H.264 (or VP9 for WebM) at a quality per
//!   level, optionally no taller than a chosen height, sound re-encoded.
//! - Audio goes through FFmpeg at a lower bitrate in the same codec.
//! - PDF goes through Ghostscript, which resamples and recompresses the
//!   pictures in it; text and drawings stay sharp.

use std::ffi::OsString;

use super::{OptionSpec, OptionValue, Options, Tool};
use crate::engine::ffmpeg::file_url;
use crate::engine::{EngineInfo, Output, Paths, Plan, PlanError, Step, ghostscript, vips};
use crate::format::{Family, Format};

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

/// Video in containers that keep H.264 or VP9 as they are.
pub(super) const VIDEOS: [Format; 4] = [Format::Mp4, Format::Mov, Format::Mkv, Format::Webm];

/// Audio with a lossy codec, where a lower bitrate is smaller. Lossless
/// audio (FLAC, WAV) has nothing to give up in its own format.
const SOUNDS: [Format; 4] = [Format::Mp3, Format::M4a, Format::Ogg, Format::Opus];

/// The encoders a format needs, from what the FFmpeg probe found.
pub(super) fn encoders(from: Format) -> &'static [&'static str] {
    match from {
        Format::Mp4 | Format::Mov | Format::Mkv => &["libx264", "aac"],
        Format::Webm => &["libvpx-vp9", "libopus"],
        Format::Mp3 => &["libmp3lame"],
        Format::M4a => &["aac"],
        Format::Ogg => &["libvorbis"],
        Format::Opus => &["libopus"],
        _ => &[],
    }
}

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
        } else if VIDEOS.contains(&from) || SOUNDS.contains(&from) {
            &["ffmpeg"]
        } else if from == Format::Pdf {
            &["ghostscript"]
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
            "ffmpeg" => {
                (VIDEOS.contains(&from) || SOUNDS.contains(&from))
                    && encoders(from).iter().all(|e| info.features.contains(*e))
            }
            "ghostscript" => from == Format::Pdf,
            _ => false,
        }
    }

    fn options(&self, formats: &[Format]) -> Vec<OptionSpec> {
        let mut options = vec![OptionSpec::choice(
            "level",
            "How much",
            &[
                ("light", "A little, best quality"),
                ("balanced", "Balanced"),
                ("strong", "As small as possible"),
            ],
            "balanced",
        )];
        if formats.iter().any(|f| f.family() == Family::Video) {
            options.push(OptionSpec::choice(
                "height",
                "Picture size",
                &[
                    ("original", "As it is"),
                    ("1080", "Full HD (1080p) at most"),
                    ("720", "HD (720p) at most"),
                    ("480", "480p at most"),
                ],
                "original",
            ));
        }
        // A PDF's details (title, author) are what it is found by, so they
        // stay; the choice is offered only for pictures, video and sound.
        if formats.iter().any(|f| *f != Format::Pdf) {
            options.push(OptionSpec::toggle(
                "strip_metadata",
                "Remove hidden details such as location and camera",
                true,
            ));
        }
        options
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
        let level = match options.get("level").and_then(OptionValue::as_text) {
            Some("light") => 0,
            Some("strong") => 2,
            _ => 1,
        };
        let strip = options
            .get("strip_metadata")
            .and_then(OptionValue::as_bool)
            .unwrap_or(true);
        let height = options
            .get("height")
            .and_then(OptionValue::as_text)
            .and_then(|h| h.parse::<u32>().ok());
        let name = format!("out.{}", from.ext());
        let args = match info.id {
            "vips" => picture_args(from, info, level, strip, paths, &name)?,
            "ghostscript" => pdf_args(level, paths, &name),
            _ => ffmpeg_args(from, level, strip, height, paths, &name)?,
        };
        Ok(Plan {
            steps: vec![Step::Run {
                program: info.program.clone(),
                args,
            }],
            output: Output::File(name),
        })
    }
}

fn picture_args(
    from: Format,
    info: &EngineInfo,
    level: usize,
    strip: bool,
    paths: &Paths,
    name: &str,
) -> Result<Vec<OsString>, PlanError> {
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
    let mut target = paths.out_dir.join(name).into_os_string();
    target.push(format!("[{}]", saver.join(",")));
    Ok(vec![
        OsString::from("autorot"),
        paths.input.as_os_str().to_owned(),
        target,
    ])
}

/// Ghostscript's presets: pictures at 300, 150 and 72 dpi.
fn pdf_args(level: usize, paths: &Paths, name: &str) -> Vec<OsString> {
    let preset = ["/printer", "/ebook", "/screen"][level];
    let mut args: Vec<OsString> = [
        "-sDEVICE=pdfwrite",
        "-dCompatibilityLevel=1.5",
        &format!("-dPDFSETTINGS={preset}"),
        // The presets turn colours into sRGB. Ghostscript 10 fails on some
        // drawings while doing so ("error executing PDF token") and leaves
        // them out of the page without an error, as it did to every figure
        // of a matplotlib-drawn paper in the quality review. Colours are
        // kept as they are; the pictures still shrink.
        "-sColorConversionStrategy=LeaveColorUnchanged",
        "-dNOPAUSE",
        "-dBATCH",
        "-dSAFER",
        // Page messages go where progress is read.
        "-sstdout=%stderr",
    ]
    .map(OsString::from)
    .to_vec();
    args.push(ghostscript::output_file(&paths.out_dir.join(name)));
    // Everything after -f is a file, even a name that starts with "-".
    args.push(OsString::from("-f"));
    args.push(paths.input.as_os_str().to_owned());
    args
}

fn ffmpeg_args(
    from: Format,
    level: usize,
    strip: bool,
    height: Option<u32>,
    paths: &Paths,
    name: &str,
) -> Result<Vec<OsString>, PlanError> {
    // Codec arguments; the paths are added around them as they are, so a
    // folder name that is not UTF-8 still works.
    let mut a: Vec<String> = Vec::new();
    let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    match from.family() {
        Family::Video => {
            // The first picture and sound only; sizes stay even.
            a.extend(s(&["-map", "0:v:0", "-map", "0:a:0?"]));
            let scale = match height {
                Some(h) => format!("scale=-2:'trunc(min(ih,{h})/2)*2'"),
                None => "scale=trunc(iw/2)*2:trunc(ih/2)*2".into(),
            };
            if from == Format::Webm {
                let crf = [34, 38, 44][level].to_string();
                let audio = ["128k", "96k", "64k"][level];
                a.extend(s(&[
                    "-c:v",
                    "libvpx-vp9",
                    "-crf",
                    &crf,
                    "-b:v",
                    "0",
                    "-row-mt",
                    "1",
                ]));
                a.extend(s(&["-c:a", "libopus", "-b:a", audio]));
            } else {
                let crf = [23, 28, 32][level].to_string();
                let audio = ["160k", "128k", "96k"][level];
                a.extend(s(&["-c:v", "libx264", "-preset", "medium", "-crf", &crf]));
                a.extend(s(&["-c:a", "aac", "-b:a", audio]));
            }
            a.extend(s(&["-pix_fmt", "yuv420p", "-vf", &scale]));
            if matches!(from, Format::Mp4 | Format::Mov) {
                a.extend(s(&["-movflags", "+faststart"]));
            }
        }
        Family::Audio => {
            // The sound only: cover art would need re-muxing per container.
            a.extend(s(&["-map", "0:a:0"]));
            a.extend(match from {
                Format::Mp3 => s(&["-c:a", "libmp3lame", "-q:a", ["4", "6", "8"][level]]),
                Format::M4a => s(&["-c:a", "aac", "-b:a", ["160k", "128k", "96k"][level]]),
                Format::Ogg => s(&["-c:a", "libvorbis", "-q:a", ["4", "3", "1"][level]]),
                Format::Opus => s(&["-c:a", "libopus", "-b:a", ["128k", "96k", "64k"][level]]),
                _ => return Err(PlanError::Unsupported),
            });
        }
        _ => return Err(PlanError::Unsupported),
    }
    a.extend(s(&["-map_metadata", if strip { "-1" } else { "0" }]));
    let mut out: Vec<OsString> = [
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
    out.push(file_url(paths.input));
    out.extend(a.into_iter().map(OsString::from));
    let mut target = OsString::from("file:");
    target.push(paths.out_dir.join(name));
    out.push(target);
    Ok(out)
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
        let options = resolve(&Compress.options(&[from]), &given).unwrap();
        let plan = Compress
            .plan(
                from,
                info,
                &options,
                &Default::default(),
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
        assert_eq!(Compress.engines(Format::Mp3), ["ffmpeg"]);
        assert!(Compress.engines(Format::Flac).is_empty(), "lossless audio");
    }

    fn ffmpeg(features: &[&str]) -> EngineInfo {
        EngineInfo {
            id: "ffmpeg",
            program: "/usr/bin/ffmpeg".into(),
            version: "8".into(),
            features: features.iter().map(|s| s.to_string()).collect(),
        }
    }

    fn after<'a>(args: &'a [String], flag: &str) -> &'a str {
        let i = args.iter().position(|a| a == flag).expect(flag);
        &args[i + 1]
    }

    #[test]
    fn video_gets_a_quality_a_height_and_its_own_container() {
        let f = ffmpeg(&["libx264", "aac", "libvpx-vp9", "libopus"]);
        let a = args(Format::Mp4, &f, &[("level", "strong"), ("height", "720")]);
        assert_eq!(after(&a, "-crf"), "32");
        assert_eq!(after(&a, "-c:a"), "aac");
        assert_eq!(after(&a, "-vf"), "scale=-2:'trunc(min(ih,720)/2)*2'");
        assert_eq!(after(&a, "-movflags"), "+faststart");
        assert_eq!(after(&a, "-map_metadata"), "-1");
        assert_eq!(a.last().unwrap(), "file:/out/out.mp4");
        assert_eq!(after(&a, "-i"), "file:/in/input.x");

        let a = args(Format::Webm, &f, &[("strip_metadata", "no")]);
        assert_eq!(after(&a, "-c:v"), "libvpx-vp9");
        assert_eq!(after(&a, "-crf"), "38");
        assert_eq!(after(&a, "-vf"), "scale=trunc(iw/2)*2:trunc(ih/2)*2");
        assert_eq!(after(&a, "-map_metadata"), "0");
        assert!(!a.contains(&"-movflags".to_string()));
    }

    #[test]
    fn audio_keeps_its_codec_at_a_lower_rate() {
        let f = ffmpeg(&["libmp3lame", "aac", "libvorbis", "libopus"]);
        assert_eq!(after(&args(Format::Mp3, &f, &[]), "-q:a"), "6");
        assert_eq!(
            after(&args(Format::M4a, &f, &[("level", "light")]), "-b:a"),
            "160k"
        );
        assert_eq!(
            after(&args(Format::Opus, &f, &[("level", "strong")]), "-b:a"),
            "64k"
        );
        assert!(!args(Format::Ogg, &f, &[]).contains(&"-vf".to_string()));
    }

    #[test]
    fn missing_encoders_and_options_per_format() {
        assert!(
            !Compress.supports(Format::Mp4, &ffmpeg(&["libx264"])),
            "no aac"
        );
        assert!(!Compress.supports(Format::Webm, &ffmpeg(&["libx264", "aac"])));
        assert!(Compress.supports(Format::Mp3, &ffmpeg(&["libmp3lame"])));
        let keys = |formats: &[Format]| -> Vec<String> {
            Compress
                .options(formats)
                .into_iter()
                .map(|o| o.key)
                .collect()
        };
        assert_eq!(keys(&[Format::Jpeg]), ["level", "strip_metadata"]);
        assert_eq!(keys(&[Format::Mp4]), ["level", "height", "strip_metadata"]);
        assert_eq!(
            keys(&[Format::Mp3, Format::Mov]),
            ["level", "height", "strip_metadata"]
        );
        assert_eq!(keys(&[Format::Pdf]), ["level"]);
    }

    fn gs() -> EngineInfo {
        EngineInfo {
            id: "ghostscript",
            program: "/usr/bin/gs".into(),
            version: "10.05.1".into(),
            features: Default::default(),
        }
    }

    #[test]
    fn pdf_goes_through_ghostscript_with_a_preset_per_level() {
        assert_eq!(Compress.engines(Format::Pdf), ["ghostscript"]);
        assert!(Compress.supports(Format::Pdf, &gs()));
        assert!(!Compress.supports(Format::Jpeg, &gs()));
        let a = args(Format::Pdf, &gs(), &[]);
        assert!(a.contains(&"-dPDFSETTINGS=/ebook".to_string()), "{a:?}");
        assert!(a.contains(&"-dSAFER".to_string()));
        // Converting colours can drop whole drawings.
        assert!(a.contains(&"-sColorConversionStrategy=LeaveColorUnchanged".to_string()));
        assert!(a.contains(&"-sOutputFile=/out/out.pdf".to_string()));
        assert_eq!(
            after(&a, "-f"),
            "/in/input.x",
            "the file comes last, after -f"
        );
        let a = args(Format::Pdf, &gs(), &[("level", "strong")]);
        assert!(a.contains(&"-dPDFSETTINGS=/screen".to_string()));
    }
}
