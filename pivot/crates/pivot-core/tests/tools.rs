// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tools with real engines (P5 scenarios PV5-01 to PV5-03). As in
//! `engines.rs`, the engines make their own samples, `PIVOT_REQUIRE_ENGINES=1`
//! turns a missing engine into a failure, and `PIVOT_NO_SANDBOX=1` runs the
//! same tests unsandboxed.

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

/// The runner, or `None` (skipped) when vips is missing outside the dev image.
fn runner_with_vips() -> Option<Runner> {
    let r = Runner::detect();
    if r.registry.engines.iter().any(|(_, i)| i.id == "vips") {
        return Some(r);
    }
    assert!(
        std::env::var_os("PIVOT_REQUIRE_ENGINES").is_none(),
        "vips is missing"
    );
    eprintln!("skipped: vips is missing");
    None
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
        &mut |_, _| {},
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
