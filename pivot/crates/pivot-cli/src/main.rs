// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The `pivot` command (interfaces/cli.md). Scripts and file manager
//! actions use it; tests use it too.
//!
//! Exit codes: 0 done, 1 failed, 2 bad arguments, 3 unsupported input,
//! 4 engine missing, 130 cancelled.

use std::io::{IsTerminal, Write};
use std::path::PathBuf;
use std::process::ExitCode;

use pivot_core::job::{ErrorCode, State, formats_of};
use pivot_core::tool::{OptionKind, OptionValue, Options};
use pivot_core::{Cancel, Operation, OperationId, Request, Runner};

const USAGE: &str = "\
Usage:
  pivot list [--mime TYPE] [--json]       what this machine can do
  pivot ops FILE... [--json]              operations that fit these files
  pivot run OPERATION FILE... [options]   run one
  pivot engines [--json]                  engines found, and the sandbox
  pivot metadata FILE [--json]            the details stored inside a file

Options for run:
  --to DIR      put results in DIR (default: beside each file)
  --replace     move each original to the Trash after its result is saved
  --set KEY=VALUE
                a tool's option, such as --set level=strong; pivot ops
                lists each tool's options
  --field GROUP:NAME=TEXT
                for metadata: set a field, such as --field XMP-dc:Title=Trip
  --remove-field GROUP:NAME
                for metadata: remove a field; pivot metadata lists them
  --json        print the result as JSON (interfaces/job.schema.json)

OPERATION is an id such as convert:audio/mpeg or tool:compress, or a short
name: mp3, jpeg, compress.
";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(code) => ExitCode::from(code),
        Err(message) => {
            eprintln!("pivot: {message}\n\n{USAGE}");
            ExitCode::from(2)
        }
    }
}

struct Flags {
    json: bool,
    replace: bool,
    to: Option<PathBuf>,
    mime: Option<String>,
    options: Options,
    rest: Vec<String>,
}

fn flags(args: &[String]) -> Result<Flags, String> {
    let mut f = Flags {
        json: false,
        replace: false,
        to: None,
        mime: None,
        options: Options::new(),
        rest: Vec::new(),
    };
    let mut it = args.iter();
    let mut only_files = false;
    while let Some(a) = it.next() {
        if only_files {
            f.rest.push(a.clone());
            continue;
        }
        match a.as_str() {
            "--" => only_files = true,
            "--json" => f.json = true,
            "--replace" => f.replace = true,
            "--to" => f.to = Some(PathBuf::from(it.next().ok_or("--to needs a folder")?)),
            "--mime" => f.mime = Some(it.next().ok_or("--mime needs a type")?.clone()),
            "--set" => {
                let pair = it.next().ok_or("--set needs KEY=VALUE")?;
                let (key, value) = pair
                    .split_once('=')
                    .filter(|(k, _)| !k.is_empty())
                    .ok_or_else(|| format!("--set needs KEY=VALUE, not {pair}"))?;
                f.options.insert(key.to_string(), OptionValue::parse(value));
            }
            "--field" | "--remove-field" => {
                let given = it.next().ok_or_else(|| format!("{a} needs GROUP:NAME"))?;
                let (name, text) = if a == "--field" {
                    let (name, text) = given
                        .split_once('=')
                        .ok_or_else(|| format!("--field needs GROUP:NAME=TEXT, not {given}"))?;
                    (name, Some(text.to_string()))
                } else {
                    (given.as_str(), None)
                };
                let entry = f
                    .options
                    .entry("fields".to_string())
                    .or_insert_with(|| OptionValue::Fields(Default::default()));
                let OptionValue::Fields(fields) = entry else {
                    return Err("--field cannot be used with --set fields=".into());
                };
                fields.insert(name.to_string(), text);
            }
            s if s.starts_with("--") => return Err(format!("unknown option {s}")),
            _ => f.rest.push(a.clone()),
        }
    }
    Ok(f)
}

fn run(args: &[String]) -> Result<u8, String> {
    let Some((command, rest)) = args.split_first() else {
        return Err("no command given".into());
    };
    let f = flags(rest)?;
    match command.as_str() {
        "list" => list(&f),
        "ops" => ops(&f),
        "run" => run_operation(&f),
        "engines" => engines(&f),
        "metadata" => metadata(&f),
        "help" | "--help" | "-h" => {
            print!("{USAGE}");
            Ok(0)
        }
        other => Err(format!("unknown command {other}")),
    }
}

