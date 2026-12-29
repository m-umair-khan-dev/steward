// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Real conversions with real engines (P1 scenarios PV1-01 to PV1-10).
//! Samples are made by the engines themselves, so no binary files live in
//! the repository. In the dev image `PIVOT_REQUIRE_ENGINES=1` is set and a
//! missing engine fails the test; elsewhere it is skipped with a note.
//! `PIVOT_NO_SANDBOX=1` runs the same tests without the sandbox.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use pivot_core::engine::{self, subtitle::Subtitles};
use pivot_core::format::{Format, sniff};
use pivot_core::job::{ErrorCode, Runner, State};
use pivot_core::place::LocalPlacer;
use pivot_core::registry::Registry;
use pivot_core::sandbox::{IN_DIR, OUT_DIR, Sandbox};
use pivot_core::{Cancel, OperationId, Request};

fn temp(tag: &str) -> PathBuf {
    static N: AtomicU32 = AtomicU32::new(0);
    let d = std::env::temp_dir().join(format!(
        "pivot-e-{tag}-{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn runner() -> Runner {
    let r = Runner::detect();
    if std::env::var_os("PIVOT_REQUIRE_ENGINES").is_some()
        && std::env::var_os("PIVOT_NO_SANDBOX").is_none()
    {
        assert!(r.sandbox.is_on(), "the dev image runs engines sandboxed");
    }
    r
}

/// True if every engine is present. Fails instead when engines are required.
fn have(r: &Runner, ids: &[&str]) -> bool {
    let missing: Vec<_> = ids
        .iter()
        .filter(|id| !r.registry.engines.iter().any(|(_, i)| i.id == **id))
        .collect();
    if missing.is_empty() {
        return true;
    }
    assert!(
        std::env::var_os("PIVOT_REQUIRE_ENGINES").is_none(),
        "engines missing: {missing:?}"
    );
    eprintln!("skipped: engines missing: {missing:?}");
    false
}

fn sh(program: &str, args: &[&str]) {
    let out = Command::new(program)
        .args(args)
        .output()
        .unwrap_or_else(|e| panic!("{program}: {e}"));
    assert!(
        out.status.success(),
        "{program} {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

fn convert(r: &Runner, input: &Path, to: Format) -> pivot_core::JobResult {
    r.run(
        &Request {
            operation: OperationId::convert(to),
            inputs: vec![input.to_path_buf()],
            output_folder: None,
            replace_original: false,
            options: Default::default(),
        },
        &Cancel::default(),
        &mut |_, _| {},
    )
}

/// Converts `input` to every target offered, checking each output by content.
fn every_target(r: &Runner, input: &Path, from: Format) -> usize {
    let ops = r.registry.operations(from);
    assert!(!ops.is_empty(), "nothing offered for {from:?}");
    for op in &ops {
        let to = op.id.target().unwrap();
        let result = convert(r, input, to);
        assert_eq!(
            result.state,
            State::Done,
            "{from:?} → {to:?}: {:?}",
            result.error
        );
        let out = pivot_core::uri::to_path(&result.outputs[0].output).unwrap();
        assert!(
            result.outputs[0].bytes.unwrap_or(0) > 0,
            "{from:?} → {to:?} is empty"
        );
        assert_eq!(
            sniff(&out).unwrap(),
            Some(to),
            "{from:?} → {to:?} wrote {}",
            out.display()
        );
        assert_eq!(
            out.extension().unwrap(),
            to.ext().rsplit('.').next().unwrap()
        );
    }
    no_work_left(input.parent().unwrap());
    ops.len()
}

fn no_work_left(dir: &Path) {
    let left: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_name().to_string_lossy().starts_with(".pivot-work"))
        .collect();
    assert!(left.is_empty(), "work folders left behind: {left:?}");
}

#[test]
fn pv1_01_images_convert_to_every_offered_format() {
    let r = runner();
    if !have(&r, &["vips", "ffmpeg"]) {
        return;
    }
    let d = temp("img");
    let png = d.join("photo [1].png");
    sh(
        "ffmpeg",
        &[
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "testsrc=size=96x64:duration=1",
            "-frames:v",
            "1",
            png.to_str().unwrap(),
        ],
    );
    let n = every_target(&r, &png, Format::Png);
    assert!(n >= 5, "png offers only {n} targets");
    // And back from the formats libvips reads.
    for from in [Format::Jpeg, Format::Webp, Format::Tiff] {
        let made = convert(&r, &png, from);
        let path = pivot_core::uri::to_path(&made.outputs[0].output).unwrap();
        let result = convert(&r, &path, Format::Png);
        assert_eq!(
            result.state,
            State::Done,
            "{from:?} → PNG: {:?}",
            result.error
        );
    }
}

#[test]
fn pv1_02_audio_converts_to_every_offered_format() {
    let r = runner();
    if !have(&r, &["ffmpeg"]) {
        return;
    }
    let d = temp("aud");
    let wav = d.join("tone.wav");
    sh(
        "ffmpeg",
        &[
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=440:duration=1",
            wav.to_str().unwrap(),
        ],
    );
    assert_eq!(every_target(&r, &wav, Format::Wav), 7);
}

#[test]
fn pv1_03_video_converts_to_every_offered_format_and_to_gif_and_mp3() {
    let r = runner();
    if !have(&r, &["ffmpeg"]) {
        return;
    }
    let d = temp("vid");
    let mp4 = d.join("clip.mp4");
    sh(
        "ffmpeg",
        &[
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "testsrc=size=161x121:duration=1:rate=10",
            "-f",
            "lavfi",
            "-i",
            "sine=duration=1",
            "-shortest",
            "-pix_fmt",
            "yuv420p",
            "-vf",
            "scale=160:120",
            mp4.to_str().unwrap(),
        ],
    );
    let targets: Vec<_> = r
        .registry
        .operations(Format::Mp4)
        .iter()
        .map(|o| o.id.target().unwrap())
        .collect();
    assert!(targets.contains(&Format::Gif) && targets.contains(&Format::Mp3));
    every_target(&r, &mp4, Format::Mp4);
    // A GIF with odd sizes becomes a video (encoders need even sizes).
    let gif = d.join("anim.gif");
    sh(
        "ffmpeg",
        &[
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "testsrc=size=81x61:duration=1:rate=5",
            gif.to_str().unwrap(),
        ],
    );
    let result = convert(&r, &gif, Format::Mp4);
    assert_eq!(result.state, State::Done, "{:?}", result.error);
}

/// A small valid PDF with `pages` empty pages, offsets computed.
fn pdf(pages: usize) -> Vec<u8> {
    let mut objs = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        format!(
            "<< /Type /Pages /Kids [{}] /Count {pages} >>",
            (0..pages)
                .map(|i| format!("{} 0 R", i + 3))
                .collect::<Vec<_>>()
                .join(" ")
        ),
    ];
    for _ in 0..pages {
        objs.push("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] >>".into());
    }
    let mut out = b"%PDF-1.4\n".to_vec();
    let mut offsets = Vec::new();
    for (i, o) in objs.iter().enumerate() {
        offsets.push(out.len());
        out.extend(format!("{} 0 obj\n{o}\nendobj\n", i + 1).bytes());
    }
    let xref = out.len();
    out.extend(format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).bytes());
    for off in offsets {
        out.extend(format!("{off:010} 00000 n \n").bytes());
    }
    out.extend(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            objs.len() + 1
        )
        .bytes(),
    );
    out
}

