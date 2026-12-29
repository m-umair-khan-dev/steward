// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Edit Metadata: change or remove the details stored inside a picture or
//! video, or remove them all. ExifTool writes a new copy; the original is
//! kept. Removing everything keeps the orientation and colour profile, so a
//! photo is not turned on its side and its colours do not shift.
//!
//! PDF is not offered yet: ExifTool's PDF edits append an update, and the
//! old details stay recoverable until the file is rewritten (P6, with qpdf).

use std::ffi::OsString;

use super::{OptionSpec, OptionValue, Options, Tool};
use crate::engine::{EngineInfo, Output, Paths, Plan, PlanError, Step};
use crate::format::Format;

pub struct Metadata;

/// Formats ExifTool writes. MP3, FLAC, OGG, WAV, MKV and WebM it only reads.
const WRITABLE: [Format; 10] = [
    Format::Jpeg,
    Format::Png,
    Format::Webp,
    Format::Heic,
    Format::Avif,
    Format::Tiff,
    Format::Gif,
    Format::Mp4,
    Format::Mov,
    Format::M4a,
];

impl Tool for Metadata {
    fn name(&self) -> &'static str {
        "metadata"
    }
    fn label(&self) -> String {
        "Edit Metadata".into()
    }
    fn short_label(&self) -> String {
        "Save".into()
    }
    fn description(&self) -> String {
        "Shows the details stored inside a file, such as camera, location and title. \
         Change or remove them in a copy. The original is kept."
            .into()
    }
    fn icon(&self) -> &'static str {
        "tag"
    }
    fn order(&self) -> i32 {
        1
    }
    fn suffix(&self) -> &'static str {
        "edited"
    }
    fn suffix_for(&self, options: &Options) -> &'static str {
        if remove_all(options) {
            "no metadata"
        } else {
            self.suffix()
        }
    }

    fn engines(&self, from: Format) -> &'static [&'static str] {
        if WRITABLE.contains(&from) {
            &["exiftool"]
        } else {
            &[]
        }
    }

    fn supports(&self, from: Format, info: &EngineInfo) -> bool {
        info.id == "exiftool" && WRITABLE.contains(&from)
    }

    fn options(&self, _formats: &[Format]) -> Vec<OptionSpec> {
        vec![
            OptionSpec::fields("fields", "Changes"),
            OptionSpec::toggle("remove_all", "Remove all details", false),
        ]
    }

    fn check(&self, options: &Options) -> Result<(), String> {
        if remove_all(options) || !fields(options).is_empty() {
            Ok(())
        } else {
            Err("Nothing to change: give fields or remove_all".into())
        }
    }

    fn plan(
        &self,
        from: Format,
        info: &EngineInfo,
        options: &Options,
        _facts: &super::Facts,
        paths: &Paths,
    ) -> Result<Plan, PlanError> {
        if !self.supports(from, info) {
            return Err(PlanError::Unsupported);
        }
        let name = format!("out.{}", from.ext());
        let mut args: Vec<OsString> = ["-m", "-api", "LargeFileSupport=1", "-o"]
            .map(OsString::from)
            .to_vec();
        args.push(paths.out_dir.join(&name).into_os_string());
        if remove_all(options) {
            args.extend(
                [
                    "-all=",
                    "-tagsFromFile",
                    "@",
                    "-ColorSpaceTags",
                    "-Orientation",
                ]
                .map(OsString::from),
            );
        }
        for (key, value) in fields(options) {
            // Names were checked by `is_field_name`; the text goes in the
            // same argument, so it is never read as an option.
            let mut arg = OsString::from(format!("-{key}="));
            if let Some(text) = value {
                arg.push(text);
            }
            args.push(arg);
        }
        args.push(paths.input.as_os_str().to_owned());
        Ok(Plan {
            steps: vec![Step::Run {
                program: info.program.clone(),
                args,
            }],
            output: Output::File(name),
        })
    }
}

fn remove_all(options: &Options) -> bool {
    options
        .get("remove_all")
        .and_then(OptionValue::as_bool)
        .unwrap_or(false)
}

