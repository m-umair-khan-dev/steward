// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Search by meaning (P13-T05, ADR 0025): an optional on-device model that
//! turns names (and, on stronger computers, file text) into vectors, so
//! "tax papers" can find "Income statement 2025".
//!
//! Turning on Plain-language search is all the user does. Steward reads the
//! computer ([`Specs`]), picks the tier it can run without strain
//! ([`choose`]), and the indexer fetches that tier's files ([`fetch`]) with
//! their sizes and SHA-256 fixed here. Nothing comes from a mirror.

pub mod embed;
pub mod fetch;

use std::path::{Path, PathBuf};

/// One file Steward fetches, pinned by size and SHA-256.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Remote {
    pub url: &'static str,
    /// The name it is kept under in the model folder.
    pub file: &'static str,
    pub size: u64,
    pub sha256: &'static str,
}

/// ONNX Runtime 1.31.1 from Microsoft's own release (`ort` 2.0.0-rc.15 is
/// built against 1.31). Only `libonnxruntime.so.1.31.1` is kept from it.
pub const RUNTIME: Remote = Remote {
    url: "https://github.com/microsoft/onnxruntime/releases/download/v1.31.1/onnxruntime-linux-x64-1.31.1.tgz",
    file: "onnxruntime-linux-x64-1.31.1.tgz",
    size: 11_413_655,
    sha256: "c849e36a1ef3e22d4ff217b9d1ce4a3cf5b9467b975610913ae959ad5b16bdc9",
};

/// The library inside [`RUNTIME`], and the name it is kept under.
pub const RUNTIME_LIBRARY: &str = "onnxruntime-linux-x64-1.31.1/lib/libonnxruntime.so.1.31.1";
pub const RUNTIME_FILE: &str = "libonnxruntime.so.1.31.1";

// The models' files are published on the pre-release `models-1` (P14-T99),
// made by `packaging/models/convert` from the pinned upstream revisions
// (packaging/models/README.md). Each model is a small graph and its weights
// apart, so ONNX Runtime reads the weights in place instead of copying them
// into memory.

/// The vocabulary both e5 models use (XLM-R's SentencePiece model).
pub const VOCABULARY: Remote = Remote {
    url: "https://github.com/m-umair-khan-dev/steward/releases/download/models-1/xlm-roberta-sentencepiece.model",
    file: "xlm-roberta-sentencepiece.model",
    size: 5_069_051,
    sha256: "cfc8146abe2a0488e9e2a0c56de7952f7c11ab059eca145a0a727afce0db2865",
};

/// A model: its graph, its weights and its vocabulary.
#[derive(Debug, PartialEq, Eq)]
pub struct Model {
    /// Stored with every vector: vectors from another model are redone.
    pub id: &'static str,
    /// As Preferences names it.
    pub name: &'static str,
    pub licence: &'static str,
    /// Numbers per vector.
    pub width: usize,
    /// The graph; it names the weights' file, which sits beside it.
    pub graph: Remote,
    pub weights: Remote,
    pub tokenizer: Remote,
    /// The model's own tokenizer keeps trailing whitespace as one "▁"
    /// piece, where SentencePiece drops it (e5-small).
    pub trailing_space: bool,
}

pub const E5_SMALL: Model = Model {
    id: "e5-small-614241f",
    name: "multilingual-e5-small",
    licence: "MIT",
    width: 384,
    graph: Remote {
        url: "https://github.com/m-umair-khan-dev/steward/releases/download/models-1/e5-small-614241f.onnx",
        file: "e5-small-614241f.onnx",
        size: 669_271,
        sha256: "6556dc80de0b72ccb3553bc81854c915f972c11562a05a81a38da76a3cdf39ea",
    },
    weights: Remote {
        url: "https://github.com/m-umair-khan-dev/steward/releases/download/models-1/e5-small-614241f.weights",
        file: "e5-small-614241f.weights",
        size: 117_691_264,
        sha256: "d9f20e9c6ac2bcb2abbe1968aab2e6f958e78cecfac9841126b0a8042e0a3127",
    },
    tokenizer: VOCABULARY,
    trailing_space: true,
};

