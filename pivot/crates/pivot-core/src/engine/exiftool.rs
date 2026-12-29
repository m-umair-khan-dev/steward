// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! ExifTool: reads and writes the details stored inside pictures and videos
//! (camera, location, title, dates). It converts nothing; the Metadata tool
//! plans its runs, and [`crate::job::Runner::read_metadata`] reads with it.

use std::collections::BTreeSet;

use serde::Serialize;

use super::{Engine, EngineInfo, Plan, PlanError, find_program, probe_output};
use crate::format::Format;

pub struct Exiftool;

impl Engine for Exiftool {
    fn id(&self) -> &'static str {
        "exiftool"
    }

    fn probe(&self) -> Option<EngineInfo> {
        let program = find_program("exiftool")?;
        let version = probe_output(&program, &["-ver"])?.trim().to_string();
        // "13.25": anything else is not ExifTool.
        if version.is_empty() || !version.chars().all(|c| c.is_ascii_digit() || c == '.') {
            return None;
        }
        Some(EngineInfo {
            id: "exiftool",
            program,
            version,
            features: BTreeSet::new(),
        })
    }

    fn conversions(&self, _info: &EngineInfo) -> Vec<(Format, Format)> {
        Vec::new()
    }

    fn plan(
        &self,
        _info: &EngineInfo,
        _from: Format,
        _to: Format,
        _paths: &super::Paths,
    ) -> Result<Plan, PlanError> {
        Err(PlanError::Unsupported)
    }
}

/// One detail stored in a file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Field {
    /// `Group:Name`, as the Metadata tool's `fields` option takes it.
    pub key: String,
    pub group: String,
    pub name: String,
    pub value: String,
    /// Its text can be changed.
    pub editable: bool,
    /// It can be removed.
    pub removable: bool,
}

/// Groups that are not details stored inside the file: the file on disk,
/// ExifTool itself, and values ExifTool works out from others (Composite:
/// a second GPSLatitude, ImageSize). They are not shown.
const NOT_IN_THE_FILE: [&str; 3] = ["ExifTool", "System", "Composite"];

/// Groups ExifTool writes. Others (File, Composite, QuickTime's track
/// details, maker notes) are shown as they are.
fn writable_group(group: &str) -> bool {
    matches!(
        group,
        "IFD0"
            | "IFD1"
            | "ExifIFD"
            | "GPS"
            | "InteropIFD"
            | "IPTC"
            | "ItemList"
            | "UserData"
            | "Keys"
    ) || group.starts_with("XMP")
}

/// Fields that describe how the picture is stored: changing them would
/// break it, so they are shown but not offered for editing or removal.
fn structural(name: &str) -> bool {
    matches!(
        name,
        "ImageWidth"
            | "ImageHeight"
            | "BitsPerSample"
            | "Compression"
            | "PhotometricInterpretation"
            | "StripOffsets"
            | "RowsPerStrip"
            | "StripByteCounts"
            | "PlanarConfiguration"
            | "SamplesPerPixel"
            | "ThumbnailOffset"
            | "ThumbnailLength"
            | "TileWidth"
            | "TileLength"
            | "TileOffsets"
            | "TileByteCounts"
    )
}

/// Longest value shown; longer text is cut with an ellipsis.
const LONGEST_SHOWN: usize = 2000;

/// The fields in `exiftool -json -G1` output, grouped by group.
pub fn parse_fields(json: &str) -> Result<Vec<Field>, String> {
    let list: Vec<serde_json::Map<String, serde_json::Value>> = serde_json::from_str(json)
        .map_err(|e| format!("ExifTool's answer was not readable: {e}"))?;
    let Some(object) = list.into_iter().next() else {
        return Ok(Vec::new());
    };
    let mut fields: Vec<Field> = object
        .into_iter()
        .filter_map(|(key, value)| {
            let (group, name) = key.split_once(':')?;
            if NOT_IN_THE_FILE.contains(&group) {
                return None;
            }
            let (text, plain) = match value {
                serde_json::Value::String(s) => {
                    let binary = s.starts_with("(Binary data ");
                    (s, !binary)
                }
                serde_json::Value::Number(n) => (n.to_string(), true),
                serde_json::Value::Bool(b) => (b.to_string(), true),
                serde_json::Value::Array(items) => (
                    items
                        .iter()
                        .map(|i| match i {
                            serde_json::Value::String(s) => s.clone(),
                            other => other.to_string(),
                        })
                        .collect::<Vec<_>>()
                        .join(", "),
                    false,
                ),
                other => (other.to_string(), false),
            };
            let text = if text.chars().count() > LONGEST_SHOWN {
                let cut: String = text.chars().take(LONGEST_SHOWN).collect();
                format!("{cut}…")
            } else {
                text
            };
            let removable = writable_group(group) && !structural(name);
            Some(Field {
                key: key.clone(),
                group: group.to_string(),
                name: name.to_string(),
                editable: removable && plain && text.chars().count() < LONGEST_SHOWN,
                removable,
                value: text,
            })
        })
        .collect();
    // Groups that can be changed first, then the file's own facts; by name
    // within each group.
    fields.sort_by(|a, b| {
        (!writable_group(&a.group), &a.group, &a.name).cmp(&(
            !writable_group(&b.group),
            &b.group,
            &b.name,
        ))
    });
    Ok(fields)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"[{
        "SourceFile": "/in/input.jpg",
        "ExifTool:ExifToolVersion": 13.25,
        "System:FileName": "input.jpg",
        "File:FileType": "JPEG",
        "IFD0:Make": "Example Camera",
        "IFD0:ImageWidth": 4000,
        "ExifIFD:ISO": 200,
        "GPS:GPSLatitude": "51 deg 30' 0.00\" N",
        "XMP-dc:Subject": ["sea", "trip"],
        "IFD1:ThumbnailImage": "(Binary data 5120 bytes, use -b option to extract)",
        "Composite:ImageSize": "4000x3000"
    }]"#;

    #[test]
    fn fields_are_grouped_and_marked() {
        let fields = parse_fields(SAMPLE).unwrap();
        let keys: Vec<_> = fields.iter().map(|f| f.key.as_str()).collect();
        assert_eq!(
            keys,
            [
                "ExifIFD:ISO",
                "GPS:GPSLatitude",
                "IFD0:ImageWidth",
                "IFD0:Make",
                "IFD1:ThumbnailImage",
                "XMP-dc:Subject",
                "File:FileType"
            ],
            "no ExifTool, System, Composite or SourceFile; changeable groups first"
        );
        let by = |k: &str| fields.iter().find(|f| f.key == k).unwrap();
        assert!(by("IFD0:Make").editable && by("IFD0:Make").removable);
        assert_eq!(by("ExifIFD:ISO").value, "200");
        assert!(
            !by("File:FileType").removable,
            "the file's type is not stored detail"
        );
        assert!(!by("IFD0:ImageWidth").removable, "structural");
        let thumb = by("IFD1:ThumbnailImage");
        assert!(thumb.removable && !thumb.editable, "binary: remove only");
        let subject = by("XMP-dc:Subject");
        assert_eq!(subject.value, "sea, trip");
        assert!(
            subject.removable && !subject.editable,
            "a list: remove only"
        );
    }

    #[test]
    fn nothing_or_garbage() {
        assert_eq!(parse_fields("[]").unwrap(), Vec::new());
        assert!(parse_fields("Error: File not found").is_err());
    }
}
