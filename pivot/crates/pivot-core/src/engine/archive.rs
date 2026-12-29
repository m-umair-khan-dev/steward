// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! `bsdtar` (libarchive): repack an archive in another format. It unpacks
//! into a work folder, then packs that folder. bsdtar refuses absolute paths
//! and `..` when unpacking, and it runs in the sandbox anyway.

use std::collections::BTreeSet;
use std::ffi::OsString;

use super::{
    Engine, EngineInfo, Output, Paths, Plan, PlanError, Step, find_program, out, probe_output,
};
use crate::format::Format;
use crate::matrix;

pub struct Bsdtar;

const WORK: &str = "work";

impl Engine for Bsdtar {
    fn id(&self) -> &'static str {
        "bsdtar"
    }

    fn probe(&self) -> Option<EngineInfo> {
        let program = find_program("bsdtar")?;
        let text = probe_output(&program, &["--version"])?;
        let version = text.split_whitespace().nth(1)?.to_string();
        Some(EngineInfo {
            id: "bsdtar",
            program,
            version,
            features: BTreeSet::new(),
        })
    }

    fn conversions(&self, _info: &EngineInfo) -> Vec<(Format, Format)> {
        [Format::Zip, Format::Tar, Format::TarGz, Format::Rar]
            .into_iter()
            .flat_map(|from| matrix::targets(from).into_iter().map(move |to| (from, to)))
            .collect()
    }

    fn plan(
        &self,
        info: &EngineInfo,
        from: Format,
        to: Format,
        paths: &Paths,
    ) -> Result<Plan, PlanError> {
        if !self.conversions(info).contains(&(from, to)) {
            return Err(PlanError::Unsupported);
        }
        let name = format!("out.{}", to.ext());
        let work = paths.out_dir.join(WORK).into_os_string();
        let unpack = vec![
            OsString::from("-x"),
            OsString::from("-f"),
            paths.input.as_os_str().to_owned(),
            OsString::from("-C"),
            work.clone(),
        ];
        let mut pack: Vec<OsString> = vec![OsString::from("-c")];
        match to {
            Format::Zip => pack.extend(["--format", "zip"].map(OsString::from)),
            Format::Tar => pack.extend(["--format", "pax"].map(OsString::from)),
            Format::TarGz => pack.extend(["--format", "pax", "-z"].map(OsString::from)),
            _ => return Err(PlanError::Unsupported),
        }
        pack.extend([
            OsString::from("-f"),
            out(paths, &name),
            OsString::from("-C"),
            work,
        ]);
        // Entries named "a.txt", not "./a.txt", and no entry for the root.
        pack.extend(["-s", r",^\.$,,", "-s", r",^\./,,", "."].map(OsString::from));
        Ok(Plan {
            steps: vec![
                Step::MakeDir(WORK),
                Step::Run {
                    program: info.program.clone(),
                    args: unpack,
                },
                Step::Run {
                    program: info.program.clone(),
                    args: pack,
                },
            ],
            output: Output::File(name),
        })
    }
}