pub const E5_BASE: Model = Model {
    id: "e5-base-d128750",
    name: "multilingual-e5-base",
    licence: "MIT",
    width: 768,
    graph: Remote {
        url: "https://github.com/m-umair-khan-dev/steward/releases/download/models-1/e5-base-d128750.onnx",
        file: "e5-base-d128750.onnx",
        size: 883_559,
        sha256: "a730d9cc4f1a7dadfa8d33412e382834e8e5527f5c0edc9b08d85082cb041760",
    },
    weights: Remote {
        url: "https://github.com/m-umair-khan-dev/steward/releases/download/models-1/e5-base-d128750.weights",
        file: "e5-base-d128750.weights",
        size: 277_816_320,
        sha256: "3ed2b38bd5a41cf8556cecf71ff420bd422fa8ef17f44d8ad1ade103f328e4b7",
    },
    tokenizer: VOCABULARY,
    trailing_space: false,
};

/// Files of the model format before P14-T99 (one `.onnx` with the weights
/// inside, and a `tokenizer.json`): removed once the new files are in.
pub const OLD_FILES: [&str; 4] = [
    "e5-small.onnx",
    "e5-small.tokenizer.json",
    "e5-base.onnx",
    "e5-base.tokenizer.json",
];

/// Why a computer gets the word rules only.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    /// ONNX Runtime is fetched for x86-64 only.
    NotX86,
    FewCores,
    LittleMemory,
    /// Under 1 GB free where the model would go.
    LittleDisk,
    /// The self-test after the download was too slow even for Light
    /// (before 1.12; kept so older state reads).
    TooSlow,
    /// The person chose filters only in Preferences.
    Chosen,
}

/// What this computer runs (ADR 0025).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tier {
    /// e5-base: names and file text.
    Better,
    /// e5-small: names and file text.
    Standard,
    /// e5-small: names only, one thread.
    Light,
    /// No model; the word rules only.
    WordsOnly(Reason),
}

impl Tier {
    pub fn model(self) -> Option<&'static Model> {
        match self {
            Tier::Better => Some(&E5_BASE),
            Tier::Standard | Tier::Light => Some(&E5_SMALL),
            Tier::WordsOnly(_) => None,
        }
    }

    /// File text is embedded too (when Search inside files is on).
    pub fn reads_text(self) -> bool {
        matches!(self, Tier::Better | Tier::Standard)
    }

    /// Threads the indexer gives the model.
    pub fn threads(self) -> usize {
        match self {
            Tier::Better | Tier::Standard => 2,
            Tier::Light => 1,
            Tier::WordsOnly(_) => 0,
        }
    }

    /// Bytes fetched for this tier: the engine, the weights, the tokenizer.
    pub fn download_size(self) -> u64 {
        self.model().map_or(0, |m| {
            RUNTIME.size + m.graph.size + m.weights.size + m.tokenizer.size
        })
    }

    /// The next tier down, after a slow self-test.
    pub fn lower(self) -> Tier {
        match self {
            Tier::Better => Tier::Standard,
            Tier::Standard => Tier::Light,
            Tier::Light | Tier::WordsOnly(_) => Tier::WordsOnly(Reason::TooSlow),
        }
    }

    /// A stable name, for settings and the app's state.
    pub fn key(self) -> &'static str {
        match self {
            Tier::Better => "better",
            Tier::Standard => "standard",
            Tier::Light => "light",
            Tier::WordsOnly(Reason::NotX86) => "words:not-x86",
            Tier::WordsOnly(Reason::FewCores) => "words:few-cores",
            Tier::WordsOnly(Reason::LittleMemory) => "words:little-memory",
            Tier::WordsOnly(Reason::LittleDisk) => "words:little-disk",
            Tier::WordsOnly(Reason::TooSlow) => "words:too-slow",
            Tier::WordsOnly(Reason::Chosen) => "words:chosen",
        }
    }

    pub fn from_key(key: &str) -> Option<Tier> {
        [
            Tier::Better,
            Tier::Standard,
            Tier::Light,
            Tier::WordsOnly(Reason::NotX86),
            Tier::WordsOnly(Reason::FewCores),
            Tier::WordsOnly(Reason::LittleMemory),
            Tier::WordsOnly(Reason::LittleDisk),
            Tier::WordsOnly(Reason::TooSlow),
            Tier::WordsOnly(Reason::Chosen),
        ]
        .into_iter()
        .find(|t| t.key() == key)
    }
}

/// The facts the choice rests on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Specs {
    pub arch: String,
    /// Logical cores.
    pub cores: u32,
    pub avx2: bool,
    /// `avx512_vnni` or `avx_vnni`: int8 maths in one instruction.
    pub vnni: bool,
    /// Bytes.
    pub memory: u64,
    /// Bytes free where the model folder is.
    pub free_disk: u64,
}

