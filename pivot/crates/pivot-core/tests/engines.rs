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