#[test]
fn pv1_04_pdf_pages_become_pictures() {
    let r = runner();
    if !have(&r, &["poppler"]) {
        return;
    }
    let d = temp("pdf");
    let one = d.join("one.pdf");
    std::fs::write(&one, pdf(1)).unwrap();
    let result = convert(&r, &one, Format::Png);
    assert_eq!(result.state, State::Done, "{:?}", result.error);
    assert_eq!(
        pivot_core::uri::to_path(&result.outputs[0].output).unwrap(),
        d.join("one.png")
    );

    let three = d.join("three.pdf");
    std::fs::write(&three, pdf(3)).unwrap();
    let result = convert(&r, &three, Format::Jpeg);
    assert_eq!(result.state, State::Done, "{:?}", result.error);
    let folder = pivot_core::uri::to_path(&result.outputs[0].output).unwrap();
    assert_eq!(folder, d.join("three"), "several pages go into a folder");
    let mut pages: Vec<_> = std::fs::read_dir(&folder)
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    pages.sort();
    assert_eq!(pages.len(), 3);
    assert!(pages.iter().all(|p| p.to_string_lossy().ends_with(".jpg")));
    no_work_left(&d);
}

#[test]
fn pv1_05_archives_repack_with_clean_names() {
    let r = runner();
    if !have(&r, &["bsdtar"]) {
        return;
    }
    let d = temp("arc");
    let src = d.join("src");
    std::fs::create_dir_all(src.join("sub")).unwrap();
    std::fs::write(src.join("a.txt"), "a").unwrap();
    std::fs::write(src.join("sub/b.txt"), "b").unwrap();
    let zip = d.join("bundle.zip");
    sh(
        "bsdtar",
        &[
            "-c",
            "--format",
            "zip",
            "-f",
            zip.to_str().unwrap(),
            "-C",
            src.to_str().unwrap(),
            "a.txt",
            "sub",
        ],
    );
    for to in [Format::Tar, Format::TarGz] {
        let result = convert(&r, &zip, to);
        assert_eq!(result.state, State::Done, "{to:?}: {:?}", result.error);
        let out = pivot_core::uri::to_path(&result.outputs[0].output).unwrap();
        let list = Command::new("bsdtar")
            .arg("-tf")
            .arg(&out)
            .output()
            .unwrap();
        let mut names: Vec<_> = String::from_utf8_lossy(&list.stdout)
            .lines()
            .map(str::to_string)
            .collect();
        names.sort();
        assert_eq!(names, ["a.txt", "sub/", "sub/b.txt"], "{to:?}");
    }
    assert!(d.join("bundle.tar.gz").exists());
    no_work_left(&d);
}

