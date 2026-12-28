// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tools with real engines (P5 scenarios PV5-01 to PV5-03 and PV5-05 to
//! PV5-09; PV5-04 is the D-Bus test). As in `engines.rs`, the engines make
//! their own samples, `PIVOT_REQUIRE_ENGINES=1` turns a missing engine into
//! a failure, and `PIVOT_NO_SANDBOX=1` runs the same tests unsandboxed.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};

use pivot_core::format::{Format, sniff};
use pivot_core::job::{ErrorCode, Runner, State};
use pivot_core::tool::{OptionValue, Options};
use pivot_core::{Cancel, JobResult, OperationId, Request};

fn temp(tag: &str) -> PathBuf {
    static N: AtomicU32 = AtomicU32::new(0);
    let d = std::env::temp_dir().join(format!(
        "pivot-t-{tag}-{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// The runner, or `None` (skipped) when the engine is missing outside the
/// dev image.
fn runner_with(engine: &str) -> Option<Runner> {
    let r = Runner::detect();
    if r.registry.engines.iter().any(|(_, i)| i.id == engine) {
        return Some(r);
    }
    assert!(
        std::env::var_os("PIVOT_REQUIRE_ENGINES").is_none(),
        "{engine} is missing"
    );
    eprintln!("skipped: {engine} is missing");
    None
}

fn runner_with_vips() -> Option<Runner> {
    runner_with("vips")
}

fn ffmpeg(args: &[&str]) {
    let out = Command::new("ffmpeg")
        .args(["-nostdin", "-hide_banner", "-loglevel", "error", "-y"])
        .args(args)
        .output()
        .expect("ffmpeg runs");
    assert!(
        out.status.success(),
        "ffmpeg {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// The height of a video's first picture.
fn height(video: &Path) -> u32 {
    let out = Command::new("ffprobe")
        .args([
            "-v",
            "error",
            "-select_streams",
            "v:0",
            "-show_entries",
            "stream=height",
        ])
        .args(["-of", "csv=p=0"])
        .arg(video)
        .output()
        .expect("ffprobe runs");
    String::from_utf8_lossy(&out.stdout)
        .trim()
        .parse()
        .expect("a height")
}

fn vips(args: &[&str]) {
    let out = Command::new("vips").args(args).output().expect("vips runs");
    assert!(
        out.status.success(),
        "vips {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

fn compress(r: &Runner, input: &Path, set: &[(&str, &str)]) -> JobResult {
    compress_watching(r, input, set, &mut |_| {})
}

fn compress_watching(
    r: &Runner,
    input: &Path,
    set: &[(&str, &str)],
    seen: &mut dyn FnMut(Option<f64>),
) -> JobResult {
    let options: Options = set
        .iter()
        .map(|(k, v)| (k.to_string(), OptionValue::parse(v)))
        .collect();
    r.run(
        &Request {
            operation: OperationId::tool("compress"),
            inputs: vec![input.to_path_buf()],
            output_folder: None,
            replace_original: false,
            options,
        },
        &Cancel::default(),
        &mut |p, _| seen(p),
    )
}

fn names(dir: &Path) -> Vec<String> {
    let mut v: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    v.sort();
    v
}

fn size(p: &Path) -> u64 {
    std::fs::metadata(p).unwrap().len()
}

#[test]
fn pv5_01_compress_makes_a_smaller_copy_beside_the_original() {
    let Some(r) = runner_with_vips() else { return };
    let d = temp("compress");
    let photo = d.join("holiday.jpg");
    vips(&[
        "gaussnoise",
        &format!("{}[Q=98]", photo.display()),
        "800",
        "600",
    ]);
    let drawing = d.join("plan.png");
    vips(&[
        "gaussnoise",
        &format!("{}[compression=0]", drawing.display()),
        "300",
        "200",
    ]);
    let before = (size(&photo), size(&drawing));

    let result = compress(&r, &photo, &[]);
    assert_eq!(result.state, State::Done, "{:?}", result.error);
    let made = d.join("holiday (compressed).jpg");
    assert_eq!(result.outputs[0].bytes, Some(size(&made)));
    assert_eq!(sniff(&made).unwrap(), Some(Format::Jpeg));
    assert!(size(&made) < before.0, "{} < {}", size(&made), before.0);

    let result = compress(&r, &drawing, &[("level", "light")]);
    assert_eq!(result.state, State::Done, "{:?}", result.error);
    let made_png = d.join("plan (compressed).png");
    assert_eq!(sniff(&made_png).unwrap(), Some(Format::Png));
    assert!(size(&made_png) < before.1);

    // A second run never overwrites the first.
    assert_eq!(compress(&r, &photo, &[]).state, State::Done);
    assert_eq!(
        names(&d),
        [
            "holiday (compressed) (2).jpg",
            "holiday (compressed).jpg",
            "holiday.jpg",
            "plan (compressed).png",
            "plan.png"
        ]
    );
    assert_eq!(
        (size(&photo), size(&drawing)),
        before,
        "originals untouched"
    );
}

#[test]
fn pv5_02_a_bad_option_is_refused_before_anything_runs() {
    let Some(r) = runner_with_vips() else { return };
    let d = temp("options");
    let photo = d.join("a.jpg");
    vips(&["black", photo.to_str().unwrap(), "16", "16"]);
    let result = compress(&r, &photo, &[("level", "huge")]);
    assert_eq!(result.state, State::Failed);
    let error = result.error.unwrap();
    assert_eq!(error.code, ErrorCode::InvalidOptions);
    assert!(
        error.message.contains("light, balanced, strong"),
        "{}",
        error.message
    );
    assert_eq!(names(&d), ["a.jpg"]);
    // Keys the tool does not read are ignored, as the job schema says.
    assert_eq!(
        compress(&r, &photo, &[("colour", "red")]).state,
        State::Done
    );
}

#[test]
fn pv5_03_a_file_compress_cannot_take_is_told_so() {
    let Some(r) = runner_with_vips() else { return };
    let d = temp("refuse");
    let subtitles = d.join("talk.srt");
    std::fs::write(&subtitles, "1\n00:00:01,000 --> 00:00:02,000\nHello\n").unwrap();
    let result = compress(&r, &subtitles, &[]);
    assert_eq!(result.state, State::Failed);
    let error = result.error.unwrap();
    assert_eq!(error.code, ErrorCode::UnsupportedInput, "{}", error.message);
    assert_eq!(names(&d), ["talk.srt"]);
}

#[test]
fn pv5_05_compress_makes_a_video_smaller_and_no_taller_than_asked() {
    let Some(r) = runner_with("ffmpeg") else {
        return;
    };
    let d = temp("video");
    let film = d.join("trip.mp4");
    let path = film.to_str().unwrap();
    ffmpeg(&[
        "-f",
        "lavfi",
        "-i",
        "testsrc2=size=1280x720:rate=24:duration=2",
        "-f",
        "lavfi",
        "-i",
        "sine=frequency=440:duration=2",
        "-c:v",
        "libx264",
        "-preset",
        "ultrafast",
        "-crf",
        "10",
        "-pix_fmt",
        "yuv420p",
        "-c:a",
        "aac",
        "-b:a",
        "256k",
        path,
    ]);
    let before = size(&film);

    let mut partway = false;
    let result = compress_watching(
        &r,
        &film,
        &[("level", "strong"), ("height", "480")],
        &mut |p| {
            partway |= p.is_some_and(|p| p > 0.0 && p < 1.0);
        },
    );
    assert_eq!(result.state, State::Done, "{:?}", result.error);
    let made = d.join("trip (compressed).mp4");
    assert_eq!(sniff(&made).unwrap(), Some(Format::Mp4));
    assert!(size(&made) < before, "{} < {before}", size(&made));
    assert_eq!(height(&made), 480);
    assert!(partway, "progress is reported while FFmpeg works");
    assert_eq!(size(&film), before, "the original stays");
}

#[test]
fn pv5_06_compress_makes_sound_smaller_in_its_own_format() {
    let Some(r) = runner_with("ffmpeg") else {
        return;
    };
    let d = temp("audio");
    let song = d.join("song.mp3");
    ffmpeg(&[
        "-f",
        "lavfi",
        "-i",
        "sine=frequency=330:duration=6",
        "-c:a",
        "libmp3lame",
        "-b:a",
        "320k",
        song.to_str().unwrap(),
    ]);
    let before = size(&song);
    let result = compress(&r, &song, &[]);
    assert_eq!(result.state, State::Done, "{:?}", result.error);
    let made = d.join("song (compressed).mp3");
    assert_eq!(sniff(&made).unwrap(), Some(Format::Mp3));
    assert!(size(&made) < before, "{} < {before}", size(&made));
    // A video-only option is ignored for sound, as unknown keys are.
    assert_eq!(compress(&r, &song, &[("height", "720")]).state, State::Done);
}

/// A PDF with `pages` pages, each showing `jpeg` (w × h pixels) on a
/// page 600 pt wide and of the photo's shape (600 × 450 for 4:3), written
/// by hand so no other engine is needed.
fn pdf_with_photo(path: &Path, jpeg: &[u8], w: u32, h: u32, pages: usize) {
    let mut objects: Vec<Vec<u8>> = Vec::new();
    let kids: Vec<String> = (0..pages).map(|i| format!("{} 0 R", 4 + i)).collect();
    objects.push(b"<< /Type /Catalog /Pages 2 0 R >>".to_vec());
    objects.push(
        format!(
            "<< /Type /Pages /Kids [{}] /Count {pages} >>",
            kids.join(" ")
        )
        .into_bytes(),
    );
    let mut image = format!(
        "<< /Type /XObject /Subtype /Image /Width {w} /Height {h} /ColorSpace /DeviceRGB \
         /BitsPerComponent 8 /Filter /DCTDecode /Length {} >>\nstream\n",
        jpeg.len()
    )
    .into_bytes();
    image.extend_from_slice(jpeg);
    image.extend_from_slice(b"\nendstream");
    objects.push(image);
    let content_id = 4 + pages;
    // 600 points wide, as tall as the photo's shape asks.
    let page_h = (600 * h).div_ceil(w);
    for _ in 0..pages {
        objects.push(
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 600 {page_h}] \
                 /Resources << /XObject << /Im 3 0 R >> >> /Contents {content_id} 0 R >>"
            )
            .into_bytes(),
        );
    }
    let draw = format!("q 600 0 0 {page_h} 0 0 cm /Im Do Q");
    objects.push(format!("<< /Length {} >>\nstream\n{draw}\nendstream", draw.len()).into_bytes());

    let mut pdf = b"%PDF-1.4\n".to_vec();
    let mut offsets = Vec::new();
    for (i, body) in objects.iter().enumerate() {
        offsets.push(pdf.len());
        pdf.extend_from_slice(format!("{} 0 obj\n", i + 1).as_bytes());
        pdf.extend_from_slice(body);
        pdf.extend_from_slice(b"\nendobj\n");
    }
    let xref = pdf.len();
    pdf.extend_from_slice(
        format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).as_bytes(),
    );
    for o in offsets {
        pdf.extend_from_slice(format!("{o:010} 00000 n \n").as_bytes());
    }
    pdf.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            objects.len() + 1
        )
        .as_bytes(),
    );
    std::fs::write(path, pdf).unwrap();
}

#[test]
fn pv5_07_compress_makes_a_pdf_smaller_page_by_page() {
    let Some(r) = runner_with("ghostscript") else {
        return;
    };
    // The photo is made by vips; without it there is nothing to put inside.
    if runner_with("vips").is_none() {
        return;
    }
    let d = temp("pdf");
    let photo = d.join("photo.jpg");
    vips(&[
        "gaussnoise",
        &format!("{}[Q=95]", photo.display()),
        "2000",
        "1500",
    ]);
    let report = d.join("report.pdf");
    pdf_with_photo(&report, &std::fs::read(&photo).unwrap(), 2000, 1500, 2);
    std::fs::remove_file(&photo).unwrap();
    let before = size(&report);

    let mut partway = false;
    let result = compress_watching(&r, &report, &[("level", "strong")], &mut |p| {
        partway |= p.is_some_and(|p| p > 0.0 && p < 1.0);
    });
    assert_eq!(result.state, State::Done, "{:?}", result.error);
    let made = d.join("report (compressed).pdf");
    assert_eq!(sniff(&made).unwrap(), Some(Format::Pdf));
    assert!(
        size(&made) * 2 < before,
        "at 72 dpi the photo is far smaller: {} vs {before}",
        size(&made)
    );
    assert!(partway, "progress is reported page by page");
    assert_eq!(size(&report), before, "the original is untouched");
    assert_eq!(names(&d), ["report (compressed).pdf", "report.pdf"]);

    // A PDF keeps its title and author: there is no hidden-details choice.
    let options = r.registry.tools(Format::Pdf);
    let keys: Vec<_> = options[0].options.iter().map(|o| o.key.as_str()).collect();
    assert_eq!(keys, ["level"]);
}

fn exiftool(args: &[&str]) {
    let out = Command::new("exiftool")
        .args(args)
        .output()
        .expect("exiftool runs");
    assert!(
        out.status.success(),
        "exiftool {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

fn edit(r: &Runner, input: &Path, options: Options) -> JobResult {
    r.run(
        &Request {
            operation: OperationId::tool("metadata"),
            inputs: vec![input.to_path_buf()],
            output_folder: None,
            replace_original: false,
            options,
        },
        &Cancel::default(),
        &mut |_, _| {},
    )
}

fn value_of(fields: &[pivot_core::engine::exiftool::Field], key: &str) -> Option<String> {
    fields
        .iter()
        .find(|f| f.key == key)
        .map(|f| f.value.clone())
}

#[test]
fn pv5_08_metadata_is_read_changed_and_removed_in_a_copy() {
    let Some(r) = runner_with("exiftool") else {
        return;
    };
    if runner_with("vips").is_none() {
        return;
    }
    let d = temp("metadata");
    let photo = d.join("beach.jpg");
    vips(&["black", photo.to_str().unwrap(), "64", "48"]);
    exiftool(&[
        "-q",
        "-overwrite_original",
        "-IFD0:Make=Example Camera",
        "-GPSLatitude=51.5",
        "-GPSLatitudeRef=N",
        "-XMP-dc:Title=Old title",
        "-IFD0:Orientation#=6",
        photo.to_str().unwrap(),
    ]);
    let before = std::fs::read(&photo).unwrap();

    // Reading: grouped, and marked.
    let fields = r.read_metadata(&photo).expect("read");
    assert_eq!(
        value_of(&fields, "IFD0:Make").as_deref(),
        Some("Example Camera")
    );
    assert_eq!(
        value_of(&fields, "XMP-dc:Title").as_deref(),
        Some("Old title")
    );
    let title = fields.iter().find(|f| f.key == "XMP-dc:Title").unwrap();
    assert!(title.editable && title.removable);
    assert!(fields.iter().any(|f| f.group == "GPS"), "{fields:?}");
    assert!(
        fields.iter().all(|f| f.group != "System"),
        "the file on disk is not a stored detail"
    );
    let file_type = fields.iter().find(|f| f.key == "File:FileType").unwrap();
    assert!(!file_type.removable);

    // Changing one field and removing others, in a copy.
    let changes =
        r#"{"XMP-dc:Title": "Summer", "GPS:GPSLatitude": null, "GPS:GPSLatitudeRef": null}"#;
    let result = edit(
        &r,
        &photo,
        [("fields".to_string(), OptionValue::Text(changes.into()))].into(),
    );
    assert_eq!(result.state, State::Done, "{:?}", result.error);
    let edited = d.join("beach (edited).jpg");
    let after = r.read_metadata(&edited).unwrap();
    assert_eq!(value_of(&after, "XMP-dc:Title").as_deref(), Some("Summer"));
    assert_eq!(value_of(&after, "GPS:GPSLatitude"), None);
    assert_eq!(
        value_of(&after, "IFD0:Make").as_deref(),
        Some("Example Camera")
    );
    assert_eq!(
        std::fs::read(&photo).unwrap(),
        before,
        "the original is untouched"
    );

    // Removing everything keeps the photo upright.
    let result = edit(
        &r,
        &photo,
        [("remove_all".to_string(), OptionValue::Bool(true))].into(),
    );
    assert_eq!(result.state, State::Done, "{:?}", result.error);
    let bare = d.join("beach (no metadata).jpg");
    let left = r.read_metadata(&bare).unwrap();
    assert_eq!(value_of(&left, "IFD0:Make"), None, "{left:?}");
    assert_eq!(value_of(&left, "XMP-dc:Title"), None);
    assert!(left.iter().all(|f| f.group != "GPS"));
    assert_eq!(
        value_of(&left, "IFD0:Orientation").as_deref(),
        Some("Rotate 90 CW"),
        "orientation kept"
    );

    // Nothing to change is refused before anything is written.
    let result = edit(&r, &photo, Options::new());
    assert_eq!(result.error.unwrap().code, ErrorCode::InvalidOptions);
    assert_eq!(
        names(&d),
        ["beach (edited).jpg", "beach (no metadata).jpg", "beach.jpg"]
    );

    // Formats ExifTool only reads are not offered.
    assert!(
        !r.registry
            .tools(Format::Mp3)
            .iter()
            .any(|o| o.id == OperationId::tool("metadata"))
    );
}

fn tool(r: &Runner, name: &str, input: &Path, set: &[(&str, &str)]) -> JobResult {
    let options: Options = set
        .iter()
        .map(|(k, v)| (k.to_string(), OptionValue::parse(v)))
        .collect();
    r.run(
        &Request {
            operation: OperationId::tool(name),
            inputs: vec![input.to_path_buf()],
            output_folder: None,
            replace_original: false,
            options,
        },
        &Cancel::default(),
        &mut |_, _| {},
    )
}

/// A picture's width and height, as vips reads them.
fn dimensions(picture: &Path) -> (u32, u32) {
    let field = |f: &str| -> u32 {
        let out = Command::new("vipsheader")
            .args(["-f", f])
            .arg(picture)
            .output()
            .expect("vipsheader runs");
        String::from_utf8_lossy(&out.stdout)
            .trim()
            .parse()
            .expect("a number")
    };
    (field("width"), field("height"))
}

#[test]
fn pv5_09_resize_keeps_proportions_by_side_or_percentage() {
    let Some(r) = runner_with_vips() else { return };
    let d = temp("resize");
    let photo = d.join("wide.jpg");
    vips(&["black", photo.to_str().unwrap(), "1600", "1200"]);

    let result = tool(&r, "resize", &photo, &[("size", "800")]);
    assert_eq!(result.state, State::Done, "{:?}", result.error);
    let made = d.join("wide (resized).jpg");
    assert_eq!(
        dimensions(&made),
        (800, 600),
        "the longest side, proportions kept"
    );
    std::fs::remove_file(&made).unwrap();

    assert_eq!(
        tool(
            &r,
            "resize",
            &photo,
            &[("by", "percent"), ("percent", "25")]
        )
        .state,
        State::Done
    );
    assert_eq!(dimensions(&made), (400, 300));
    std::fs::remove_file(&made).unwrap();

    assert_eq!(
        tool(
            &r,
            "resize",
            &photo,
            &[("by", "height"), ("size", "custom"), ("pixels", "300")]
        )
        .state,
        State::Done
    );
    assert_eq!(dimensions(&made), (400, 300));
    std::fs::remove_file(&made).unwrap();

    // Never larger, unless asked.
    assert_eq!(
        tool(&r, "resize", &photo, &[("by", "width"), ("size", "3840")]).state,
        State::Done
    );
    assert_eq!(dimensions(&made), (1600, 1200));
    std::fs::remove_file(&made).unwrap();
    assert_eq!(
        tool(
            &r,
            "resize",
            &photo,
            &[("by", "width"), ("size", "3840"), ("no_enlarge", "no")]
        )
        .state,
        State::Done
    );
    assert_eq!(dimensions(&made), (3840, 2880));
    assert_eq!(
        dimensions(&photo),
        (1600, 1200),
        "the original is untouched"
    );
}

#[test]
fn pv5_10_crop_cuts_the_box_after_turning_and_flipping() {
    let Some(r) = runner_with_vips() else { return };
    let d = temp("crop");
    let photo = d.join("wide.jpg");
    vips(&["black", photo.to_str().unwrap(), "960", "640"]);
    let made = d.join("wide (cropped).jpg");

    let result = tool(&r, "crop", &photo, &[("area", "0.25,0,0.5,1")]);
    assert_eq!(result.state, State::Done, "{:?}", result.error);
    assert_eq!(dimensions(&made), (480, 640), "the middle half");
    std::fs::remove_file(&made).unwrap();

    // Turned, the picture is 640 by 960; the top half of that is kept.
    let result = tool(
        &r,
        "crop",
        &photo,
        &[
            ("rotate", "90"),
            ("flip", "vertical"),
            ("area", "0,0,1,0.5"),
        ],
    );
    assert_eq!(result.state, State::Done, "{:?}", result.error);
    assert_eq!(dimensions(&made), (640, 480));
    std::fs::remove_file(&made).unwrap();

    // Nothing to change is refused before any work.
    assert_eq!(tool(&r, "crop", &photo, &[]).state, State::Failed);
    assert!(!made.exists());

    // A phone photo stored sideways is cropped as it is shown.
    if Command::new("exiftool").arg("-ver").output().is_ok() {
        let sideways = d.join("phone.jpg");
        vips(&["black", sideways.to_str().unwrap(), "640", "960"]);
        let out = Command::new("exiftool")
            .args(["-q", "-overwrite_original", "-Orientation#=6"])
            .arg(&sideways)
            .output()
            .expect("exiftool runs");
        assert!(out.status.success());
        let result = tool(&r, "crop", &sideways, &[("area", "0,0,0.5,1")]);
        assert_eq!(result.state, State::Done, "{:?}", result.error);
        assert_eq!(
            dimensions(&d.join("phone (cropped).jpg")),
            (480, 640),
            "upright it is 960 wide"
        );
    }
    assert_eq!(dimensions(&photo), (960, 640), "the original is untouched");
}

/// Width and height of a video's first picture, and whether it has sound.
fn video_shape(video: &Path) -> (u32, u32, bool) {
    let probe = |stream: &str, entries: &str| {
        let out = Command::new("ffprobe")
            .args(["-v", "error", "-select_streams", stream])
            .args(["-show_entries", entries, "-of", "csv=p=0"])
            .arg(video)
            .output()
            .expect("ffprobe runs");
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    };
    let size = probe("v:0", "stream=width,height");
    let (w, h) = size.split_once(',').expect("a size");
    (
        w.parse().unwrap(),
        h.parse().unwrap(),
        !probe("a:0", "stream=codec_type").is_empty(),
    )
}

#[test]
fn pv5_11_crop_a_video_after_turning_keeps_its_sound() {
    let Some(r) = runner_with("ffmpeg") else {
        return;
    };
    let d = temp("crop-video");
    let film = d.join("trip.mp4");
    ffmpeg(&[
        "-f",
        "lavfi",
        "-i",
        "testsrc2=size=320x240:rate=24:duration=1",
        "-f",
        "lavfi",
        "-i",
        "sine=frequency=440:duration=1",
        "-c:v",
        "libx264",
        "-preset",
        "ultrafast",
        "-pix_fmt",
        "yuv420p",
        "-c:a",
        "aac",
        film.to_str().unwrap(),
    ]);

    // A frame to draw the box on, upright and at full size.
    let frame = r.preview(&film).expect("a frame");
    assert_eq!(dimensions(&frame), (320, 240));
    assert_eq!(
        r.preview(&frame).unwrap(),
        frame.canonicalize().unwrap(),
        "a picture is itself"
    );

    // Turned right it stands 240 wide; the top half of that is kept.
    let result = tool(
        &r,
        "crop",
        &film,
        &[
            ("rotate", "90"),
            ("flip", "horizontal"),
            ("area", "0,0,1,0.5"),
        ],
    );
    assert_eq!(result.state, State::Done, "{:?}", result.error);
    assert_eq!(
        video_shape(&d.join("trip (cropped).mp4")),
        (240, 160, true),
        "turned, cut, the sound kept"
    );
    assert_eq!(video_shape(&film), (320, 240, true), "the original stays");
}

/// How long a video or recording lasts, in seconds.
fn duration(media: &Path) -> f64 {
    let out = Command::new("ffprobe")
        .args([
            "-v",
            "error",
            "-show_entries",
            "format=duration",
            "-of",
            "csv=p=0",
        ])
        .arg(media)
        .output()
        .expect("ffprobe runs");
    String::from_utf8_lossy(&out.stdout)
        .trim()
        .parse()
        .expect("a duration")
}

#[test]
fn pv5_12_trim_keeps_one_stretch_and_can_drop_silent_ends() {
    let Some(r) = runner_with("ffmpeg") else {
        return;
    };
    let d = temp("trim");
    let film = d.join("trip.mp4");
    ffmpeg(&[
        "-f",
        "lavfi",
        "-i",
        "testsrc2=size=320x240:rate=25:duration=6",
        "-f",
        "lavfi",
        "-i",
        "sine=frequency=440:duration=6",
        "-c:v",
        "libx264",
        "-preset",
        "ultrafast",
        "-pix_fmt",
        "yuv420p",
        "-c:a",
        "aac",
        film.to_str().unwrap(),
    ]);
    // The timeline: how long, and frames to draw it on.
    let line = r.timeline(&film).expect("a timeline");
    assert!((line.duration - 6.0).abs() < 0.1, "{}", line.duration);
    assert!(line.video);
    let strip = line.strip.expect("a strip of frames");
    let (w, h) = dimensions(&strip);
    assert_eq!(h, 90);
    assert!(w >= 10 * 100, "ten frames side by side: {w}");

    let result = tool(&r, "trim", &film, &[("span", "1.5-4")]);
    assert_eq!(result.state, State::Done, "{:?}", result.error);
    let made = d.join("trip (trimmed).mp4");
    assert!((duration(&made) - 2.5).abs() < 0.1, "{}", duration(&made));
    assert_eq!(video_shape(&made), (320, 240, true));

    // Silence, a tone, silence: silent ends go.
    let sound = d.join("talk.flac");
    ffmpeg(&[
        "-f",
        "lavfi",
        "-i",
        "anullsrc=r=44100:cl=mono:d=1,aformat=sample_fmts=s16",
        "-f",
        "lavfi",
        "-i",
        "sine=frequency=440:duration=2:sample_rate=44100",
        "-f",
        "lavfi",
        "-i",
        "anullsrc=r=44100:cl=mono:d=1.5",
        "-filter_complex",
        "[0][1][2]concat=n=3:v=0:a=1",
        sound.to_str().unwrap(),
    ]);
    assert!((duration(&sound) - 4.5).abs() < 0.1);
    let line = r.timeline(&sound).expect("a timeline");
    assert!(!line.video);
    assert_eq!(dimensions(&line.strip.expect("a waveform")), (1200, 120));
    let result = tool(&r, "trim", &sound, &[("silence", "yes")]);
    assert_eq!(result.state, State::Done, "{:?}", result.error);
    let made = d.join("talk (trimmed).flac");
    assert!((duration(&made) - 2.0).abs() < 0.15, "{}", duration(&made));

    // Nothing to cut is refused.
    assert_eq!(tool(&r, "trim", &film, &[]).state, State::Failed);
    assert!((duration(&film) - 6.0).abs() < 0.1, "the original stays");
}

#[test]
fn pv5_13_speed_makes_a_shorter_or_longer_copy_with_or_without_sound() {
    let Some(r) = runner_with("ffmpeg") else {
        return;
    };
    let d = temp("speed");
    let film = d.join("trip.mp4");
    ffmpeg(&[
        "-f",
        "lavfi",
        "-i",
        "testsrc2=size=320x240:rate=25:duration=2",
        "-f",
        "lavfi",
        "-i",
        "sine=frequency=440:duration=2",
        "-c:v",
        "libx264",
        "-preset",
        "ultrafast",
        "-pix_fmt",
        "yuv420p",
        "-c:a",
        "aac",
        film.to_str().unwrap(),
    ]);
    let result = tool(&r, "speed", &film, &[("speed", "2")]);
    assert_eq!(result.state, State::Done, "{:?}", result.error);
    let made = d.join("trip (speed 2x).mp4");
    assert!((duration(&made) - 1.0).abs() < 0.15, "{}", duration(&made));
    assert!(video_shape(&made).2, "the sound kept");

    // A silent video works the same.
    let quiet = d.join("quiet.mp4");
    ffmpeg(&[
        "-f",
        "lavfi",
        "-i",
        "testsrc2=size=320x240:rate=25:duration=2",
        "-c:v",
        "libx264",
        "-preset",
        "ultrafast",
        "-pix_fmt",
        "yuv420p",
        quiet.to_str().unwrap(),
    ]);
    let result = tool(&r, "speed", &quiet, &[("speed", "0.5")]);
    assert_eq!(result.state, State::Done, "{:?}", result.error);
    let made = d.join("quiet (speed 0.5x).mp4");
    assert!((duration(&made) - 4.0).abs() < 0.15, "{}", duration(&made));
    assert!(!video_shape(&made).2);
}

#[test]
fn pv5_14_mute_makes_a_silent_copy_without_encoding_again() {
    let Some(r) = runner_with("ffmpeg") else {
        return;
    };
    let d = temp("mute");
    let film = d.join("trip.mp4");
    ffmpeg(&[
        "-f",
        "lavfi",
        "-i",
        "testsrc2=size=320x240:rate=25:duration=1",
        "-f",
        "lavfi",
        "-i",
        "sine=frequency=440:duration=1",
        "-c:v",
        "libx264",
        "-preset",
        "ultrafast",
        "-pix_fmt",
        "yuv420p",
        "-c:a",
        "aac",
        film.to_str().unwrap(),
    ]);
    let result = tool(&r, "mute", &film, &[]);
    assert_eq!(result.state, State::Done, "{:?}", result.error);
    let made = d.join("trip (muted).mp4");
    assert_eq!(video_shape(&made), (320, 240, false), "no sound");
    assert!(video_shape(&film).2, "the original keeps its sound");
}

#[test]
fn pv5_15_save_frames_as_pictures_one_beside_or_several_in_a_folder() {
    let Some(r) = runner_with("ffmpeg") else {
        return;
    };
    let d = temp("snapshots");
    let film = d.join("trip.mp4");
    ffmpeg(&[
        "-f",
        "lavfi",
        "-i",
        "testsrc2=size=320x240:rate=25:duration=3",
        "-c:v",
        "libx264",
        "-preset",
        "ultrafast",
        "-pix_fmt",
        "yuv420p",
        film.to_str().unwrap(),
    ]);
    // The window's frame at a moment.
    let frame = r.preview_at(&film, Some(1.5)).expect("a frame");
    assert_eq!(dimensions(&frame), (320, 240));

    let result = tool(&r, "snapshots", &film, &[("times", "1.5")]);
    assert_eq!(result.state, State::Done, "{:?}", result.error);
    assert_eq!(dimensions(&d.join("trip (snapshot).png")), (320, 240));

    let result = tool(&r, "snapshots", &film, &[("times", "0.5,2")]);
    assert_eq!(result.state, State::Done, "{:?}", result.error);
    let folder = d.join("trip (snapshots)");
    let mut names: Vec<String> = std::fs::read_dir(&folder)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    assert_eq!(names, ["01 at 0m00.50s.png", "02 at 0m02.00s.png"]);
    assert_eq!(
        tool(&r, "snapshots", &film, &[]).state,
        State::Failed,
        "no frames"
    );
}

#[test]
fn pv5_16_split_into_clips_or_join_the_kept_parts() {
    let Some(r) = runner_with("ffmpeg") else {
        return;
    };
    let d = temp("split");
    let film = d.join("trip.mp4");
    ffmpeg(&[
        "-f",
        "lavfi",
        "-i",
        "testsrc2=size=320x240:rate=25:duration=6",
        "-f",
        "lavfi",
        "-i",
        "sine=frequency=440:duration=6",
        "-c:v",
        "libx264",
        "-preset",
        "ultrafast",
        "-pix_fmt",
        "yuv420p",
        "-c:a",
        "aac",
        film.to_str().unwrap(),
    ]);
    // Cut at 2 and 4; the middle goes.
    let result = tool(&r, "split", &film, &[("cuts", "2,4"), ("removed", "2")]);
    assert_eq!(result.state, State::Done, "{:?}", result.error);
    let folder = d.join("trip (clips)");
    let one = folder.join("clip 1.mp4");
    let two = folder.join("clip 2.mp4");
    assert!((duration(&one) - 2.0).abs() < 0.15, "{}", duration(&one));
    assert!((duration(&two) - 2.0).abs() < 0.15, "{}", duration(&two));
    assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 2);

    let result = tool(
        &r,
        "split",
        &film,
        &[("cuts", "2,4"), ("removed", "2"), ("result", "join")],
    );
    assert_eq!(result.state, State::Done, "{:?}", result.error);
    let joined = d.join("trip (edited).mp4");
    assert!(
        (duration(&joined) - 4.0).abs() < 0.2,
        "{}",
        duration(&joined)
    );
    assert!(video_shape(&joined).2, "the sound kept");
}

#[test]
fn pv5_17_join_videos_in_order_on_the_first_ones_canvas() {
    let Some(r) = runner_with("ffmpeg") else {
        return;
    };
    let d = temp("join");
    let first = d.join("a.mp4");
    let second = d.join("b.webm");
    ffmpeg(&[
        "-f",
        "lavfi",
        "-i",
        "testsrc2=size=320x240:rate=25:duration=2",
        "-f",
        "lavfi",
        "-i",
        "sine=frequency=440:duration=2",
        "-c:v",
        "libx264",
        "-preset",
        "ultrafast",
        "-pix_fmt",
        "yuv420p",
        "-c:a",
        "aac",
        first.to_str().unwrap(),
    ]);
    // A different shape, format and no sound.
    ffmpeg(&[
        "-f",
        "lavfi",
        "-i",
        "testsrc2=size=200x200:rate=30:duration=1",
        "-c:v",
        "libvpx-vp9",
        "-deadline",
        "realtime",
        second.to_str().unwrap(),
    ]);
    let result = r.run(
        &Request {
            operation: OperationId::tool("join"),
            inputs: vec![first.clone(), second.clone()],
            output_folder: None,
            replace_original: false,
            options: Options::new(),
        },
        &Cancel::default(),
        &mut |_, _| {},
    );
    assert_eq!(result.state, State::Done, "{:?}", result.error);
    assert_eq!(result.outputs.len(), 1, "one result");
    let made = d.join("a (joined).mp4");
    assert!((duration(&made) - 3.0).abs() < 0.2, "{}", duration(&made));
    assert_eq!(
        video_shape(&made),
        (320, 240, true),
        "the first's canvas, sound kept"
    );

    // One file is not enough.
    assert_eq!(tool(&r, "join", &first, &[]).state, State::Failed);
}

/// Integrated loudness in LUFS, as FFmpeg's ebur128 measures it.
fn loudness(sound: &Path) -> f64 {
    let out = Command::new("ffmpeg")
        .args(["-nostdin", "-hide_banner", "-nostats", "-i"])
        .arg(sound)
        .args(["-af", "ebur128", "-f", "null", "-"])
        .output()
        .expect("ffmpeg runs");
    let text = String::from_utf8_lossy(&out.stderr);
    let summary = text.rsplit("Summary:").next().expect("a summary");
    summary
        .lines()
        .find_map(|l| l.trim().strip_prefix("I:"))
        .and_then(|v| v.split_whitespace().next()?.parse().ok())
        .expect("a loudness")
}

/// The sample rate of a recording's first sound stream.
fn sample_rate(sound: &Path) -> u32 {
    let out = Command::new("ffprobe")
        .args(["-v", "error", "-select_streams", "a:0"])
        .args(["-show_entries", "stream=sample_rate", "-of", "csv=p=0"])
        .arg(sound)
        .output()
        .expect("ffprobe runs");
    String::from_utf8_lossy(&out.stdout)
        .trim()
        .parse()
        .expect("a rate")
}

#[test]
fn pv5_18_normalize_brings_a_quiet_recording_to_the_target() {
    let Some(r) = runner_with("ffmpeg") else {
        return;
    };
    let d = temp("normalize");
    let quiet = d.join("quiet.flac");
    ffmpeg(&[
        "-f",
        "lavfi",
        "-i",
        "sine=frequency=440:duration=4:sample_rate=44100,volume=0.02",
        quiet.to_str().unwrap(),
    ]);
    assert!(loudness(&quiet) < -35.0, "{}", loudness(&quiet));
    let result = tool(&r, "normalize", &quiet, &[]);
    assert_eq!(result.state, State::Done, "{:?}", result.error);
    let made = d.join("quiet (normalized).flac");
    assert!((loudness(&made) + 16.0).abs() < 1.5, "{}", loudness(&made));
    assert_eq!(sample_rate(&made), 44100, "the rate kept");
}

/// How many channels a recording's first sound stream has.
fn channel_count(sound: &Path) -> u32 {
    let out = Command::new("ffprobe")
        .args(["-v", "error", "-select_streams", "a:0"])
        .args(["-show_entries", "stream=channels", "-of", "csv=p=0"])
        .arg(sound)
        .output()
        .expect("ffprobe runs");
    String::from_utf8_lossy(&out.stdout)
        .trim()
        .parse()
        .expect("a count")
}

#[test]
fn pv5_19_channels_mono_and_back_to_stereo() {
    let Some(r) = runner_with("ffmpeg") else {
        return;
    };
    let d = temp("channels");
    let both = d.join("talk.mp3");
    ffmpeg(&[
        "-f",
        "lavfi",
        "-i",
        "sine=frequency=440:duration=1:sample_rate=44100",
        "-ac",
        "2",
        both.to_str().unwrap(),
    ]);
    assert_eq!(channel_count(&both), 2);
    let result = tool(&r, "channels", &both, &[]);
    assert_eq!(result.state, State::Done, "{:?}", result.error);
    let mono = d.join("talk (mono).mp3");
    assert_eq!(channel_count(&mono), 1);
    assert_eq!(sample_rate(&mono), 44100);

    let result = tool(&r, "channels", &mono, &[("to", "stereo"), ("right", "0")]);
    assert_eq!(result.state, State::Done, "{:?}", result.error);
    assert_eq!(channel_count(&d.join("talk (mono) (stereo).mp3")), 2);
}

/// Loudest sample of a stretch, in dBFS, as volumedetect reads it.
fn peak_between(sound: &Path, start: f64, end: f64) -> f64 {
    let out = Command::new("ffmpeg")
        .args(["-nostdin", "-hide_banner", "-nostats"])
        .args(["-ss", &start.to_string(), "-to", &end.to_string(), "-i"])
        .arg(sound)
        .args(["-af", "volumedetect", "-f", "null", "-"])
        .output()
        .expect("ffmpeg runs");
    let text = String::from_utf8_lossy(&out.stderr);
    text.lines()
        .find_map(|l| l.split("max_volume:").nth(1))
        .and_then(|v| v.split_whitespace().next()?.parse().ok())
        .unwrap_or(-91.0)
}

#[test]
fn pv5_20_bleep_replaces_marked_parts_with_a_tone() {
    let Some(r) = runner_with("ffmpeg") else {
        return;
    };
    let d = temp("bleep");
    let quiet = d.join("talk.wav");
    // Silence, so a bleep is easy to hear.
    ffmpeg(&[
        "-f",
        "lavfi",
        "-i",
        "anullsrc=r=44100:cl=mono:d=4",
        quiet.to_str().unwrap(),
    ]);
    let result = tool(&r, "bleep", &quiet, &[("bleeps", "1-2")]);
    assert_eq!(result.state, State::Done, "{:?}", result.error);
    let made = d.join("talk (bleeped).wav");
    assert!(peak_between(&made, 1.2, 1.8) > -15.0, "a tone inside");
    assert!(peak_between(&made, 2.5, 3.5) < -80.0, "silence after");
    assert!((duration(&made) - 4.0).abs() < 0.05, "the same length");
}

#[test]
fn pv5_21_visualizer_makes_a_video_as_long_as_the_sound() {
    let Some(r) = runner_with("ffmpeg") else {
        return;
    };
    let d = temp("visualizer");
    let song = d.join("song.mp3");
    ffmpeg(&[
        "-f",
        "lavfi",
        "-i",
        "sine=frequency=440:duration=2",
        song.to_str().unwrap(),
    ]);
    let result = tool(&r, "visualizer", &song, &[("shape", "square")]);
    assert_eq!(result.state, State::Done, "{:?}", result.error);
    let made = d.join("song (visualizer).mp4");
    assert_eq!(video_shape(&made), (1080, 1080, true));
    assert!((duration(&made) - 2.0).abs() < 0.2, "{}", duration(&made));
}

#[test]
fn pv5_22_create_pdf_makes_one_page_per_picture_in_order() {
    let Some(r) = runner_with_vips() else { return };
    let d = temp("create-pdf");
    let wide = d.join("wide.jpg");
    let tall = d.join("tall.png");
    vips(&["black", wide.to_str().unwrap(), "1200", "800"]);
    vips(&[
        "black",
        tall.to_str().unwrap(),
        "400",
        "600",
        "--bands",
        "4",
    ]);
    let result = r.run(
        &Request {
            operation: OperationId::tool("create-pdf"),
            inputs: vec![wide.clone(), tall.clone()],
            output_folder: None,
            replace_original: false,
            options: Options::new(),
        },
        &Cancel::default(),
        &mut |_, _| {},
    );
    assert_eq!(result.state, State::Done, "{:?}", result.error);
    let made = d.join("wide (pictures).pdf");
    assert_eq!(sniff(&made).unwrap(), Some(Format::Pdf));
    if let Ok(out) = Command::new("pdfinfo").arg(&made).output() {
        let info = String::from_utf8_lossy(&out.stdout);
        assert!(out.status.success(), "a PDF poppler reads");
        assert!(
            info.lines()
                .any(|l| l.starts_with("Pages:") && l.ends_with(" 2")),
            "{info}"
        );
    }
}

#[test]
fn pv5_23_collage_puts_pictures_in_an_even_grid() {
    let Some(r) = runner_with_vips() else { return };
    let d = temp("collage");
    let mut inputs = Vec::new();
    for (i, (w, h, bands)) in [(1200, 800, "3"), (600, 900, "4"), (500, 500, "1")]
        .iter()
        .enumerate()
    {
        let ext = if *bands == "4" { "png" } else { "jpg" };
        let p = d.join(format!("p{i}.{ext}"));
        vips(&[
            "black",
            p.to_str().unwrap(),
            &w.to_string(),
            &h.to_string(),
            "--bands",
            bands,
        ]);
        inputs.push(p);
    }
    let result = r.run(
        &Request {
            operation: OperationId::tool("collage"),
            inputs,
            output_folder: None,
            replace_original: false,
            options: [("gap".to_string(), OptionValue::Text("wide".into()))].into(),
        },
        &Cancel::default(),
        &mut |_, _| {},
    );
    assert_eq!(result.state, State::Done, "{:?}", result.error);
    // Three pictures: two across, two down, 800 px squares, 48 px gaps.
    assert_eq!(
        dimensions(&d.join("p0 (collage).jpg")),
        (2 * 800 + 3 * 48, 2 * 800 + 3 * 48)
    );
}

/// How many pages poppler finds in a PDF.
fn page_count(pdf: &Path) -> u32 {
    let out = Command::new("pdfinfo")
        .arg(pdf)
        .output()
        .expect("pdfinfo runs");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .find_map(|l| l.strip_prefix("Pages:"))
        .and_then(|n| n.trim().parse().ok())
        .expect("a page count")
}

/// A PDF of `pages` pages showing a small grey photo.
fn small_pdf(path: &Path, pages: usize) {
    let photo = path.with_extension("jpg");
    vips(&["black", photo.to_str().unwrap(), "40", "30", "--bands", "3"]);
    pdf_with_photo(path, &std::fs::read(&photo).unwrap(), 40, 30, pages);
    std::fs::remove_file(&photo).unwrap();
}

#[test]
fn pv6_01_merge_pdfs_joins_them_in_order_without_changing_pages() {
    let Some(r) = runner_with("qpdf") else { return };
    if runner_with("vips").is_none() {
        return;
    }
    let d = temp("merge");
    let (first, second) = (d.join("b-first.pdf"), d.join("a-second.pdf"));
    small_pdf(&first, 2);
    small_pdf(&second, 3);
    let result = r.run(
        &Request {
            operation: OperationId::tool("merge-pdfs"),
            inputs: vec![first.clone(), second.clone()],
            output_folder: None,
            replace_original: false,
            options: Options::new(),
        },
        &Cancel::default(),
        &mut |_, _| {},
    );
    assert_eq!(result.state, State::Done, "{:?}", result.error);
    let made = d.join("b-first (merged).pdf");
    assert_eq!(page_count(&made), 5);
    // One PDF is not something to merge.
    let one = r.registry.tools_for(&[Format::Pdf]);
    assert!(!one.iter().any(|t| t.id.0 == "tool:merge-pdfs"));
    let two = r.registry.tools_for(&[Format::Pdf, Format::Pdf]);
    assert!(two.iter().any(|t| t.id.0 == "tool:merge-pdfs"));
}

#[test]
fn pv6_02_split_pdf_by_page_or_every_few_pages() {
    let Some(r) = runner_with("qpdf") else { return };
    if runner_with("vips").is_none() {
        return;
    }
    let d = temp("split-pdf");
    let report = d.join("report.pdf");
    small_pdf(&report, 5);
    let each = tool(&r, "split-pdf", &report, &[]);
    assert_eq!(each.state, State::Done, "{:?}", each.error);
    let folder = d.join("report (pages)");
    let parts = names(&folder);
    assert_eq!(parts.len(), 5, "{parts:?}");
    for p in &parts {
        assert_eq!(page_count(&folder.join(p)), 1, "{p}");
    }
    let pairs = tool(&r, "split-pdf", &report, &[("by", "every"), ("pages", "2")]);
    assert_eq!(pairs.state, State::Done, "{:?}", pairs.error);
    let folder = d.join("report (pages) (2)");
    let counts: Vec<u32> = names(&folder)
        .iter()
        .map(|p| page_count(&folder.join(p)))
        .collect();
    assert_eq!(counts, [2, 2, 1], "{:?}", names(&folder));
}

fn has(haystack: &[u8], needle: &str) -> bool {
    haystack
        .windows(needle.len())
        .any(|w| w == needle.as_bytes())
}

#[test]
fn pv6_04_save_as_pdf_a_names_its_output_intent_and_part() {
    let Some(r) = runner_with("ghostscript") else {
        return;
    };
    if runner_with("vips").is_none() {
        return;
    }
    let d = temp("pdfa");
    let report = d.join("report.pdf");
    small_pdf(&report, 2);
    let result = tool(&r, "archive-pdf", &report, &[]);
    assert_eq!(result.state, State::Done, "{:?}", result.error);
    let made = d.join("report (PDF-A).pdf");
    // Ghostscript packs the catalog's parts into object streams; qpdf lays
    // them out as plain text to look at.
    if runner_with("qpdf").is_none() {
        return;
    }
    let plain = d.join("plain.pdf");
    let out = Command::new("qpdf")
        .args(["--qdf", "--object-streams=disable"])
        .arg(&made)
        .arg(&plain)
        .output()
        .expect("qpdf runs");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let bytes = std::fs::read(&plain).unwrap();
    assert!(has(&bytes, "/OutputIntents"), "an output intent");
    assert!(has(&bytes, "GTS_PDFA1"), "a PDF/A output intent");
    assert!(
        has(&bytes, "pdfaid:part='2'") || has(&bytes, "<pdfaid:part>2<"),
        "PDF/A part 2 in the metadata"
    );
    assert!(
        has(&bytes, "pdfaid:conformance='B'") || has(&bytes, "<pdfaid:conformance>B<"),
        "conformance B"
    );
    assert_eq!(page_count(&made), 2);
}

/// A picture of black words on white, as a scan of a page would show them.
fn words_picture(path: &Path, words: &str) {
    let dir = path.parent().unwrap();
    let ink = dir.join("ink.v");
    vips(&[
        "text",
        ink.to_str().unwrap(),
        words,
        "--dpi",
        "300",
        "--font",
        "sans 14",
    ]);
    let paper = dir.join("paper.v");
    vips(&["invert", ink.to_str().unwrap(), paper.to_str().unwrap()]);
    vips(&[
        "embed",
        paper.to_str().unwrap(),
        path.to_str().unwrap(),
        "60",
        "60",
        "1400",
        "300",
        "--extend",
        "white",
    ]);
}

#[test]
fn pv6_09_recognize_text_in_a_picture_and_a_scanned_pdf() {
    let Some(r) = runner_with("tesseract") else {
        return;
    };
    if runner_with("vips").is_none() {
        return;
    }
    let d = temp("ocr");
    let scan = d.join("scan.png");
    words_picture(&scan, "Invoice number 4521");
    let text = tool(&r, "ocr", &scan, &[("result", "text")]);
    assert_eq!(text.state, State::Done, "{:?}", text.error);
    let read = std::fs::read_to_string(d.join("scan (text).txt")).unwrap();
    assert!(read.contains("Invoice number 4521"), "{read:?}");

    // A scanned PDF: the same picture as its page, no text in it.
    let jpeg = d.join("page.jpg");
    // The page is drawn as RGB, so the JPEG is too.
    vips(&[
        "colourspace",
        scan.to_str().unwrap(),
        jpeg.to_str().unwrap(),
        "srgb",
    ]);
    let pdf = d.join("letter.pdf");
    pdf_with_photo(&pdf, &std::fs::read(&jpeg).unwrap(), 1400, 300, 2);
    let made = tool(&r, "ocr", &pdf, &[]);
    assert_eq!(made.state, State::Done, "{:?}", made.error);
    let searchable = d.join("letter (searchable).pdf");
    assert_eq!(page_count(&searchable), 2);
    let out = Command::new("pdftotext")
        .arg(&searchable)
        .arg("-")
        .output()
        .unwrap();
    let found = String::from_utf8_lossy(&out.stdout);
    assert_eq!(found.matches("4521").count(), 2, "{found:?}");
}

/// The pixel at (x, y), as vips reads it.
fn pixel(picture: &Path, x: u32, y: u32) -> Vec<f64> {
    let out = Command::new("vips")
        .arg("getpoint")
        .arg(picture)
        .args([x.to_string(), y.to_string()])
        .output()
        .expect("vips runs");
    String::from_utf8_lossy(&out.stdout)
        .split_whitespace()
        .map(|v| v.parse().unwrap())
        .collect()
}

#[test]
fn pv7_01_redact_covers_marked_parts_in_solid_colour_and_keeps_the_rest() {
    let Some(r) = runner_with("vips") else { return };
    let d = temp("redact");
    // A see-through PNG: grey everywhere, half transparent.
    let grey = d.join("grey.v");
    vips(&[
        "black",
        grey.to_str().unwrap(),
        "200",
        "100",
        "--bands",
        "3",
    ]);
    let lit = d.join("lit.v");
    vips(&[
        "linear",
        grey.to_str().unwrap(),
        lit.to_str().unwrap(),
        "1",
        "150",
    ]);
    let card = d.join("card.png");
    vips(&[
        "bandjoin_const",
        lit.to_str().unwrap(),
        card.to_str().unwrap(),
        "128",
    ]);
    let covers = r#"[{"x":0.1,"y":0.2,"w":0.25,"h":0.5},{"x":0.6,"y":0.0,"w":0.4,"h":0.3}]"#;
    let done = tool(&r, "redact", &card, &[("covers", covers)]);
    assert_eq!(done.state, State::Done, "{:?}", done.error);
    let made = d.join("card (redacted).png");
    assert_eq!(dimensions(&made), (200, 100));
    // Inside each box: black and opaque, to the box's very edges.
    for (x, y) in [(20, 20), (69, 69), (40, 50), (120, 0), (199, 29)] {
        assert_eq!(pixel(&made, x, y), [0.0, 0.0, 0.0, 255.0], "({x}, {y})");
    }
    // Outside: as it was.
    for (x, y) in [(19, 50), (70, 50), (150, 60), (5, 95)] {
        assert_eq!(
            pixel(&made, x, y),
            [150.0, 150.0, 150.0, 128.0],
            "({x}, {y})"
        );
    }

    // A JPEG, in white.
    let photo = d.join("photo.jpg");
    vips(&["copy", lit.to_str().unwrap(), photo.to_str().unwrap()]);
    let done = tool(
        &r,
        "redact",
        &photo,
        &[
            ("covers", r#"[{"x":0.0,"y":0.0,"w":0.5,"h":1.0}]"#),
            ("color", "white"),
        ],
    );
    assert_eq!(done.state, State::Done, "{:?}", done.error);
    let made = d.join("photo (redacted).jpg");
    let inside = pixel(&made, 50, 50);
    assert!(inside.iter().all(|v| *v > 250.0), "{inside:?}");
    let outside = pixel(&made, 150, 50);
    assert!(
        outside.iter().all(|v| (*v - 150.0).abs() < 4.0),
        "{outside:?}"
    );

    // Nothing marked: nothing to do.
    let none = tool(&r, "redact", &photo, &[("covers", "[]")]);
    assert_eq!(none.state, State::Failed);
}
