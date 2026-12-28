// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tools with real engines (P5 scenarios PV5-01 to PV5-03 and PV5-05 to
//! PV5-07; PV5-04 is the D-Bus test). As in `engines.rs`, the engines make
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
/// 600 × 450 pt page, written by hand so no other engine is needed.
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
    for _ in 0..pages {
        objects.push(
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 600 450] \
                 /Resources << /XObject << /Im 3 0 R >> >> /Contents {content_id} 0 R >>"
            )
            .into_bytes(),
        );
    }
    let draw = "q 600 0 0 450 0 0 cm /Im Do Q";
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
