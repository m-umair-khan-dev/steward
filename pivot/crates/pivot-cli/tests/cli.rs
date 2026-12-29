// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The `pivot` command as scripts and file managers call it: exit codes,
//! JSON that matches the published schemas, and a real conversion. The
//! subtitle engine is built in, so these run with no engine installed.

use std::path::PathBuf;
use std::process::{Command, Output};

fn pivot(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_pivot"))
        .args(args)
        .env("LANG", "C.UTF-8")
        .output()
        .expect("pivot runs")
}

fn temp(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("pivot-cli-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

const SRT: &str = "1\n00:00:01,000 --> 00:00:02,500\nHello there\n\n2\n00:00:03,000 --> 00:00:04,000\nSecond line\n";

#[test]
fn pc_01_wrong_usage_exits_2() {
    assert_eq!(pivot(&[]).status.code(), Some(2));
    assert_eq!(pivot(&["frobnicate"]).status.code(), Some(2));
    assert_eq!(pivot(&["list", "--nope"]).status.code(), Some(2));
    assert_eq!(pivot(&["run", "not-an-op", "x"]).status.code(), Some(2));
    assert_eq!(pivot(&["help"]).status.code(), Some(0));
}

#[test]
fn pc_02_list_json_follows_the_capabilities_schema() {
    let out = pivot(&["list", "--json"]);
    assert_eq!(out.status.code(), Some(0));
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).expect("JSON");
    assert!(
        v["schema"]
            .as_str()
            .unwrap()
            .starts_with("pivot.capabilities/"),
        "{v}"
    );
    let srt = v["types"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["mime"] == "application/x-subrip")
        .expect("subtitles are always offered");
    assert!(
        srt["operations"]
            .as_array()
            .unwrap()
            .iter()
            .any(|o| o["id"] == "convert:text/vtt")
    );
}

#[test]
fn pc_03_a_file_pivot_cannot_read_exits_3() {
    let d = temp("unknown");
    let f = d.join("notes.xyz");
    std::fs::write(&f, b"\x00\x01 nothing known").unwrap();
    let out = pivot(&["ops", f.to_str().unwrap()]);
    assert_eq!(out.status.code(), Some(3));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn pc_04_run_converts_and_reports_json() {
    let d = temp("run");
    let f = d.join("talk [en].srt");
    std::fs::write(&f, SRT).unwrap();
    let out = pivot(&["run", "--json", "convert:text/vtt", f.to_str().unwrap()]);
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).expect("JSON");
    assert!(v["schema"].as_str().unwrap().starts_with("pivot.result/"));
    assert_eq!(v["state"], "done");
    let made = d.join("talk [en].vtt");
    let text = std::fs::read_to_string(&made).expect("output next to the input");
    assert!(text.starts_with("WEBVTT"), "{text}");
    assert!(text.contains("00:00:01.000 --> 00:00:02.500"), "{text}");

    // A second run never overwrites: it picks a free name.
    let out = pivot(&["run", "convert:text/vtt", f.to_str().unwrap()]);
    assert_eq!(out.status.code(), Some(0));
    assert!(d.join("talk [en] (2).vtt").exists());
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn pc_05_run_into_another_folder() {
    let d = temp("to");
    let dest = d.join("out");
    std::fs::create_dir(&dest).unwrap();
    let f = d.join("a.srt");
    std::fs::write(&f, SRT).unwrap();
    let out = pivot(&[
        "run",
        "--to",
        dest.to_str().unwrap(),
        "convert:text/plain",
        f.to_str().unwrap(),
    ]);
    assert_eq!(out.status.code(), Some(0));
    let text = std::fs::read_to_string(dest.join("a.txt")).unwrap();
    assert_eq!(text.lines().next(), Some("Hello there"));
    let left: Vec<_> = std::fs::read_dir(&dest)
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .filter(|n| n.to_string_lossy().starts_with(".pivot-work"))
        .collect();
    assert!(left.is_empty(), "work folders left behind: {left:?}");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn pc_06_tools_take_options_with_set() {
    let has_vips = std::process::Command::new("vips")
        .arg("--version")
        .output()
        .is_ok_and(|o| o.status.success());
    if !has_vips {
        assert!(
            std::env::var_os("PIVOT_REQUIRE_ENGINES").is_none(),
            "vips is missing"
        );
        eprintln!("skipped: vips is missing");
        return;
    }
    let d = temp("tool");
    let f = d.join("scan.png");
    let made = std::process::Command::new("vips")
        .args([
            "gaussnoise",
            &format!("{}[compression=0]", f.display()),
            "64",
            "64",
        ])
        .status()
        .unwrap();
    assert!(made.success());
    let file = f.to_str().unwrap();

    let out = pivot(&["ops", file]);
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("tool:compress"), "{text}");
    assert!(
        text.contains("--set level=light|balanced|strong (balanced)"),
        "{text}"
    );

    let out = pivot(&["run", "compress", "--set", "level=huge", file]);
    assert_eq!(out.status.code(), Some(2), "a bad value is bad usage");
    assert!(String::from_utf8_lossy(&out.stderr).contains("level must be one of"));
    assert_eq!(
        pivot(&["run", "compress", "--set", "level", file])
            .status
            .code(),
        Some(2)
    );

    let out = pivot(&[
        "run",
        "--json",
        "tool:compress",
        "--set",
        "level=light",
        file,
    ]);
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).expect("JSON");
    assert_eq!(v["state"], "done");
    assert!(d.join("scan (compressed).png").exists());
    let _ = std::fs::remove_dir_all(&d);
}