const GIB: u64 = 1024 * 1024 * 1024;

impl Specs {
    /// This computer, read from `/proc` and the model folder's file system.
    /// `STEWARD_MEANING_SPECS` names a JSON file to read instead (tests).
    pub fn read(folder: &Path) -> Specs {
        if let Some(fixture) = std::env::var_os("STEWARD_MEANING_SPECS")
            && let Some(specs) = std::fs::read_to_string(&fixture)
                .ok()
                .and_then(|text| Specs::from_json(&text))
        {
            return specs;
        }
        let cpuinfo = std::fs::read_to_string("/proc/cpuinfo").unwrap_or_default();
        let meminfo = std::fs::read_to_string("/proc/meminfo").unwrap_or_default();
        let free_disk = free_space(folder).unwrap_or(0);
        Specs::parse(std::env::consts::ARCH, &cpuinfo, &meminfo, free_disk)
    }

    pub fn parse(arch: &str, cpuinfo: &str, meminfo: &str, free_disk: u64) -> Specs {
        let counted = cpuinfo
            .lines()
            .filter(|l| l.starts_with("processor"))
            .count();
        let cores = if counted > 0 {
            counted
        } else {
            std::thread::available_parallelism().map_or(1, |n| n.get())
        } as u32;
        let flags: Vec<&str> = cpuinfo
            .lines()
            .find(|l| l.starts_with("flags"))
            .and_then(|l| l.split_once(':'))
            .map(|(_, f)| f.split_whitespace().collect())
            .unwrap_or_default();
        let memory = meminfo
            .lines()
            .find(|l| l.starts_with("MemTotal:"))
            .and_then(|l| l.split_whitespace().nth(1))
            .and_then(|kb| kb.parse::<u64>().ok())
            .map_or(0, |kb| kb * 1024);
        Specs {
            arch: arch.to_string(),
            cores,
            avx2: flags.contains(&"avx2"),
            vnni: flags.contains(&"avx512_vnni") || flags.contains(&"avx_vnni"),
            memory,
            free_disk,
        }
    }

    /// `{"arch": "x86_64", "cores": 4, "avx2": true, "vnni": false,
    /// "memory_gb": 8, "free_disk_gb": 50}`
    pub fn from_json(text: &str) -> Option<Specs> {
        let v: serde_json::Value = serde_json::from_str(text).ok()?;
        let gb = |key: &str| {
            v.get(key)
                .and_then(|n| n.as_f64())
                .map(|n| (n * GIB as f64) as u64)
        };
        Some(Specs {
            arch: v.get("arch")?.as_str()?.to_string(),
            cores: v.get("cores")?.as_u64()? as u32,
            avx2: v.get("avx2").and_then(|b| b.as_bool()).unwrap_or(false),
            vnni: v.get("vnni").and_then(|b| b.as_bool()).unwrap_or(false),
            memory: gb("memory_gb")?,
            free_disk: gb("free_disk_gb")?,
        })
    }
}

fn free_space(folder: &Path) -> Option<u64> {
    // The folder may not exist yet: ask its nearest existing parent.
    let mut at = folder;
    while !at.exists() {
        at = at.parent()?;
    }
    let stat = rustix::fs::statvfs(at).ok()?;
    Some(stat.f_bavail * stat.f_frsize)
}

/// The tier this computer runs comfortably (ADR 0025). Memory lines sit a
/// little under the round numbers: an "8 GB" laptop reports about 7.6 GiB.
pub fn choose(specs: &Specs) -> Tier {
    if specs.arch != "x86_64" {
        return Tier::WordsOnly(Reason::NotX86);
    }
    if specs.free_disk < GIB {
        return Tier::WordsOnly(Reason::LittleDisk);
    }
    let memory_gib = specs.memory as f64 / GIB as f64;
    if specs.cores >= 8 && memory_gib >= 15.0 && specs.avx2 {
        Tier::Better
    } else if specs.cores >= 4 && memory_gib >= 7.0 && specs.avx2 {
        Tier::Standard
    } else if specs.cores >= 2 && memory_gib >= 3.5 {
        Tier::Light
    } else if specs.cores < 2 {
        Tier::WordsOnly(Reason::FewCores)
    } else {
        Tier::WordsOnly(Reason::LittleMemory)
    }
}