fn print_json(value: &impl serde::Serialize) {
    println!(
        "{}",
        serde_json::to_string_pretty(value).expect("plain data serialises")
    );
}

fn list(f: &Flags) -> Result<u8, String> {
    let runner = Runner::detect();
    let caps = runner.registry.capabilities(f.mime.as_deref());
    if f.json {
        print_json(&caps);
    } else {
        for t in &caps.types {
            let targets: Vec<_> = t
                .operations
                .iter()
                .map(|o| o.short_label.as_str())
                .collect();
            println!("{:<30} {}", t.mime, targets.join(", "));
        }
    }
    Ok(0)
}

fn files(args: &[String]) -> Result<Vec<PathBuf>, String> {
    if args.is_empty() {
        return Err("no files given".into());
    }
    Ok(args
        .iter()
        .map(|s| pivot_core::uri::to_path(s).unwrap_or_else(|| PathBuf::from(s)))
        .collect())
}

fn ops(f: &Flags) -> Result<u8, String> {
    let paths = files(&f.rest)?;
    let runner = Runner::detect();
    let formats = match formats_of(&paths) {
        Ok(formats) => formats,
        Err(path) => {
            eprintln!("pivot: cannot work with {}", path.display());
            return Ok(3);
        }
    };
    let ops = [
        runner.registry.operations_for(&formats),
        runner.registry.tools_for(&formats),
    ]
    .concat();
    if f.json {
        print_json(&ops);
    } else {
        for op in &ops {
            println!("{:<28} {}", op.id.0, op.label);
            for line in option_lines(op) {
                println!("{:<28}   {line}", "");
            }
        }
    }
    Ok(0)
}

/// "--set level=light|balanced|strong (balanced)" for each option.
fn option_lines(op: &Operation) -> Vec<String> {
    op.options
        .iter()
        .map(|o| {
            let values = match &o.kind {
                OptionKind::Choice { choices } => choices
                    .iter()
                    .map(|c| c.value.as_str())
                    .collect::<Vec<_>>()
                    .join("|"),
                OptionKind::Number { min, max, unit, .. } => format!("{min}-{max}{unit}"),
                OptionKind::Toggle => "yes|no".into(),
                OptionKind::Fields => "JSON".into(),
                OptionKind::Area => "left,top,width,height".into(),
                OptionKind::Span => "start-end".into(),
                OptionKind::Times => "time,time,…".into(),
                OptionKind::Spans => "start-end,start-end,…".into(),
                OptionKind::Pages => "page[:turn],page[:turn],…".into(),
                OptionKind::Covers => "JSON".into(),
            };
            let default = match &o.default {
                OptionValue::Bool(b) => (if *b { "yes" } else { "no" }).to_string(),
                OptionValue::Number(n) => n.to_string(),
                OptionValue::Text(t) => t.clone(),
                OptionValue::Fields(_) => "none".into(),
                OptionValue::Area(a) if a.is_all() => "all".into(),
                OptionValue::Area(a) => format!("{},{},{},{}", a.x, a.y, a.w, a.h),
                OptionValue::Spans(s) if s.is_empty() => "none".into(),
                OptionValue::Spans(s) => s
                    .iter()
                    .map(|s| format!("{}-{}", s.start, s.end.unwrap_or(s.start)))
                    .collect::<Vec<_>>()
                    .join(","),
                OptionValue::Covers(c) if c.is_empty() => "none".into(),
                OptionValue::Covers(c) => serde_json::to_string(c).unwrap_or_default(),
                OptionValue::Pages(p) if p.is_empty() => "as is".into(),
                OptionValue::Pages(p) => p
                    .iter()
                    .map(|c| format!("{}:{}", c.page, c.rotate))
                    .collect::<Vec<_>>()
                    .join(","),
                OptionValue::Times(t) if t.is_empty() => "none".into(),
                OptionValue::Times(t) => t.iter().map(f64::to_string).collect::<Vec<_>>().join(","),
                OptionValue::Span(a) if a.is_all() => "all".into(),
                OptionValue::Span(a) => match a.end {
                    Some(end) => format!("{}-{end}", a.start),
                    None => format!("{}-", a.start),
                },
            };
            format!("--set {}={values} ({default})  {}", o.key, o.label)
        })
        .collect()
}