#[test]
fn pv1_06_subtitles_convert_inside_pivot() {
    let r = runner();
    let d = temp("sub");
    let srt = d.join("film.srt");
    std::fs::write(&srt, "1\n00:00:01,000 --> 00:00:02,000\nHello\n").unwrap();
    let result = convert(&r, &srt, Format::Vtt);
    assert_eq!(result.state, State::Done, "{:?}", result.error);
    let vtt = std::fs::read_to_string(d.join("film.vtt")).unwrap();
    assert_eq!(vtt, "WEBVTT\n\n00:00:01.000 --> 00:00:02.000\nHello\n");
}

#[test]
fn pv1_07_never_overwrites() {
    let r = runner();
    let d = temp("over");
    let srt = d.join("film.srt");
    std::fs::write(&srt, "1\n00:00:01,000 --> 00:00:02,000\nHello\n").unwrap();
    std::fs::write(d.join("film.vtt"), "mine").unwrap();
    let result = convert(&r, &srt, Format::Vtt);
    assert_eq!(
        pivot_core::uri::to_path(&result.outputs[0].output).unwrap(),
        d.join("film (2).vtt")
    );
    assert_eq!(std::fs::read_to_string(d.join("film.vtt")).unwrap(), "mine");
}

#[test]
fn pv1_08_cancel_stops_the_engine_and_leaves_nothing() {
    let r = runner();
    if !have(&r, &["ffmpeg"]) {
        return;
    }
    let d = temp("cancel");
    let mp4 = d.join("long.mp4");
    sh(
        "ffmpeg",
        &[
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "testsrc=size=1280x720:duration=60:rate=30",
            "-c:v",
            "libx264",
            "-preset",
            "ultrafast",
            mp4.to_str().unwrap(),
        ],
    );
    let cancel = Cancel::default();
    let stopper = cancel.clone();
    let mut seen = false;
    let result = r.run(
        &Request {
            operation: OperationId::convert(Format::Webm),
            inputs: vec![mp4.clone()],
            output_folder: None,
            replace_original: false,
            options: Default::default(),
        },
        &cancel,
        &mut |p, _| {
            // Cancel once the engine has really started.
            if p.is_some_and(|p| p > 0.0 && p < 1.0) && !seen {
                seen = true;
                stopper.cancel();
            }
        },
    );
    assert_eq!(result.state, State::Cancelled);
    assert!(seen, "progress was reported before cancelling");
    let names: Vec<_> = std::fs::read_dir(&d)
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(
        names,
        vec![std::ffi::OsString::from("long.mp4")],
        "nothing but the input remains"
    );
}

#[test]
fn pv1_09_missing_engines_and_unsupported_files_are_told_apart() {
    let d = temp("miss");
    let wav = d.join("tone.wav");
    let mut head = b"RIFF\0\0\0\0WAVEfmt ".to_vec();
    head.resize(64, 0);
    std::fs::write(&wav, head).unwrap();
    let only_subtitles = Runner {
        registry: Registry::from_engines(vec![Box::new(Subtitles)]),
        sandbox: Sandbox::None,
        placer: Box::new(LocalPlacer),
        timeout: Duration::from_secs(30),
    };
    let result = convert(&only_subtitles, &wav, Format::Mp3);
    assert_eq!(result.error.unwrap().code, ErrorCode::EngineMissing);

    let notes = d.join("notes.bin");
    std::fs::write(&notes, [0u8, 1, 2, 3]).unwrap();
    let result = convert(&runner(), &notes, Format::Mp3);
    assert_eq!(result.error.unwrap().code, ErrorCode::UnsupportedInput);
    no_work_left(&d);
}