/// What a tier asks of the computer: cores, memory in GiB, and AVX2.
pub fn needs(tier: Tier) -> Option<(u32, f64, bool)> {
    match tier {
        Tier::Better => Some((8, 15.0, true)),
        Tier::Standard => Some((4, 7.0, true)),
        Tier::Light => Some((2, 3.5, false)),
        Tier::WordsOnly(_) => None,
    }
}

/// How a tier fits this computer, shown beside each choice in Preferences
/// (ADR 0025, amended 2026-12-18): advice, not a rule, except where the
/// model cannot run at all.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fit {
    /// The tier Steward picks for this computer.
    Recommended,
    /// Within what this computer has.
    Fits,
    /// More than this computer has: it may run slowly, the person decides.
    Heavy,
    /// It cannot run here.
    Unsupported(Reason),
}

pub fn fit(tier: Tier, specs: &Specs) -> Fit {
    if specs.arch != "x86_64" {
        return Fit::Unsupported(Reason::NotX86);
    }
    if specs.free_disk < GIB {
        return Fit::Unsupported(Reason::LittleDisk);
    }
    if tier == choose(specs) {
        return Fit::Recommended;
    }
    let Some((cores, memory, avx2)) = needs(tier) else {
        return Fit::Fits;
    };
    let gib = specs.memory as f64 / GIB as f64;
    if specs.cores >= cores && gib >= memory && (specs.avx2 || !avx2) {
        Fit::Fits
    } else {
        Fit::Heavy
    }
}

/// The person's choice in Preferences › Optional (`smart-search-model`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    /// The recommended tier for this computer (the default).
    Auto,
    /// No model: plain-language filters only.
    Filters,
    Tier(Tier),
}

impl Reason {
    /// A stable name, for the app's state.
    pub fn key(self) -> &'static str {
        match self {
            Reason::NotX86 => "not-x86",
            Reason::FewCores => "few-cores",
            Reason::LittleMemory => "little-memory",
            Reason::LittleDisk => "little-disk",
            Reason::TooSlow => "too-slow",
            Reason::Chosen => "chosen",
        }
    }
}

impl Fit {
    /// A stable name, for the app's state: `recommended`, `fits`, `heavy`
    /// or `unsupported:<reason>`.
    pub fn key(self) -> String {
        match self {
            Fit::Recommended => "recommended".into(),
            Fit::Fits => "fits".into(),
            Fit::Heavy => "heavy".into(),
            Fit::Unsupported(reason) => format!("unsupported:{}", reason.key()),
        }
    }
}

impl Choice {
    pub fn parse(key: &str) -> Choice {
        match key {
            "filters" => Choice::Filters,
            "light" => Choice::Tier(Tier::Light),
            "standard" => Choice::Tier(Tier::Standard),
            "better" => Choice::Tier(Tier::Better),
            _ => Choice::Auto,
        }
    }
}

