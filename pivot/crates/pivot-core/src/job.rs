// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! One request from start to finish: check each input by content, pick the
//! engine, run its plan in the sandbox into a staging folder beside the
//! destination, then place the result under a free name. A cancelled or
//! failed run leaves nothing behind.

use std::io;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::engine::exiftool::Field;
use crate::engine::{Output, Paths, ProgressState, Step};
use crate::format::{Format, sniff};
use crate::matrix;
use crate::place::{LocalPlacer, Placer, split_name};
use crate::registry::{OperationId, Registry};
use crate::sandbox::Sandbox;
use crate::tool::{self, Options, Tool};
use crate::uri;

#[derive(Debug, Clone)]
pub struct Request {
    pub operation: OperationId,
    pub inputs: Vec<PathBuf>,
    /// Where results go. `None`: beside each input.
    pub output_folder: Option<PathBuf>,
    /// Send each original to the Trash after its result is in place.
    pub replace_original: bool,
    /// A tool's options; missing ones take their defaults, unknown keys are
    /// ignored. Conversions read none.
    pub options: Options,
}

/// Shared cancel flag: set it from any thread and the running engine stops.
#[derive(Debug, Clone, Default)]
pub struct Cancel(Arc<AtomicBool>);

impl Cancel {
    pub fn cancel(&self) {
        self.0.store(true, Ordering::SeqCst);
    }
    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    Done,
    Failed,
    Cancelled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ErrorCode {
    UnsupportedInput,
    EngineMissing,
    EngineFailed,
    NoSpace,
    PermissionDenied,
    Timeout,
    NotAllowed,
    InvalidOptions,
    Internal,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JobError {
    pub code: ErrorCode,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub input: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OutputEntry {
    pub input: String,
    pub output: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bytes: Option<u64>,
}

/// The result, as `interfaces/job.schema.json` `#/$defs/result` describes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JobResult {
    pub schema: String,
    pub state: State,
    pub outputs: Vec<OutputEntry>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<JobError>,
}

pub struct Runner {
    pub registry: Registry,
    pub sandbox: Sandbox,
    pub placer: Box<dyn Placer>,
    /// The longest one engine command may run.
    pub timeout: Duration,
}

/// Progress for the whole request, 0 to 1, or `None` while an engine cannot
/// tell; and the name of the file being worked on.
pub type ProgressFn<'a> = dyn FnMut(Option<f64>, &str) + 'a;

impl Runner {
    /// Probes engines and the sandbox, with Pivot's own placer.
    pub fn detect() -> Self {
        Runner {
            registry: Registry::detect(),
            sandbox: Sandbox::detect(),
            placer: Box::new(LocalPlacer),
            timeout: Duration::from_secs(6 * 3600),
        }
    }

    pub fn run(&self, request: &Request, cancel: &Cancel, progress: &mut ProgressFn) -> JobResult {
        let what = match what(request) {
            Ok(what) => what,
            Err(Failure::Error(e)) => {
                return JobResult {
                    schema: SCHEMA.into(),
                    state: State::Failed,
                    outputs: Vec::new(),
                    error: Some(e),
                };
            }
            Err(Failure::Cancelled) => return JobResult::cancelled(),
        };
        let mut outputs = Vec::new();
        let mut first_error = None;
        // A combining tool runs once over all the files, in order.
        let groups: Vec<&[PathBuf]> = match &what {
            What::Tool(tool, _) if tool.combines() => vec![&request.inputs[..]],
            _ => request.inputs.chunks(1).collect(),
        };
        let count = groups.len().max(1) as f64;
        for (i, group) in groups.into_iter().enumerate() {
            let Some(input) = group.first() else { continue };
            let name = display_name(input);
            let mut step_progress =
                |p: Option<f64>| progress(p.map(|p| (i as f64 + p) / count), &name);
            step_progress(Some(0.0));
            match self.run_one(request, &what, group, cancel, &mut step_progress) {
                Ok(entry) => outputs.push(entry),
                Err(Failure::Cancelled) => {
                    return JobResult {
                        schema: SCHEMA.into(),
                        state: State::Cancelled,
                        outputs,
                        error: None,
                    };
                }
                Err(Failure::Error(mut e)) => {
                    e.input = Some(uri::from_path(input));
                    first_error.get_or_insert(e);
                }
            }
        }
        progress(Some(1.0), "");
        JobResult {
            schema: SCHEMA.into(),
            state: if first_error.is_some() {
                State::Failed
            } else {
                State::Done
            },
            outputs,
            error: first_error,
        }
    }

    fn run_one(
        &self,
        request: &Request,
        what: &What,
        group: &[PathBuf],
        cancel: &Cancel,
        progress: &mut dyn FnMut(Option<f64>),
    ) -> Result<OutputEntry, Failure> {
        let mut files: Vec<(PathBuf, Format)> = Vec::new();
        for input in group {
            let input = input
                .canonicalize()
                .map_err(|e| io_failure(e, &format!("Cannot read {}", display_name(input))))?;
            if !input.is_file() {
                return Err(fail(
                    ErrorCode::UnsupportedInput,
                    format!("{} is not a file", display_name(&input)),
                ));
            }
            let from = sniff(&input)
                .map_err(|e| io_failure(e, &format!("Cannot read {}", display_name(&input))))?
                .ok_or_else(|| {
                    fail(
                        ErrorCode::UnsupportedInput,
                        format!("Pivot cannot work with {}", display_name(&input)),
                    )
                })?;
            files.push((input, from));
        }
        let Some((input, from)) = files.first().cloned() else {
            return Err(fail(
                ErrorCode::InvalidOptions,
                "No files were given".into(),
            ));
        };
        let formats: Vec<Format> = files.iter().map(|(_, f)| *f).collect();
        let (engine, info, to) = match what {
            What::Convert(to) => {
                let to = *to;
                let Some((engine, info)) = self.registry.route(from, to) else {
                    return Err(if from != to && matrix::targets(from).contains(&to) {
                        fail(
                            ErrorCode::EngineMissing,
                            format!(
                                "Converting {} to {} needs a program that is not installed",
                                from.label(),
                                to.label()
                            ),
                        )
                    } else {
                        fail(
                            ErrorCode::UnsupportedInput,
                            format!(
                                "{} cannot be converted to {}",
                                display_name(&input),
                                to.label()
                            ),
                        )
                    });
                };
                (engine, info, to)
            }
            What::Tool(tool, _) => {
                // Every file of a combined run must suit the tool.
                if let Some((other, f)) = files
                    .iter()
                    .skip(1)
                    .find(|(_, f)| self.registry.tool_route(*tool, *f).is_none())
                {
                    return Err(fail(
                        ErrorCode::UnsupportedInput,
                        format!(
                            "{} does not work on {} ({})",
                            tool.label(),
                            display_name(other),
                            f.label()
                        ),
                    ));
                }
                if files.len() < tool.min_inputs() {
                    return Err(fail(
                        ErrorCode::InvalidOptions,
                        format!(
                            "{} needs at least {} files",
                            tool.label(),
                            tool.min_inputs()
                        ),
                    ));
                }
                let Some((engine, info)) = self.registry.tool_route(*tool, from) else {
                    return Err(if tool.engines(from).is_empty() {
                        fail(
                            ErrorCode::UnsupportedInput,
                            format!("{} does not work on {}", tool.label(), display_name(&input)),
                        )
                    } else {
                        fail(
                            ErrorCode::EngineMissing,
                            format!(
                                "{} for {} needs a program that is not installed",
                                tool.label(),
                                from.label()
                            ),
                        )
                    });
                };
                (engine, info, tool.output(from))
            }
        };

        // A tool's options, checked against this file's format before any
        // work folder exists.
        let options = match what {
            What::Tool(tool, given) => tool::resolve(&tool.options(&formats), given)
                .and_then(|options| tool.check(&options).map(|()| options))
                .map_err(|e| fail(ErrorCode::InvalidOptions, e))?,
            What::Convert(_) => Options::new(),
        };
        // Some tools write another format by their options (OCR: a PDF or
        // text).
        let to = match what {
            What::Tool(tool, _) => tool.output_for(from, &options),
            What::Convert(_) => to,
        };
        // What the tool needs to know first, before any work folder exists.
        let mut facts = tool::Facts::default();
        if let What::Tool(tool, _) = what {
            if tool.needs_size(from) {
                let (size, alpha) = self.picture_size(&input, from)?;
                facts.size = Some(size);
                facts.alpha = alpha;
            }
            if tool.needs_pages(from) {
                facts.pages = self.page_sizes(&input, from)?;
            }
            if tool.needs_media(from) {
                for (file, format) in &files {
                    facts.media.push(self.media(file, *format)?);
                }
            }
        }

        let folder = match &request.output_folder {
            Some(f) => f.clone(),
            None => input
                .parent()
                .map(Path::to_path_buf)
                .unwrap_or_else(|| PathBuf::from("/")),
        };
        let staging = Staging::new(&folder)
            .map_err(|e| io_failure(e, &format!("Cannot write in {}", folder.display())))?;
        // Engines never see the user's file names: inside the sandbox the
        // inputs are /tmp/in/input.<ext>, input-2.<ext>…; outside, links
        // with those names.
        let names: Vec<String> = files
            .iter()
            .enumerate()
            .map(|(i, (_, f))| match i {
                0 => format!("input.{}", f.ext()),
                _ => format!("input-{}.{}", i + 1, f.ext()),
            })
            .collect();
        let mut seen = Vec::new();
        for ((file, _), name) in files.iter().zip(&names) {
            if self.sandbox.is_on() {
                seen.push(Path::new(crate::sandbox::IN_DIR).join(name));
            } else {
                let link = staging.inbox.join(name);
                std::os::unix::fs::symlink(file, &link)
                    .map_err(|e| io_failure(e, "Cannot prepare the work folder"))?;
                seen.push(link);
            }
        }
        let plan_input = seen[0].clone();
        let plan_out = if self.sandbox.is_on() {
            PathBuf::from(crate::sandbox::OUT_DIR)
        } else {
            staging.outbox.clone()
        };
        facts.inputs = seen;
        let binds: Vec<(&Path, &str)> = files
            .iter()
            .zip(&names)
            .map(|((file, _), name)| (file.as_path(), name.as_str()))
            .collect();
        let paths = Paths {
            input: &plan_input,
            out_dir: &plan_out,
        };
        let plan = match what {
            What::Convert(to) => engine.plan(info, from, *to, &paths),
            What::Tool(tool, _) => tool.plan(from, info, &options, &facts, &paths),
        }
        .map_err(|_| fail(ErrorCode::Internal, "The engine refused the plan".into()))?;

        let mut state = ProgressState::default();
        for step in plan.steps {
            if cancel.is_cancelled() {
                return Err(Failure::Cancelled);
            }
            match step {
                Step::MakeDir(name) => std::fs::create_dir(staging.outbox.join(name))
                    .map_err(|e| io_failure(e, "Cannot prepare the work folder"))?,
                Step::Native(work) => work(&input, &staging.outbox).map_err(|e| {
                    fail(ErrorCode::EngineFailed, format!("Could not convert: {e}"))
                })?,
                Step::Run { program, args } => {
                    let mut command =
                        self.sandbox
                            .command_with(&program, &args, &binds, &staging.outbox);
                    let tail = self.run_command(&mut command, cancel, &mut |line| {
                        if let Some(p) = engine.progress(line, &mut state) {
                            progress(Some(p));
                        }
                    })?;
                    if let Some(message) = tail {
                        return Err(fail(ErrorCode::EngineFailed, message));
                    }
                }
            }
        }

        let (stem, _) = split_name(&display_name(&input)).to_owned_pair();
        // A tool's result keeps the name with a word added.
        let stem = match what {
            What::Tool(tool, _) => format!("{stem} ({})", tool.suffix_for(&options)),
            What::Convert(_) => stem,
        };
        let (staged, wanted) = match &plan.output {
            Output::File(name) => (staging.outbox.join(name), format!("{stem}.{}", to.ext())),
            Output::Collect(dir) => {
                let dir = staging.outbox.join(dir);
                let mut entries: Vec<_> = std::fs::read_dir(&dir)
                    .map_err(|e| io_failure(e, "The engine left no result"))?
                    .filter_map(|e| e.ok().map(|e| e.path()))
                    .collect();
                match entries.len() {
                    0 => {
                        return Err(fail(
                            ErrorCode::EngineFailed,
                            "The engine made nothing".into(),
                        ));
                    }
                    1 => (entries.remove(0), format!("{stem}.{}", to.ext())),
                    _ => (dir, stem.clone()),
                }
            }
        };
        if staged.symlink_metadata().is_err() {
            return Err(fail(
                ErrorCode::EngineFailed,
                "The engine made nothing".into(),
            ));
        }
        let placed = self
            .placer
            .place(&staged, &folder, &wanted)
            .map_err(|e| io_failure(e, &format!("Cannot save in {}", folder.display())))?;
        let bytes = std::fs::metadata(&placed)
            .ok()
            .filter(|m| m.is_file())
            .map(|m| m.len());
        if request.replace_original {
            self.placer.trash_original(&input).map_err(|e| {
                fail(
                    ErrorCode::PermissionDenied,
                    format!(
                        "Saved {}, but could not move the original to the Trash: {e}",
                        display_name(&placed)
                    ),
                )
            })?;
        }
        progress(Some(1.0));
        Ok(OutputEntry {
            input: uri::from_path(&input),
            output: uri::from_path(&placed),
            bytes,
        })
    }

    /// The details stored inside `input` (camera, location, title…), read
    /// by ExifTool in the sandbox, grouped, each marked editable or not. The
    /// Metadata tool's window shows them; `pivot metadata` prints them.
    pub fn read_metadata(&self, input: &Path) -> Result<Vec<Field>, JobError> {
        let error = |f: Failure| match f {
            Failure::Error(e) => e,
            Failure::Cancelled => JobError {
                code: ErrorCode::Internal,
                message: "Reading was stopped".into(),
                input: None,
            },
        };
        let input = input.canonicalize().map_err(|e| {
            error(io_failure(
                e,
                &format!("Cannot read {}", display_name(input)),
            ))
        })?;
        let from = sniff(&input)
            .map_err(|e| {
                error(io_failure(
                    e,
                    &format!("Cannot read {}", display_name(&input)),
                ))
            })?
            .filter(|_| input.is_file())
            .ok_or_else(|| {
                error(fail(
                    ErrorCode::UnsupportedInput,
                    format!("Pivot cannot work with {}", display_name(&input)),
                ))
            })?;
        let Some((_, info)) = self
            .registry
            .engines
            .iter()
            .find(|(e, _)| e.id() == "exiftool")
        else {
            return Err(error(fail(
                ErrorCode::EngineMissing,
                "Reading details needs ExifTool, which is not installed".into(),
            )));
        };
        let text = self
            .capture(
                &info.program,
                &["-json", "-G1", "-a", "-s", "-api", "LargeFileSupport=1"],
                &input,
                from,
                "ExifTool",
            )
            .map_err(error)?;
        crate::engine::exiftool::parse_fields(&text)
            .map_err(|e| error(fail(ErrorCode::EngineFailed, e)))
    }

    /// A picture to draw a box on: a picture is itself; a video gives a
    /// typical frame from its start, upright and at full size, saved in
    /// Pivot's cache. FFmpeg makes it in the sandbox.
    pub fn preview(&self, input: &Path) -> Result<PathBuf, JobError> {
        self.preview_at(input, None)
    }

    /// A video's frame at `at` seconds (a picture is itself), as
    /// [`Runner::preview`] does without a time.
    pub fn preview_at(&self, input: &Path, at: Option<f64>) -> Result<PathBuf, JobError> {
        let error = |f: Failure| match f {
            Failure::Error(e) => e,
            Failure::Cancelled => JobError {
                code: ErrorCode::Internal,
                message: "Reading was stopped".into(),
                input: None,
            },
        };
        let input = input.canonicalize().map_err(|e| {
            error(io_failure(
                e,
                &format!("Cannot read {}", display_name(input)),
            ))
        })?;
        let from = sniff(&input)
            .ok()
            .flatten()
            .filter(|_| input.is_file())
            .ok_or_else(|| {
                error(fail(
                    ErrorCode::UnsupportedInput,
                    format!("Pivot cannot work with {}", display_name(&input)),
                ))
            })?;
        if from.family() != crate::format::Family::Video {
            return Ok(input);
        }
        let Some((_, info)) = self
            .registry
            .engines
            .iter()
            .find(|(e, _)| e.id() == "ffmpeg")
        else {
            return Err(error(fail(
                ErrorCode::EngineMissing,
                "Showing a video needs FFmpeg, which is not installed".into(),
            )));
        };
        let at = at.filter(|t| t.is_finite() && *t >= 0.0);
        let seek = at.map(|t| format!("{t:.3}"));
        let mut before = vec!["-nostdin", "-hide_banner", "-loglevel", "error"];
        if let Some(seek) = &seek {
            before.extend(["-ss", seek.as_str()]);
        }
        before.push("-i");
        let mut after = vec!["-map", "0:v:0"];
        // Without a time, a typical frame from the start rather than a black one.
        if at.is_none() {
            after.extend(["-vf", "thumbnail"]);
        }
        after.extend([
            "-frames:v",
            "1",
            "-f",
            "image2pipe",
            "-c:v",
            "png",
            "pipe:1",
        ]);
        let png = self
            .capture_bytes(&info.program, &before, &after, &input, from, "FFmpeg")
            .map_err(error)?;
        if !png.starts_with(b"\x89PNG") {
            return Err(error(fail(
                ErrorCode::EngineFailed,
                format!("Could not take a frame from {}", display_name(&input)),
            )));
        }
        let kind = match at {
            Some(t) => format!("frame@{:.0}", t * 1000.0),
            None => "frame".into(),
        };
        save_preview(&input, &kind, &png).map_err(|e| error(io_failure(e, "Cannot save the frame")))
    }

    /// How long a video or recording lasts, and a strip to draw a timeline
    /// on: frames across a video, or the waveform of a recording. FFprobe
    /// and FFmpeg read it in the sandbox.
    pub fn timeline(&self, input: &Path) -> Result<Timeline, JobError> {
        let error = |f: Failure| match f {
            Failure::Error(e) => e,
            Failure::Cancelled => JobError {
                code: ErrorCode::Internal,
                message: "Reading was stopped".into(),
                input: None,
            },
        };
        let input = input.canonicalize().map_err(|e| {
            error(io_failure(
                e,
                &format!("Cannot read {}", display_name(input)),
            ))
        })?;
        let from = sniff(&input)
            .ok()
            .flatten()
            .filter(|_| input.is_file())
            .filter(|f| {
                matches!(
                    f.family(),
                    crate::format::Family::Video | crate::format::Family::Audio
                )
            })
            .ok_or_else(|| {
                error(fail(
                    ErrorCode::UnsupportedInput,
                    format!("{} is not a video or a recording", display_name(&input)),
                ))
            })?;
        let missing = || {
            error(fail(
                ErrorCode::EngineMissing,
                "Reading a video or recording needs FFmpeg, which is not installed".into(),
            ))
        };
        let ffmpeg = self
            .registry
            .engines
            .iter()
            .find(|(e, _)| e.id() == "ffmpeg")
            .map(|(_, i)| i.program.clone())
            .ok_or_else(missing)?;
        let ffprobe = ffmpeg
            .parent()
            .map(|d| d.join("ffprobe"))
            .filter(|p| p.is_file())
            .or_else(|| crate::engine::find_program("ffprobe"))
            .ok_or_else(missing)?;
        let text = self
            .capture(
                &ffprobe,
                &[
                    "-v",
                    "error",
                    "-show_entries",
                    "format=duration",
                    "-of",
                    "csv=p=0",
                ],
                &input,
                from,
                "FFprobe",
            )
            .map_err(error)?;
        let duration = text
            .trim()
            .parse::<f64>()
            .ok()
            .filter(|d| d.is_finite() && *d > 0.0)
            .ok_or_else(|| {
                error(fail(
                    ErrorCode::EngineFailed,
                    format!("Could not read how long {} lasts", display_name(&input)),
                ))
            })?;
        let video = from.family() == crate::format::Family::Video;
        let filter = if video {
            // Ten frames, spread over the whole video, side by side.
            format!(
                "fps={:.6},scale=-2:90,tile={STRIP_FRAMES}x1",
                STRIP_FRAMES as f64 / duration
            )
        } else {
            "aformat=channel_layouts=mono,showwavespic=s=1200x120:colors=0x8a8a8a".into()
        };
        let png = self
            .capture_bytes(
                &ffmpeg,
                &["-nostdin", "-hide_banner", "-loglevel", "error", "-i"],
                &[
                    if video { "-vf" } else { "-filter_complex" },
                    &filter,
                    "-frames:v",
                    "1",
                    "-f",
                    "image2pipe",
                    "-c:v",
                    "png",
                    "pipe:1",
                ],
                &input,
                from,
                "FFmpeg",
            )
            .map_err(error)?;
        let strip = if png.starts_with(b"\x89PNG") {
            Some(
                save_preview(&input, "strip", &png)
                    .map_err(|e| error(io_failure(e, "Cannot save the strip")))?,
            )
        } else {
            None
        };
        Ok(Timeline {
            duration,
            strip,
            video,
        })
    }

    /// A PDF and the Poppler program that reads it, or why not.
    fn pdf_reader(&self, input: &Path) -> Result<(PathBuf, PathBuf), JobError> {
        let input = input.canonicalize().map_err(|e| {
            stopped(io_failure(
                e,
                &format!("Cannot read {}", display_name(input)),
            ))
        })?;
        if !(input.is_file() && matches!(sniff(&input), Ok(Some(Format::Pdf)))) {
            return Err(stopped(fail(
                ErrorCode::UnsupportedInput,
                format!("{} is not a PDF", display_name(&input)),
            )));
        }
        let program = self
            .registry
            .engines
            .iter()
            .find(|(e, _)| e.id() == "poppler")
            .map(|(_, i)| i.program.clone())
            .ok_or_else(|| {
                stopped(fail(
                    ErrorCode::EngineMissing,
                    "Showing a PDF's pages needs Poppler, which is not installed".into(),
                ))
            })?;
        Ok((input, program))
    }

    /// Each page of a PDF as shown (turned as it says), in points, as
    /// pdfinfo reads them in the sandbox.
    fn page_sizes(&self, input: &Path, from: Format) -> Result<Vec<(f64, f64)>, Failure> {
        let pdfinfo = self
            .registry
            .engines
            .iter()
            .find(|(e, _)| e.id() == "poppler")
            .map(|(_, i)| i.program.with_file_name("pdfinfo"))
            .ok_or_else(|| {
                fail(
                    ErrorCode::EngineMissing,
                    "Reading a PDF's pages needs Poppler, which is not installed".into(),
                )
            })?;
        let text = self.capture(
            &pdfinfo,
            &["-f", "1", "-l", "1000000"],
            input,
            from,
            "pdfinfo",
        )?;
        Ok(parse_page_sizes(&text))
    }

    /// How many pages a PDF has, as pdfinfo reads it in the sandbox.
    pub fn page_count(&self, input: &Path) -> Result<u32, JobError> {
        let (input, pdftoppm) = self.pdf_reader(input)?;
        let pdfinfo = pdftoppm.with_file_name("pdfinfo");
        let text = self
            .capture(&pdfinfo, &[], &input, Format::Pdf, "pdfinfo")
            .map_err(stopped)?;
        text.lines()
            .find_map(|l| l.strip_prefix("Pages:"))
            .and_then(|n| n.trim().parse().ok())
            .ok_or_else(|| {
                stopped(fail(
                    ErrorCode::EngineFailed,
                    format!("Could not count the pages of {}", display_name(&input)),
                ))
            })
    }

    /// A small picture of a PDF's page (from 1), turned as the page is,
    /// drawn by pdftoppm in the sandbox and kept in Pivot's cache.
    pub fn page_picture(&self, input: &Path, page: u32) -> Result<PathBuf, JobError> {
        self.page_picture_at(input, page, 240)
    }

    /// A picture of a PDF's page `size` pixels on its longer side (at most
    /// 2400), as [`Runner::page_picture`] makes it.
    pub fn page_picture_at(&self, input: &Path, page: u32, size: u32) -> Result<PathBuf, JobError> {
        let (input, pdftoppm) = self.pdf_reader(input)?;
        let size = size.clamp(32, 2400);
        let kind = if size == 240 {
            format!("page@{page}")
        } else {
            format!("page@{page}x{size}")
        };
        if let Some(kept) = kept_preview(&input, &kind) {
            return Ok(kept);
        }
        let page = page.to_string();
        let png = self
            .capture_bytes(
                &pdftoppm,
                &[
                    "-f",
                    &page,
                    "-l",
                    &page,
                    "-scale-to",
                    &size.to_string(),
                    "-png",
                ],
                &[],
                &input,
                Format::Pdf,
                "pdftoppm",
            )
            .map_err(stopped)?;
        if !png.starts_with(b"\x89PNG") {
            return Err(stopped(fail(
                ErrorCode::EngineFailed,
                format!("Could not show page {page} of {}", display_name(&input)),
            )));
        }
        save_preview(&input, &kind, &png)
            .map_err(|e| stopped(io_failure(e, "Cannot save the page")))
    }

    /// A video's or recording's shape (size as shown, sound or not), read
    /// by FFprobe in the sandbox.
    fn media(&self, input: &Path, from: Format) -> Result<tool::Media, Failure> {
        let program = crate::engine::find_program("ffprobe").ok_or_else(|| {
            fail(
                ErrorCode::EngineMissing,
                "Reading a video needs FFprobe (part of FFmpeg)".into(),
            )
        })?;
        let text = self.capture(
            &program,
            &[
                "-v",
                "error",
                "-show_entries",
                "stream=codec_type,width,height,avg_frame_rate,sample_rate,channels:stream_side_data=rotation:format=duration",
                "-of",
                "json",
            ],
            input,
            from,
            "FFprobe",
        )?;
        let json: serde_json::Value = serde_json::from_str(&text).map_err(|_| {
            fail(
                ErrorCode::EngineFailed,
                format!("Could not read {}", display_name(input)),
            )
        })?;
        let mut media = tool::Media {
            duration: json["format"]["duration"]
                .as_str()
                .and_then(|d| d.parse().ok())
                .filter(|d: &f64| d.is_finite() && *d > 0.0)
                .unwrap_or(0.0),
            ..Default::default()
        };
        for stream in json["streams"].as_array().into_iter().flatten() {
            match stream["codec_type"].as_str() {
                Some("audio") if !media.audio => {
                    media.audio = true;
                    media.sample_rate = stream["sample_rate"]
                        .as_str()
                        .and_then(|r| r.parse().ok())
                        .unwrap_or(0);
                    media.channels = stream["channels"].as_u64().unwrap_or(0) as u32;
                }
                Some("video") if !media.video => {
                    media.video = true;
                    // "30000/1001" → 29.97.
                    media.fps = stream["avg_frame_rate"]
                        .as_str()
                        .and_then(|r| {
                            let (n, d) = r.split_once('/')?;
                            let (n, d): (f64, f64) = (n.parse().ok()?, d.parse().ok()?);
                            (d > 0.0).then(|| n / d)
                        })
                        .filter(|f| f.is_finite() && *f > 0.0 && *f <= 240.0)
                        .unwrap_or(0.0);
                    let w = stream["width"].as_u64().unwrap_or(0) as u32;
                    let h = stream["height"].as_u64().unwrap_or(0) as u32;
                    let turned = stream["side_data_list"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(|d| d["rotation"].as_f64())
                        .any(|r| (r.abs() - 90.0).abs() < 1.0 || (r.abs() - 270.0).abs() < 1.0);
                    (media.width, media.height) = if turned { (h, w) } else { (w, h) };
                }
                _ => {}
            }
        }
        Ok(media)
    }

    /// A picture's width and height as it is shown, turned upright (EXIF
    /// orientation 5 to 8 swaps them), and whether it has an alpha band,
    /// read by vipsheader in the sandbox.
    fn picture_size(&self, input: &Path, from: Format) -> Result<((u32, u32), bool), Failure> {
        let program = crate::engine::find_program("vipsheader").ok_or_else(|| {
            fail(
                ErrorCode::EngineMissing,
                "Reading the picture's size needs vipsheader (libvips-tools)".into(),
            )
        })?;
        let text = self.capture(&program, &["-a"], input, from, "vipsheader")?;
        let field = |name: &str| {
            text.lines()
                .find_map(|l| l.strip_prefix(name)?.strip_prefix(':'))
                .and_then(|v| v.split_whitespace().next()?.parse::<u32>().ok())
        };
        let (Some(width), Some(height)) = (field("width"), field("height")) else {
            return Err(fail(
                ErrorCode::EngineFailed,
                format!("Could not read the size of {}", display_name(input)),
            ));
        };
        let cmyk = text
            .lines()
            .any(|l| l.starts_with("interpretation:") && l.contains("cmyk"));
        // Grey or colour plus one band more is alpha; CMYK has four of its own.
        let alpha = match field("bands") {
            Some(2) => true,
            Some(4) => !cmyk,
            Some(5) => true,
            _ => false,
        };
        let size = match field("orientation") {
            Some(5..=8) => (height, width),
            _ => (width, height),
        };
        Ok((size, alpha))
    }

    /// Runs `program args… <input>` in the sandbox and returns what it
    /// printed, within a minute. For engines that answer questions.
    fn capture(
        &self,
        program: &Path,
        args: &[&str],
        input: &Path,
        from: Format,
        who: &str,
    ) -> Result<String, Failure> {
        let bytes = self.capture_bytes(program, args, &[], input, from, who)?;
        Ok(String::from_utf8_lossy(&bytes).into_owned())
    }

    /// Runs `program before… <input> after…` in the sandbox and returns
    /// what it printed, within a minute.
    fn capture_bytes(
        &self,
        program: &Path,
        before: &[&str],
        after: &[&str],
        input: &Path,
        from: Format,
        who: &str,
    ) -> Result<Vec<u8>, Failure> {
        let dir = crate::engine::probe_dir("read")
            .ok_or_else(|| fail(ErrorCode::Internal, "Cannot make a work folder".into()))?;
        let result = self.capture_in(program, before, after, input, from, who, &dir);
        let _ = std::fs::remove_dir_all(&dir);
        result
    }

    #[allow(clippy::too_many_arguments)]
    fn capture_in(
        &self,
        program: &Path,
        before: &[&str],
        after: &[&str],
        input: &Path,
        from: Format,
        who: &str,
        dir: &Path,
    ) -> Result<Vec<u8>, Failure> {
        let input_name = format!("input.{}", from.ext());
        let seen = if self.sandbox.is_on() {
            Path::new(crate::sandbox::IN_DIR).join(&input_name)
        } else {
            let link = dir.join(&input_name);
            std::os::unix::fs::symlink(input, &link)
                .map_err(|e| io_failure(e, "Cannot prepare the work folder"))?;
            link
        };
        let mut args: Vec<std::ffi::OsString> = before.iter().map(Into::into).collect();
        if program.file_name().is_some_and(|n| n == "ffmpeg") {
            args.push(crate::engine::ffmpeg::file_url(&seen));
        } else {
            args.push(seen.into_os_string());
        }
        args.extend(after.iter().map(Into::into));
        let mut child = self
            .sandbox
            .command(program, &args, Some((input, &input_name)), dir)
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| {
                fail(
                    ErrorCode::EngineMissing,
                    format!("Could not start {who}: {e}"),
                )
            })?;
        let mut stdout = child.stdout.take().expect("stdout is piped");
        let reader = std::thread::spawn(move || {
            let mut bytes = Vec::new();
            let _ = io::Read::read_to_end(&mut stdout, &mut bytes);
            bytes
        });
        let limit = self.timeout.min(Duration::from_secs(60));
        let started = Instant::now();
        let status = loop {
            match child.try_wait() {
                Ok(Some(status)) => break status,
                Ok(None) if started.elapsed() > limit => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(fail(
                        ErrorCode::Timeout,
                        format!("{who} took too long and was stopped"),
                    ));
                }
                Ok(None) => std::thread::sleep(Duration::from_millis(20)),
                Err(e) => return Err(fail(ErrorCode::Internal, e.to_string())),
            }
        };
        let text = reader.join().unwrap_or_default();
        // A failed run says nothing useful on stdout.
        if !status.success() && text.trim_ascii().is_empty() {
            return Err(fail(
                ErrorCode::EngineFailed,
                format!("{who} could not read {}", display_name(input)),
            ));
        }
        Ok(text)
    }

    /// Runs one engine command. `Ok(None)` on success, `Ok(Some(message))`
    /// when the engine failed, with the end of what it printed.
    fn run_command(
        &self,
        command: &mut std::process::Command,
        cancel: &Cancel,
        on_line: &mut dyn FnMut(&str),
    ) -> Result<Option<String>, Failure> {
        let mut child = command
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| {
                fail(
                    ErrorCode::EngineMissing,
                    format!("Could not start the engine: {e}"),
                )
            })?;
        let stderr = child.stderr.take().expect("stderr is piped");
        let (tx, rx) = mpsc::channel::<String>();
        let reader = std::thread::spawn(move || {
            use std::io::BufRead;
            // Engines end progress lines with \r or \n.
            let mut buf = Vec::new();
            let mut r = io::BufReader::new(stderr);
            loop {
                buf.clear();
                match r.read_until(b'\n', &mut buf) {
                    Ok(0) | Err(_) => break,
                    Ok(_) => {
                        for part in String::from_utf8_lossy(&buf).split('\r') {
                            if tx.send(part.trim_end().to_string()).is_err() {
                                return;
                            }
                        }
                    }
                }
            }
        });
        let started = Instant::now();
        let mut tail: Vec<String> = Vec::new();
        let outcome = loop {
            if cancel.is_cancelled() {
                break Err(Failure::Cancelled);
            }
            if started.elapsed() > self.timeout {
                break Err(fail(
                    ErrorCode::Timeout,
                    "The engine took too long and was stopped".into(),
                ));
            }
            match rx.recv_timeout(Duration::from_millis(100)) {
                Ok(line) => {
                    on_line(&line);
                    if !line.is_empty() && !line.contains('=') {
                        tail.push(line);
                        if tail.len() > 8 {
                            tail.remove(0);
                        }
                    }
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => break Ok(()),
            }
        };
        if outcome.is_err() {
            let _ = child.kill();
        }
        let status = child
            .wait()
            .map_err(|e| fail(ErrorCode::Internal, e.to_string()))?;
        let _ = reader.join();
        outcome?;
        if status.success() {
            Ok(None)
        } else {
            let detail = tail.join("\n");
            Ok(Some(if detail.is_empty() {
                format!("The engine stopped with {status}")
            } else {
                format!("The engine could not convert this file:\n{detail}")
            }))
        }
    }
}

const SCHEMA: &str = "pivot.result/1";

/// What a request does to each input.
enum What {
    Convert(Format),
    Tool(&'static dyn Tool, Options),
}

/// The request's operation. A tool's options are checked for each input
/// against that input's format, before anything runs for it.
fn what(request: &Request) -> Result<What, Failure> {
    if let Some(to) = request.operation.target() {
        return Ok(What::Convert(to));
    }
    let tool = request.operation.tool_of().ok_or_else(|| {
        fail(
            ErrorCode::Internal,
            format!("Unknown operation {}", request.operation.0),
        )
    })?;
    Ok(What::Tool(tool, request.options.clone()))
}

impl JobResult {
    /// A job stopped before it made anything.
    pub fn cancelled() -> Self {
        JobResult {
            schema: SCHEMA.into(),
            state: State::Cancelled,
            outputs: Vec::new(),
            error: None,
        }
    }
}

enum Failure {
    Cancelled,
    Error(JobError),
}

fn fail(code: ErrorCode, message: String) -> Failure {
    Failure::Error(JobError {
        code,
        message,
        input: None,
    })
}

fn io_failure(e: io::Error, what: &str) -> Failure {
    let code = match e.kind() {
        io::ErrorKind::PermissionDenied | io::ErrorKind::ReadOnlyFilesystem => {
            ErrorCode::PermissionDenied
        }
        io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded => ErrorCode::NoSpace,
        io::ErrorKind::NotFound | io::ErrorKind::InvalidData => ErrorCode::UnsupportedInput,
        _ => ErrorCode::Internal,
    };
    fail(code, format!("{what}: {e}"))
}

/// Frames across a video's timeline strip.
const STRIP_FRAMES: u32 = 10;

/// What a timeline is drawn from: see [`Runner::timeline`].
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Timeline {
    /// In seconds.
    pub duration: f64,
    /// Frames or a waveform, when FFmpeg could draw them.
    pub strip: Option<PathBuf>,
    pub video: bool,
}

/// Most frames kept in the preview cache; older ones are removed.
const PREVIEWS_KEPT: usize = 16;

/// Saves a video's frame under `~/.cache/pivot/previews`, named for the
/// file, its size and when it changed, so a changed video gets a new frame
/// and the window never shows a stale one.
/// "Page    1 size:  612 x 792 pts (letter)" and "Page    1 rot:   90" for
/// each page → its width and height as shown.
fn parse_page_sizes(text: &str) -> Vec<(f64, f64)> {
    let mut pages: Vec<(f64, f64)> = Vec::new();
    for line in text.lines() {
        let Some(rest) = line.strip_prefix("Page ") else {
            continue;
        };
        if let Some((_, size)) = rest.split_once(" size:") {
            let mut parts = size.split_whitespace();
            let w = parts.next().and_then(|v| v.parse().ok());
            let h = parts.nth(1).and_then(|v| v.parse().ok());
            if let (Some(w), Some(h)) = (w, h) {
                pages.push((w, h));
            }
        } else if let Some((_, turn)) = rest.split_once(" rot:")
            && matches!(turn.trim(), "90" | "270")
            && let Some(last) = pages.last_mut()
        {
            *last = (last.1, last.0);
        }
    }
    pages
}

/// A failure while only reading a file, as an error (reading is not stopped
/// by anyone, so a stop is an internal one).
fn stopped(f: Failure) -> JobError {
    match f {
        Failure::Error(e) => e,
        Failure::Cancelled => JobError {
            code: ErrorCode::Internal,
            message: "Reading was stopped".into(),
            input: None,
        },
    }
}

/// Where a preview of `input` (of this kind, as the file is now) is kept.
fn preview_path(input: &Path, kind: &str) -> io::Result<PathBuf> {
    use std::hash::{Hash, Hasher};
    let base = std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")))
        .ok_or_else(|| io::Error::other("no cache folder"))?;
    let dir = base.join("pivot").join("previews");
    let meta = std::fs::metadata(input)?;
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    input.hash(&mut hasher);
    kind.hash(&mut hasher);
    meta.len().hash(&mut hasher);
    meta.modified().ok().hash(&mut hasher);
    Ok(dir.join(format!("{:016x}.png", hasher.finish())))
}

/// A preview made before and still right for the file as it is.
fn kept_preview(input: &Path, kind: &str) -> Option<PathBuf> {
    preview_path(input, kind).ok().filter(|p| p.is_file())
}

fn save_preview(input: &Path, kind: &str, png: &[u8]) -> io::Result<PathBuf> {
    let path = preview_path(input, kind)?;
    let dir = path.parent().expect("previews have a folder");
    std::fs::create_dir_all(dir)?;
    let part = path.with_extension("part");
    std::fs::write(&part, png)?;
    std::fs::rename(&part, &path)?;
    // The oldest go once there are too many.
    if let Ok(entries) = std::fs::read_dir(dir) {
        let mut files: Vec<_> = entries
            .flatten()
            .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
            .collect();
        if files.len() > PREVIEWS_KEPT {
            files.sort();
            for (_, old) in &files[..files.len() - PREVIEWS_KEPT] {
                if old != &path {
                    let _ = std::fs::remove_file(old);
                }
            }
        }
    }
    Ok(path)
}

fn display_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string())
}