#[test]
fn pv1_10_the_sandbox_has_no_home_no_network_and_a_read_only_input() {
    let r = runner();
    let Sandbox::Bwrap(_) = r.sandbox else {
        assert!(
            std::env::var_os("PIVOT_REQUIRE_ENGINES").is_none()
                || std::env::var_os("PIVOT_NO_SANDBOX").is_some(),
            "bwrap is required in the dev image"
        );
        eprintln!("skipped: no sandbox here");
        return;
    };
    let d = temp("box");
    let out = d.join("out");
    std::fs::create_dir(&out).unwrap();
    let input = d.join("secret.txt");
    std::fs::write(&input, "keep").unwrap();
    let run = |script: &str| {
        r.sandbox
            .command(
                Path::new("/bin/sh"),
                &["-c".into(), script.into()],
                Some((&input, "input.txt")),
                &out,
            )
            .output()
            .unwrap()
    };
    assert!(
        run(&format!("test -r {IN_DIR}/input.txt")).status.success(),
        "the input is readable"
    );
    assert!(
        !run(&format!("echo x > {IN_DIR}/input.txt"))
            .status
            .success(),
        "the input is read-only"
    );
    assert!(
        run(&format!("echo x > {OUT_DIR}/made")).status.success(),
        "the output folder is writable"
    );
    assert!(
        !run(&format!("test -e {}", d.display())).status.success(),
        "the real folders are not there"
    );
    assert!(
        !run("test -e /home/$(id -un) || ls /home | grep -q .")
            .status
            .success(),
        "no home folders"
    );
    let net = run("cat /sys/class/net/*/operstate 2>/dev/null; ls /sys/class/net 2>/dev/null");
    let ifaces = String::from_utf8_lossy(&net.stdout);
    assert!(
        !ifaces.contains("eth") && !ifaces.contains("en"),
        "no network devices: {ifaces}"
    );
    assert_eq!(std::fs::read_to_string(&input).unwrap(), "keep");
    let _ = engine::all();
}

/// A small linear DNG, the way a camera or a raw converter writes one: a
/// 16-bit RGB gradient, dark on the left and bright on the right.
fn linear_dng(w: u32, h: u32) -> Vec<u8> {
    const BYTE: u16 = 1;
    const ASCII: u16 = 2;
    const SHORT: u16 = 3;
    const LONG: u16 = 4;
    const SRATIONAL: u16 = 10;
    let mut pixels = Vec::new();
    for y in 0..h {
        for x in 0..w {
            for v in [x * 60000 / w, y * 60000 / h, 30000] {
                pixels.extend_from_slice(&(v as u16).to_le_bytes());
            }
        }
    }
    let shorts = |v: &[u16]| v.iter().flat_map(|s| s.to_le_bytes()).collect::<Vec<_>>();
    let longs = |v: &[u32]| v.iter().flat_map(|s| s.to_le_bytes()).collect::<Vec<_>>();
    let identity: Vec<u8> = [1, 0, 0, 0, 1, 0, 0, 0, 1]
        .iter()
        .flat_map(|n: &i32| [n.to_le_bytes(), 1i32.to_le_bytes()].concat())
        .collect();
    // (tag, type, count, value bytes); the strip offset is filled in below.
    let mut entries: Vec<(u16, u16, u32, Vec<u8>)> = vec![
        (254, LONG, 1, longs(&[0])),
        (256, LONG, 1, longs(&[w])),
        (257, LONG, 1, longs(&[h])),
        (258, SHORT, 3, shorts(&[16, 16, 16])),
        (259, SHORT, 1, shorts(&[1])),
        (262, SHORT, 1, shorts(&[34892])),
        (271, ASCII, 6, b"Pivot\0".to_vec()),
        (272, ASCII, 11, b"Pivot Test\0".to_vec()),
        (273, LONG, 1, longs(&[0])),
        (274, SHORT, 1, shorts(&[1])),
        (277, SHORT, 1, shorts(&[3])),
        (278, LONG, 1, longs(&[h])),
        (279, LONG, 1, longs(&[pixels.len() as u32])),
        (284, SHORT, 1, shorts(&[1])),
        (50706, BYTE, 4, vec![1, 4, 0, 0]),
        (50708, ASCII, 11, b"Pivot Test\0".to_vec()),
        (50721, SRATIONAL, 9, identity),
        (50778, SHORT, 1, shorts(&[21])),
    ];
    let ifd_end = 8 + 2 + 12 * entries.len() + 4;
    let mut extra = Vec::new();
    let mut fields = Vec::new();
    for (_, _, _, value) in &entries {
        if value.len() <= 4 {
            let mut f = value.clone();
            f.resize(4, 0);
            fields.push(f);
        } else {
            fields.push(((ifd_end + extra.len()) as u32).to_le_bytes().to_vec());
            extra.extend_from_slice(value);
            if extra.len() % 2 == 1 {
                extra.push(0);
            }
        }
    }
    let strip = (ifd_end + extra.len()) as u32;
    let at = entries.iter().position(|e| e.0 == 273).unwrap();
    fields[at] = strip.to_le_bytes().to_vec();
    entries[at].3 = fields[at].clone();
    let mut out = b"II*\0".to_vec();
    out.extend_from_slice(&8u32.to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    for ((tag, kind, count, _), field) in entries.iter().zip(&fields) {
        out.extend_from_slice(&tag.to_le_bytes());
        out.extend_from_slice(&kind.to_le_bytes());
        out.extend_from_slice(&count.to_le_bytes());
        out.extend_from_slice(field);
    }
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&extra);
    out.extend_from_slice(&pixels);
    out
}