/// Where the engine, the model and the tokenizer are kept:
/// `$XDG_DATA_HOME/steward/model/`. Turning the feature off deletes it.
pub fn folder() -> PathBuf {
    glib::user_data_dir().join("steward").join("model")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn specs(cores: u32, avx2: bool, memory_gb: f64, free_gb: f64) -> Specs {
        Specs {
            arch: "x86_64".into(),
            cores,
            avx2,
            vnni: false,
            memory: (memory_gb * GIB as f64) as u64,
            free_disk: (free_gb * GIB as f64) as u64,
        }
    }

    #[test]
    fn each_tier_says_how_it_fits() {
        let laptop = specs(4, true, 7.6, 50.0);
        assert_eq!(fit(Tier::Standard, &laptop), Fit::Recommended);
        assert_eq!(fit(Tier::Light, &laptop), Fit::Fits);
        assert_eq!(fit(Tier::Better, &laptop), Fit::Heavy);
        let old = specs(2, false, 2.0, 50.0);
        assert_eq!(
            fit(Tier::Light, &old),
            Fit::Heavy,
            "too little memory, still a choice"
        );
        let full = specs(8, true, 16.0, 0.5);
        assert_eq!(
            fit(Tier::Light, &full),
            Fit::Unsupported(Reason::LittleDisk)
        );
        let arm = Specs {
            arch: "aarch64".into(),
            ..laptop
        };
        assert_eq!(fit(Tier::Light, &arm), Fit::Unsupported(Reason::NotX86));
        assert_eq!(Choice::parse("light"), Choice::Tier(Tier::Light));
        assert_eq!(Choice::parse("filters"), Choice::Filters);
        assert_eq!(Choice::parse(""), Choice::Auto);
    }

    #[test]
    fn tiers_follow_the_computer() {
        assert_eq!(choose(&specs(16, true, 31.2, 200.0)), Tier::Better);
        assert_eq!(choose(&specs(8, true, 15.5, 200.0)), Tier::Better);
        assert_eq!(
            choose(&specs(8, true, 7.6, 200.0)),
            Tier::Standard,
            "8 cores but 8 GB"
        );
        assert_eq!(
            choose(&specs(4, true, 7.6, 50.0)),
            Tier::Standard,
            "a 2020 laptop"
        );
        assert_eq!(choose(&specs(4, false, 7.6, 50.0)), Tier::Light, "no AVX2");
        assert_eq!(choose(&specs(2, true, 3.8, 50.0)), Tier::Light);
        assert_eq!(
            choose(&specs(2, true, 1.9, 50.0)),
            Tier::WordsOnly(Reason::LittleMemory)
        );
        assert_eq!(
            choose(&specs(1, true, 8.0, 50.0)),
            Tier::WordsOnly(Reason::FewCores)
        );
        assert_eq!(
            choose(&specs(16, true, 32.0, 0.5)),
            Tier::WordsOnly(Reason::LittleDisk)
        );
        let mut arm = specs(8, false, 16.0, 50.0);
        arm.arch = "aarch64".into();
        assert_eq!(choose(&arm), Tier::WordsOnly(Reason::NotX86));
    }

    #[test]
    fn a_slow_self_test_steps_down() {
        assert_eq!(Tier::Better.lower(), Tier::Standard);
        assert_eq!(Tier::Standard.lower(), Tier::Light);
        assert_eq!(Tier::Light.lower(), Tier::WordsOnly(Reason::TooSlow));
    }

    #[test]
    fn keys_round_trip() {
        for tier in [
            Tier::Better,
            Tier::Light,
            Tier::WordsOnly(Reason::LittleDisk),
        ] {
            assert_eq!(Tier::from_key(tier.key()), Some(tier));
        }
        assert_eq!(Tier::from_key("nonsense"), None);
    }

    #[test]
    fn the_proc_files_are_read() {
        let cpuinfo = "processor\t: 0\nflags\t\t: fpu sse avx2 avx_vnni\n\nprocessor\t: 1\nflags\t\t: fpu sse avx2 avx_vnni\n\
                       \nprocessor\t: 2\n\nprocessor\t: 3\n";
        let meminfo = "MemTotal:        7990000 kB\nMemFree:  100 kB\n";
        let s = Specs::parse("x86_64", cpuinfo, meminfo, 60 * GIB);
        assert_eq!(s.cores, 4);
        assert!(s.avx2 && s.vnni);
        assert_eq!(s.memory, 7_990_000 * 1024);
        assert_eq!(choose(&s), Tier::Standard);
    }

    #[test]
    fn a_fixture_describes_a_computer() {
        let s = Specs::from_json(
            r#"{"arch":"x86_64","cores":2,"avx2":false,"memory_gb":4,"free_disk_gb":20}"#,
        )
        .unwrap();
        assert_eq!(choose(&s), Tier::Light);
    }

    #[test]
    fn downloads_are_what_the_adr_says() {
        // P14-T99: the 17 MB tokenizer.json gave way to the 5 MB vocabulary.
        assert_eq!(Tier::Standard.download_size() / 1_000_000, 134);
        assert_eq!(Tier::Better.download_size() / 1_000_000, 295);
        assert_eq!(Tier::WordsOnly(Reason::TooSlow).download_size(), 0);
        for remote in [
            RUNTIME,
            E5_SMALL.graph,
            E5_SMALL.weights,
            E5_SMALL.tokenizer,
            E5_BASE.graph,
            E5_BASE.weights,
            E5_BASE.tokenizer,
        ] {
            assert_eq!(remote.sha256.len(), 64);
            assert!(
                remote.url.starts_with("https://github.com/microsoft/")
                    || remote.url.starts_with(
                        "https://github.com/m-umair-khan-dev/steward/releases/download/models-1/"
                    ),
                "{}",
                remote.url
            );
            assert!(
                remote.url.ends_with(&format!("/{}", remote.file)) || remote.file == RUNTIME.file
            );
        }
        // The graph names its weights' file, which sits beside it.
        for model in [E5_SMALL, E5_BASE] {
            assert_eq!(
                model.graph.file.trim_end_matches(".onnx"),
                model.weights.file.trim_end_matches(".weights")
            );
        }
    }
}