fn fields(options: &Options) -> super::Fields {
    options
        .get("fields")
        .and_then(OptionValue::as_fields)
        .cloned()
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;
    use crate::tool::resolve;

    fn info() -> EngineInfo {
        EngineInfo {
            id: "exiftool",
            program: "/usr/bin/exiftool".into(),
            version: "13.25".into(),
            features: Default::default(),
        }
    }

    fn args(from: Format, given: Options) -> Vec<String> {
        let options = resolve(&Metadata.options(&[from]), &given).unwrap();
        let plan = Metadata
            .plan(
                from,
                &info(),
                &options,
                &Default::default(),
                &Paths {
                    input: Path::new("/in/input.x"),
                    out_dir: Path::new("/out"),
                },
            )
            .unwrap();
        let Step::Run { args, .. } = &plan.steps[0] else {
            panic!("a command")
        };
        args.iter()
            .map(|a| a.to_string_lossy().into_owned())
            .collect()
    }

    fn with_fields(json: &str) -> Options {
        [("fields".to_string(), OptionValue::Text(json.into()))].into()
    }

    #[test]
    fn edits_and_removals_become_assignments_in_a_copy() {
        let a = args(
            Format::Jpeg,
            with_fields(r#"{"XMP-dc:Title": "Trip -all= to sea", "GPS:GPSLatitude": null}"#),
        );
        assert_eq!(
            &a[..5],
            ["-m", "-api", "LargeFileSupport=1", "-o", "/out/out.jpg"]
        );
        assert!(
            a.contains(&"-XMP-dc:Title=Trip -all= to sea".to_string()),
            "{a:?}"
        );
        assert!(a.contains(&"-GPS:GPSLatitude=".to_string()));
        assert!(
            !a.contains(&"-all=".to_string()),
            "a value is never an option"
        );
        assert_eq!(a.last().unwrap(), "/in/input.x");
    }

    #[test]
    fn remove_all_keeps_orientation_and_colours() {
        let a = args(
            Format::Heic,
            [("remove_all".to_string(), OptionValue::Bool(true))].into(),
        );
        let i = a.iter().position(|x| x == "-all=").unwrap();
        assert_eq!(
            &a[i..i + 5],
            [
                "-all=",
                "-tagsFromFile",
                "@",
                "-ColorSpaceTags",
                "-Orientation"
            ]
        );
        let options = resolve(
            &Metadata.options(&[Format::Heic]),
            &[("remove_all".to_string(), OptionValue::Bool(true))].into(),
        )
        .unwrap();
        assert_eq!(Metadata.suffix_for(&options), "no metadata");
        assert_eq!(Metadata.suffix_for(&Options::new()), "edited");
    }

    #[test]
    fn names_that_are_not_fields_are_refused() {
        let specs = Metadata.options(&[Format::Jpeg]);
        for bad in [
            r#"{"-execute": "x"}"#,
            r#"{"Title": "x"}"#,
            r#"{"XMP-dc:Title=x": "y"}"#,
            r#"{"XMP dc:Title": "x"}"#,
            r#"{"GPS:-all": null}"#,
        ] {
            assert!(resolve(&specs, &with_fields(bad)).is_err(), "{bad}");
        }
        assert!(resolve(&specs, &with_fields("not json")).is_err());
    }

    #[test]
    fn nothing_to_change_is_refused() {
        let options = resolve(&Metadata.options(&[Format::Jpeg]), &Options::new()).unwrap();
        assert!(Metadata.check(&options).is_err());
    }

    #[test]
    fn only_formats_exiftool_writes() {
        assert!(Metadata.supports(Format::Mp4, &info()));
        for f in [
            Format::Mp3,
            Format::Mkv,
            Format::Webm,
            Format::Pdf,
            Format::Flac,
        ] {
            assert!(!Metadata.supports(f, &info()), "{f:?}");
            assert!(Metadata.engines(f).is_empty());
        }
    }
}