/// The average of one band in a strip of columns, through vips.
fn band_mean(picture: &Path, band: u32, left: u32, width: u32) -> f64 {
    let dir = picture.parent().unwrap();
    let part = dir.join(format!("part-{band}-{left}.v"));
    let h = vips_field(picture, "height");
    sh(
        "vips",
        &[
            "extract_area",
            &picture.to_string_lossy(),
            &part.to_string_lossy(),
            &left.to_string(),
            "0",
            &width.to_string(),
            &h.to_string(),
        ],
    );
    let one = dir.join(format!("band-{band}-{left}.v"));
    sh(
        "vips",
        &[
            "extract_band",
            &part.to_string_lossy(),
            &one.to_string_lossy(),
            &band.to_string(),
        ],
    );
    let avg = Command::new("vips")
        .args(["avg", &one.to_string_lossy()])
        .output()
        .unwrap();
    String::from_utf8_lossy(&avg.stdout).trim().parse().unwrap()
}

fn vips_field(picture: &Path, field: &str) -> u32 {
    let out = Command::new("vipsheader")
        .args(["-f", field, &picture.to_string_lossy()])
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout).trim().parse().unwrap()
}

#[test]
fn pv5_22_camera_raw_pictures_convert_to_every_picture_format() {
    let r = runner();
    if !have(&r, &["vips"]) {
        return;
    }
    let raw = r
        .registry
        .engines
        .iter()
        .any(|(_, i)| i.id == "vips" && i.features.contains("raw"));
    if !raw {
        assert!(
            std::env::var_os("PIVOT_REQUIRE_ENGINES").is_none(),
            "vips cannot read camera raw pictures: install libraw-bin"
        );
        eprintln!("skipped: no raw decoder");
        return;
    }
    let dir = temp("raw");
    let input = dir.join("beach.dng");
    std::fs::write(&input, linear_dng(96, 64)).unwrap();
    assert_eq!(sniff(&input).unwrap(), Some(Format::Raw));
    assert!(every_target(&r, &input, Format::Raw) >= 3);
    let jpeg = dir.join("beach.jpg");
    assert_eq!(vips_field(&jpeg, "width"), 96);
    assert_eq!(vips_field(&jpeg, "height"), 64);
    // Decoded, not just copied: red rises from left to right.
    let left = band_mean(&jpeg, 0, 0, 16);
    let right = band_mean(&jpeg, 0, 80, 16);
    assert!(right > left + 60.0, "red {left} → {right}");
}

/// A PDF whose pages say "Page 1", "Page 2" … in Helvetica.
fn text_pdf(pages: usize) -> Vec<u8> {
    let mut objs = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        format!(
            "<< /Type /Pages /Kids [{}] /Count {pages} >>",
            (0..pages)
                .map(|i| format!("{} 0 R", 4 + 2 * i))
                .collect::<Vec<_>>()
                .join(" ")
        ),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_string(),
    ];
    for i in 0..pages {
        let draw = format!("BT /F1 48 Tf 72 400 Td (Page {}) Tj ET", i + 1);
        objs.push(format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] \
             /Resources << /Font << /F1 3 0 R >> >> /Contents {} 0 R >>",
            5 + 2 * i
        ));
        objs.push(format!(
            "<< /Length {} >>\nstream\n{draw}\nendstream",
            draw.len()
        ));
    }
    let mut out = b"%PDF-1.4\n".to_vec();
    let mut offsets = Vec::new();
    for (i, o) in objs.iter().enumerate() {
        offsets.push(out.len());
        out.extend(format!("{} 0 obj\n{o}\nendobj\n", i + 1).bytes());
    }
    let xref = out.len();
    out.extend(format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).bytes());
    for off in offsets {
        out.extend(format!("{off:010} 00000 n \n").bytes());
    }
    out.extend(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            objs.len() + 1
        )
        .bytes(),
    );
    out
}

#[test]
fn pv6_03_pdf_text_comes_out_as_plain_text_page_by_page() {
    let r = runner();
    if !have(&r, &["poppler"]) {
        return;
    }
    let d = temp("pdf-text");
    let report = d.join("report.pdf");
    std::fs::write(&report, text_pdf(3)).unwrap();
    let result = convert(&r, &report, Format::Txt);
    assert_eq!(result.state, State::Done, "{:?}", result.error);
    let text = std::fs::read_to_string(d.join("report.txt")).unwrap();
    let pages: Vec<&str> = text
        .split('\u{c}')
        .filter(|p| !p.trim().is_empty())
        .collect();
    assert_eq!(pages.len(), 3, "{text:?}");
    for (i, page) in pages.iter().enumerate() {
        assert_eq!(page.trim(), format!("Page {}", i + 1));
    }
    no_work_left(&d);
}

const NOTES: &str = "---\ntitle: Trip notes\n---\n\n# Packing\n\nTake **boots** and a [map](https://example.com/map).\n\n- Tent\n- Stove\n\n| Day | Walk |\n|-----|------|\n| 1   | 12 km |\n| 2   | 9 km |\n";

