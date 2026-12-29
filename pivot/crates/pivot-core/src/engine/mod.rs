// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Engines: the programs that do the work. Each is found at run time, never
//! linked, and runs as its own process in the sandbox, because it parses
//! untrusted files. An engine only *plans* commands; [`crate::job`] runs them.

pub mod archive;
pub mod exiftool;
pub mod ffmpeg;
pub mod ghostscript;
pub mod libreoffice;
pub mod pandoc;
pub mod poppler;
pub mod qpdf;
pub mod subtitle;
pub mod tables;
pub mod tesseract;
pub mod vips;

use std::collections::BTreeSet;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::format::Format;

/// What a probe found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EngineInfo {
    pub id: &'static str,
    /// The program, or empty for engines that run inside Pivot.
    pub program: PathBuf,
    pub version: String,
    /// Engine-specific features found, such as encoder names.
    pub features: BTreeSet<String>,
}

/// Work done inside Pivot: (input, output folder), real paths.
pub type NativeWork = Box<dyn Fn(&Path, &Path) -> std::io::Result<()> + Send + Sync>;

/// One step of a plan.
pub enum Step {
    /// Run `program` with `args`. Paths in `args` are as the process sees
    /// them: inside the sandbox, the input is under `/tmp/in` and the output
    /// folder is `/tmp/out` (see [`Paths`]).
    Run {
        program: PathBuf,
        args: Vec<OsString>,
    },
    /// Work done inside Pivot, in memory-safe Rust: (input, output folder),
    /// real paths.
    Native(NativeWork),
    /// Make a folder inside the output folder.
    MakeDir(&'static str),
}

/// What a plan leaves in the output folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Output {
    /// One file with this name.
    File(String),
    /// A folder whose entries are the result. One entry is placed as a
    /// file; several are placed together as a folder.
    Collect(String),
}

pub struct Plan {
    pub steps: Vec<Step>,
    pub output: Output,
}

/// Paths a plan writes into its commands.
pub struct Paths<'a> {
    pub input: &'a Path,
    pub out_dir: &'a Path,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlanError {
    /// This engine cannot do this pair.
    Unsupported,
}

pub trait Engine: Send + Sync {
    fn id(&self) -> &'static str;
    /// Looks for the engine. `None` when it is not installed.
    fn probe(&self) -> Option<EngineInfo>;
    /// The (from, to) pairs this engine can do with what the probe found.
    fn conversions(&self, info: &EngineInfo) -> Vec<(Format, Format)>;
    fn plan(
        &self,
        info: &EngineInfo,
        from: Format,
        to: Format,
        paths: &Paths,
    ) -> Result<Plan, PlanError>;
    /// Reads one line of the engine's stderr. Returns progress from 0 to 1
    /// when the line tells it.
    fn progress(&self, _line: &str, _state: &mut ProgressState) -> Option<f64> {
        None
    }
}

/// Per-run memory for [`Engine::progress`].
#[derive(Debug, Default)]
pub struct ProgressState {
    pub total_seconds: Option<f64>,
    pub total_pages: Option<f64>,
}

/// The engines Pivot knows, in the order the registry prefers them.
pub fn all() -> Vec<Box<dyn Engine>> {
    vec![
        Box::new(vips::Vips),
        Box::new(ffmpeg::Ffmpeg),
        Box::new(poppler::Poppler),
        Box::new(archive::Bsdtar),
        Box::new(subtitle::Subtitles),
        Box::new(tables::Tables),
        Box::new(tesseract::Tesseract),
        Box::new(ghostscript::Ghostscript),
        Box::new(qpdf::Qpdf),
        // LibreOffice before Pandoc: between office formats it keeps the
        // layout, where Pandoc keeps only the structure.
        Box::new(libreoffice::LibreOffice),
        Box::new(pandoc::Pandoc),
        Box::new(exiftool::Exiftool),
    ]
}

/// Finds `name` on `PATH`.
pub fn find_program(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .map(|dir| dir.join(name))
        .find(|p| p.is_file())
}

/// Runs a probe command (our own arguments, no user files) and returns its
/// standard output and error together, or `None` if it did not start.
pub(crate) fn probe_output(program: &Path, args: &[&str]) -> Option<String> {
    let out = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .output()
        .ok()?;
    let mut text = String::from_utf8_lossy(&out.stdout).into_owned();
    text.push_str(&String::from_utf8_lossy(&out.stderr));
    Some(text)
}

/// `"name"` and the output folder joined, as an argument.
pub(crate) fn out(paths: &Paths, name: &str) -> OsString {
    paths.out_dir.join(name).into_os_string()
}

/// A new empty folder in the temp folder, for a probe. Each call gets its
/// own: probes can run at once on several threads of one process, and each
/// removes its folder when done.
pub(crate) fn probe_dir(tag: &str) -> Option<PathBuf> {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("pivot-{tag}-{}-{n}", std::process::id()));
    std::fs::create_dir(&dir).ok()?;
    Some(dir)
}