fn run_operation(f: &Flags) -> Result<u8, String> {
    let Some((op, inputs)) = f.rest.split_first() else {
        return Err("run needs an operation and files".into());
    };
    let operation = OperationId::parse(op).ok_or_else(|| format!("unknown operation {op}"))?;
    let inputs = files(inputs)?;
    let request = Request {
        operation,
        inputs,
        output_folder: f.to.clone(),
        replace_original: f.replace,
        options: f.options.clone(),
    };
    let cancel = Cancel::default();
    {
        let cancel = cancel.clone();
        // Ctrl+C stops the engine and removes the work folder.
        ctrlc::set_handler(move || cancel.cancel()).map_err(|e| e.to_string())?;
    }
    let runner = Runner::detect();
    let show = std::io::stderr().is_terminal() && !f.json;
    let result = runner.run(&request, &cancel, &mut |p, name| {
        if show {
            match p {
                Some(p) => eprint!("\r{:>3}%  {name:<60}", (p * 100.0).round() as u32),
                None => eprint!("\r ...  {name:<60}"),
            }
            let _ = std::io::stderr().flush();
        }
    });
    if show {
        eprintln!();
    }
    if f.json {
        print_json(&result);
    } else {
        for o in &result.outputs {
            let path = pivot_core::uri::to_path(&o.output).unwrap_or_default();
            println!("{}", path.display());
        }
        if let Some(e) = &result.error {
            eprintln!("pivot: {}", e.message);
        }
    }
    Ok(
        match (result.state, result.error.as_ref().map(|e| e.code)) {
            (State::Done, _) => 0,
            (State::Cancelled, _) => 130,
            (State::Failed, Some(ErrorCode::UnsupportedInput)) => 3,
            (State::Failed, Some(ErrorCode::EngineMissing)) => 4,
            (State::Failed, Some(ErrorCode::InvalidOptions)) => 2,
            (State::Failed, _) => 1,
        },
    )
}

fn metadata(f: &Flags) -> Result<u8, String> {
    let [file] = f.rest.as_slice() else {
        return Err("metadata needs one FILE".into());
    };
    match Runner::detect().read_metadata(std::path::Path::new(file)) {
        Ok(fields) if f.json => {
            print_json(&serde_json::json!({ "fields": fields }));
            Ok(0)
        }
        Ok(fields) => {
            let width = fields.iter().map(|x| x.key.len()).max().unwrap_or(0);
            for x in &fields {
                let mark = if x.editable {
                    ""
                } else if x.removable {
                    "  (remove only)"
                } else {
                    "  (read only)"
                };
                println!("{:<width$}  {}{mark}", x.key, x.value);
            }
            Ok(0)
        }
        Err(e) => {
            eprintln!("pivot: {}", e.message);
            Ok(match e.code {
                ErrorCode::UnsupportedInput => 3,
                ErrorCode::EngineMissing => 4,
                _ => 1,
            })
        }
    }
}

fn engines(f: &Flags) -> Result<u8, String> {
    let runner = Runner::detect();
    let list: Vec<_> = runner
        .registry
        .engines
        .iter()
        .map(|(_, info)| {
            serde_json::json!({
                "id": info.id,
                "program": info.program,
                "version": info.version,
                "features": info.features,
            })
        })
        .collect();
    if f.json {
        print_json(&serde_json::json!({ "sandbox": runner.sandbox.kind(), "engines": list }));
    } else {
        println!("sandbox: {}", runner.sandbox.kind());
        // Columns as wide as their longest entry; built-in engines have no
        // program, so their line ends after the version.
        let engines = &runner.registry.engines;
        let id_w = engines.iter().map(|(_, i)| i.id.len()).max().unwrap_or(0);
        let ver_w = engines
            .iter()
            .map(|(_, i)| i.version.len())
            .max()
            .unwrap_or(0);
        for (_, info) in engines {
            let line = format!(
                "{:<id_w$}  {:<ver_w$}  {}",
                info.id,
                info.version,
                info.program.display()
            );
            println!("{}", line.trim_end());
        }
    }
    Ok(0)
}