#[test]
fn pv6_05_documents_convert_between_word_opendocument_epub_markdown_html_and_rtf() {
    let r = runner();
    if !have(&r, &["pandoc"]) {
        return;
    }
    let d = temp("documents");
    let notes = d.join("notes.md");
    std::fs::write(&notes, NOTES).unwrap();
    assert_eq!(sniff(&notes).unwrap(), Some(Format::Md));
    assert!(every_target(&r, &notes, Format::Md) >= 6);
    // Each result converts onward, and back to Markdown keeps the words,
    // the heading, the list and the table.
    for (name, from) in [
        ("notes.docx", Format::Docx),
        ("notes.odt", Format::Odt),
        ("notes.epub", Format::Epub),
        ("notes.html", Format::Html),
        ("notes.rtf", Format::Rtf),
    ] {
        let dir = temp("documents-from");
        let input = dir.join(name);
        std::fs::copy(d.join(name), &input).unwrap();
        assert_eq!(sniff(&input).unwrap(), Some(from), "{name}");
        every_target(&r, &input, from);
        let back = std::fs::read_to_string(dir.join("notes.md")).unwrap();
        for words in ["Packing", "boots", "Tent", "Stove", "12 km"] {
            assert!(
                back.contains(words),
                "{name} → Markdown lost {words:?}:\n{back}"
            );
        }
        if from != Format::Rtf {
            assert!(
                back.lines()
                    .any(|l| l.starts_with("# ") && l.contains("Packing")),
                "{name}: the heading\n{back}"
            );
            assert!(
                back.contains("https://example.com/map"),
                "{name}: the link\n{back}"
            );
        }
    }
    let html = std::fs::read_to_string(d.join("notes.html")).unwrap();
    assert!(html.contains("<table") && html.contains("<h1"), "{html}");
}

#[test]
fn pv6_06_office_files_go_to_pdf_and_between_office_formats() {
    let r = runner();
    if !have(&r, &["libreoffice", "poppler"]) {
        return;
    }
    let d = temp("office");
    let letter = d.join("letter.rtf");
    std::fs::write(
        &letter,
        "{\\rtf1\\ansi{\\fonttbl{\\f0 Helvetica;}}\\f0\\fs24 Quarterly report\\par Sales rose.\\par}",
    )
    .unwrap();
    every_target(&r, &letter, Format::Rtf);
    let text = Command::new("pdftotext")
        .arg(d.join("letter.pdf"))
        .arg("-")
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&text.stdout);
    assert!(
        text.contains("Quarterly report") && text.contains("Sales rose."),
        "{text}"
    );

    let sheet = d.join("cities.csv");
    std::fs::write(&sheet, "city,people\nParis,2102650\nLyon,522250\n").unwrap();
    every_target(&r, &sheet, Format::Csv);
    // Back from Excel to CSV: the same rows.
    let back = temp("office-back");
    std::fs::copy(d.join("cities.xlsx"), back.join("cities.xlsx")).unwrap();
    let result = convert(&r, &back.join("cities.xlsx"), Format::Csv);
    assert_eq!(result.state, State::Done, "{:?}", result.error);
    let rows = std::fs::read_to_string(back.join("cities.csv")).unwrap();
    assert_eq!(
        rows.lines().collect::<Vec<_>>(),
        ["city,people", "Paris,2102650", "Lyon,522250"]
    );
    no_work_left(&d);
}

#[test]
fn pv6_07_csv_and_tsv_convert_inside_pivot() {
    let r = runner();
    let d = temp("tables");
    let sheet = d.join("cities.csv");
    std::fs::write(&sheet, "city,note\n\"Paris, FR\",\"big\"\n").unwrap();
    let result = convert(&r, &sheet, Format::Tsv);
    assert_eq!(result.state, State::Done, "{:?}", result.error);
    assert_eq!(
        std::fs::read_to_string(d.join("cities.tsv")).unwrap(),
        "city\tnote\nParis, FR\tbig\n"
    );
}

#[test]
fn pv6_08_a_pdf_becomes_markdown_and_through_it_word_and_epub() {
    let r = runner();
    if !have(&r, &["poppler"]) {
        return;
    }
    let d = temp("pdf-markdown");
    let report = d.join("report.pdf");
    std::fs::write(&report, text_pdf(3)).unwrap();
    let result = convert(&r, &report, Format::Md);
    assert_eq!(result.state, State::Done, "{:?}", result.error);
    let md = std::fs::read_to_string(d.join("report.md")).unwrap();
    // One size throughout: three paragraphs, no headings.
    assert_eq!(md, "Page 1\n\nPage 2\n\nPage 3\n");
    if !have(&r, &["pandoc"]) {
        return;
    }
    for to in [Format::Docx, Format::Epub, Format::Odt, Format::Html] {
        let result = convert(&r, &report, to);
        assert_eq!(result.state, State::Done, "{to:?}: {:?}", result.error);
        let out = pivot_core::uri::to_path(&result.outputs[0].output).unwrap();
        assert_eq!(sniff(&out).unwrap(), Some(to));
    }
    no_work_left(&d);
}