trait OwnedPair {
    fn to_owned_pair(self) -> (String, String);
}

impl OwnedPair for (&str, &str) {
    fn to_owned_pair(self) -> (String, String) {
        (self.0.to_string(), self.1.to_string())
    }
}

/// A hidden work folder inside the destination folder, so the final
/// rename is on the same filesystem. Removed when dropped, whatever
/// happened. `remove_dir_all` does not follow the input link.
struct Staging {
    root: PathBuf,
    inbox: PathBuf,
    outbox: PathBuf,
}

impl Staging {
    fn new(folder: &Path) -> io::Result<Self> {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let root = folder.join(format!(".pivot-work-{}-{n}", std::process::id()));
        std::fs::create_dir(&root)?;
        let staging = Staging {
            inbox: root.join("in"),
            outbox: root.join("out"),
            root,
        };
        std::fs::create_dir(&staging.inbox)?;
        std::fs::create_dir(&staging.outbox)?;
        Ok(staging)
    }
}

impl Drop for Staging {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

/// The formats of these files, or the first one Pivot cannot read.
pub fn formats_of(paths: &[PathBuf]) -> Result<Vec<Format>, PathBuf> {
    paths
        .iter()
        .map(|p| sniff(p).ok().flatten().ok_or_else(|| p.clone()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_sizes_are_read_as_shown() {
        let text = "Pages:           2\n\
                    Page    1 size:  612 x 792 pts (letter)\n\
                    Page    1 rot:   0\n\
                    Page    2 size:  595.276 x 841.89 pts (A4)\n\
                    Page    2 rot:   90\n";
        assert_eq!(parse_page_sizes(text), [(612.0, 792.0), (841.89, 595.276)]);
    }
}