/// Pivot's PDF to Markdown helper (pdf_oxide), built beside these tests.
fn markdown_helper() -> Option<PathBuf> {
    if std::env::var_os("PIVOT_PDF_MARKDOWN").is_some_and(|v| v == "builtin") {
        return None;
    }
    let exe = std::env::current_exe().ok()?;
    let helper = exe.parent()?.parent()?.join("pivot-pdf-markdown");
    // The dev image builds it with the tests; it must not be skipped there.
    assert!(
        helper.is_file() || std::env::var_os("PIVOT_REQUIRE_ENGINES").is_none(),
        "no {} in the dev image",
        helper.display()
    );
    helper.is_file().then_some(helper)
}

#[test]
fn pv6_13_a_pdf_keeps_its_headings_and_tables_in_markdown() {
    let r = runner();
    if !have(&r, &["pandoc", "libreoffice", "poppler"]) || markdown_helper().is_none() {
        return;
    }
    let d = temp("pdf-structure");
    let source = d.join("budget.md");
    std::fs::write(
        &source,
        "# Budget\n\nThe year in short.\n\n## Costs\n\n\
         | Item | Cost |\n|---|---|\n| Rent | 1200 |\n| Power | 85 |\n",
    )
    .unwrap();
    let result = convert(&r, &source, Format::Docx);
    assert_eq!(result.state, State::Done, "{:?}", result.error);
    let result = convert(&r, &d.join("budget.docx"), Format::Pdf);
    assert_eq!(result.state, State::Done, "{:?}", result.error);
    std::fs::remove_file(&source).unwrap();
    let result = convert(&r, &d.join("budget.pdf"), Format::Md);
    assert_eq!(result.state, State::Done, "{:?}", result.error);
    let md = std::fs::read_to_string(d.join("budget.md")).unwrap();
    assert!(md.contains("# Budget"), "{md}");
    assert!(md.contains("## Costs"), "{md}");
    let rows: Vec<&str> = md.lines().filter(|l| l.starts_with('|')).collect();
    assert!(
        rows.iter()
            .any(|l| l.contains("Rent") && l.contains("1200")),
        "{md}"
    );
    assert!(
        rows.iter().any(|l| l.contains("Power") && l.contains("85")),
        "{md}"
    );
    no_work_left(&d);
}

#[test]
fn pv6_10_pdf_pages_become_svg_drawings() {
    let r = runner();
    if !have(&r, &["poppler"]) {
        return;
    }
    let d = temp("pdf-svg");
    let one = d.join("one.pdf");
    std::fs::write(&one, text_pdf(1)).unwrap();
    let result = convert(&r, &one, Format::Svg);
    assert_eq!(result.state, State::Done, "{:?}", result.error);
    assert_eq!(sniff(&d.join("one.svg")).unwrap(), Some(Format::Svg));

    let three = d.join("three.pdf");
    std::fs::write(&three, text_pdf(3)).unwrap();
    let result = convert(&r, &three, Format::Svg);
    assert_eq!(result.state, State::Done, "{:?}", result.error);
    let folder = d.join("three");
    let mut pages: Vec<_> = std::fs::read_dir(&folder)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    pages.sort();
    assert_eq!(pages, ["page-0001.svg", "page-0002.svg", "page-0003.svg"]);
    for p in &pages {
        assert_eq!(sniff(&folder.join(p)).unwrap(), Some(Format::Svg));
    }
    no_work_left(&d);
}

/// Each page's text and turn, in order, as Poppler reads them.
fn pages_of(pdf: &Path) -> Vec<(String, u32)> {
    let info = Command::new("pdfinfo")
        .args(["-f", "1", "-l", "100"])
        .arg(pdf)
        .output()
        .expect("pdfinfo runs");
    let turns: Vec<u32> = String::from_utf8_lossy(&info.stdout)
        .lines()
        .filter(|l| l.starts_with("Page ") && l.contains("rot:"))
        .map(|l| l.rsplit("rot:").next().unwrap().trim().parse().unwrap())
        .collect();
    turns
        .iter()
        .enumerate()
        .map(|(i, turn)| {
            let n = (i + 1).to_string();
            let text = Command::new("pdftotext")
                .args(["-f", &n, "-l", &n])
                .arg(pdf)
                .arg("-")
                .output()
                .expect("pdftotext runs");
            let text = String::from_utf8_lossy(&text.stdout).trim().to_string();
            (text, *turn)
        })
        .collect()
}

#[test]
fn pv6_11_organize_pages_turns_reorders_and_removes_pages() {
    let r = runner();
    if !have(&r, &["qpdf", "poppler"]) {
        return;
    }
    let d = temp("organize");
    let report = d.join("report.pdf");
    std::fs::write(&report, text_pdf(4)).unwrap();
    let mut options = pivot_core::tool::Options::new();
    options.insert(
        "order".into(),
        pivot_core::tool::OptionValue::parse("3, 1:90, 4:180"),
    );
    let result = r.run(
        &Request {
            operation: OperationId::tool("organize-pdf"),
            inputs: vec![report.clone()],
            output_folder: None,
            replace_original: false,
            options,
        },
        &Cancel::default(),
        &mut |_, _| {},
    );
    assert_eq!(result.state, State::Done, "{:?}", result.error);
    let made = pages_of(&d.join("report (organized).pdf"));
    assert_eq!(
        made,
        [
            ("Page 3".to_string(), 0),
            ("Page 1".to_string(), 90),
            ("Page 4".to_string(), 180)
        ]
    );
    // A page the PDF does not have is an error, not a shorter PDF.
    let mut options = pivot_core::tool::Options::new();
    options.insert("order".into(), pivot_core::tool::OptionValue::parse("9"));
    let wrong = r.run(
        &Request {
            operation: OperationId::tool("organize-pdf"),
            inputs: vec![report.clone()],
            output_folder: None,
            replace_original: false,
            options,
        },
        &Cancel::default(),
        &mut |_, _| {},
    );
    assert_eq!(wrong.state, State::Failed);
    no_work_left(&d);
}

#[test]
fn pv6_12_a_pdfs_pages_are_counted_and_pictured_for_organizing() {
    let r = runner();
    if !have(&r, &["poppler"]) {
        return;
    }
    let d = temp("pages");
    let report = d.join("report.pdf");
    std::fs::write(&report, text_pdf(3)).unwrap();
    assert_eq!(r.page_count(&report).unwrap(), 3);
    let picture = r.page_picture(&report, 2).unwrap();
    assert_eq!(sniff(&picture).unwrap(), Some(Format::Png));
    // Asked again, the same picture without drawing it again.
    assert_eq!(r.page_picture(&report, 2).unwrap(), picture);
    assert!(r.page_picture(&report, 9).is_err());
    let not_pdf = d.join("notes.txt");
    std::fs::write(&not_pdf, "notes").unwrap();
    assert!(r.page_count(&not_pdf).is_err());
    no_work_left(&d);
}

#[test]
fn pv7_02_redacting_a_pdf_page_leaves_no_text_under_it_and_keeps_other_pages() {
    let r = runner();
    if !have(&r, &["qpdf", "poppler", "vips"]) {
        return;
    }
    let d = temp("redact-pdf");
    let report = d.join("report.pdf");
    std::fs::write(&report, text_pdf(3)).unwrap();
    // "Page 2" is drawn at 72, 400 pt from the bottom left, 48 pt high.
    let covers = r#"[{"x":0.05,"y":0.38,"w":0.6,"h":0.2,"page":2}]"#;
    let mut options = pivot_core::tool::Options::new();
    options.insert(
        "covers".into(),
        pivot_core::tool::OptionValue::parse(covers),
    );
    let result = r.run(
        &Request {
            operation: OperationId::tool("redact"),
            inputs: vec![report.clone()],
            output_folder: None,
            replace_original: false,
            options,
        },
        &Cancel::default(),
        &mut |_, _| {},
    );
    assert_eq!(result.state, State::Done, "{:?}", result.error);
    let made = d.join("report (redacted).pdf");
    let pages = pages_of(&made);
    assert_eq!(
        pages,
        [
            ("Page 1".to_string(), 0),
            (String::new(), 0),
            ("Page 3".to_string(), 0)
        ],
        "the redacted page holds no text at all"
    );
    // Where the words were, the page is black.
    let picture = d.join("page2");
    sh(
        "pdftoppm",
        &[
            "-f",
            "2",
            "-l",
            "2",
            "-r",
            "72",
            "-png",
            "-singlefile",
            made.to_str().unwrap(),
            picture.to_str().unwrap(),
        ],
    );
    let png = d.join("page2.png");
    let out = Command::new("vips")
        .arg("getpoint")
        .arg(&png)
        .args(["150", "420"])
        .output()
        .unwrap();
    let px: Vec<f64> = String::from_utf8_lossy(&out.stdout)
        .split_whitespace()
        .map(|v| v.parse().unwrap())
        .collect();
    assert!(px.iter().all(|v| *v < 10.0), "{px:?}");
    std::fs::remove_file(&png).unwrap();

    // A page the PDF does not have: nothing is made.
    let mut options = pivot_core::tool::Options::new();
    options.insert(
        "covers".into(),
        pivot_core::tool::OptionValue::parse(r#"[{"x":0.1,"y":0.1,"w":0.2,"h":0.2,"page":9}]"#),
    );
    let wrong = r.run(
        &Request {
            operation: OperationId::tool("redact"),
            inputs: vec![report.clone()],
            output_folder: None,
            replace_original: false,
            options,
        },
        &Cancel::default(),
        &mut |_, _| {},
    );
    assert_eq!(wrong.state, State::Failed);
    no_work_left(&d);
}
