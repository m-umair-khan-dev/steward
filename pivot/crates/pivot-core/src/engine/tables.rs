// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! CSV and TSV, converted inside Pivot. CSV follows RFC 4180: quoted fields
//! may hold commas, quotes and line breaks. A file whose first line has
//! more semicolons than commas (as spreadsheets write in much of Europe) is
//! read with semicolons. TSV cannot hold a tab or a line break in a field,
//! so those become spaces.

use std::collections::BTreeSet;
use std::io;
use std::path::Path;

use super::{Engine, EngineInfo, Output, Paths, Plan, PlanError, Step};
use crate::format::Format;

pub struct Tables;

const MAX_BYTES: u64 = 256 * 1024 * 1024;

impl Engine for Tables {
    fn id(&self) -> &'static str {
        "tables"
    }

    fn probe(&self) -> Option<EngineInfo> {
        Some(EngineInfo {
            id: "tables",
            program: Default::default(),
            version: env!("CARGO_PKG_VERSION").to_string(),
            features: BTreeSet::new(),
        })
    }

    fn conversions(&self, _info: &EngineInfo) -> Vec<(Format, Format)> {
        vec![(Format::Csv, Format::Tsv), (Format::Tsv, Format::Csv)]
    }

    fn plan(
        &self,
        _info: &EngineInfo,
        from: Format,
        to: Format,
        _paths: &Paths,
    ) -> Result<Plan, PlanError> {
        let step: fn(&Path, &Path) -> io::Result<()> = match (from, to) {
            (Format::Csv, Format::Tsv) => {
                |i, o| convert(i, &o.join("out.tsv"), read_csv, write_tsv)
            }
            (Format::Tsv, Format::Csv) => {
                |i, o| convert(i, &o.join("out.csv"), read_tsv, write_csv)
            }
            _ => return Err(PlanError::Unsupported),
        };
        Ok(Plan {
            steps: vec![Step::Native(Box::new(step))],
            output: Output::File(format!("out.{}", to.ext())),
        })
    }
}

type Rows = Vec<Vec<String>>;

fn convert(
    input: &Path,
    output: &Path,
    read: fn(&str) -> Rows,
    write: fn(&Rows) -> String,
) -> io::Result<()> {
    if std::fs::metadata(input)?.len() > MAX_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "table too large",
        ));
    }
    let bytes = std::fs::read(input)?;
    let text = String::from_utf8_lossy(&bytes);
    let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
    std::fs::write(output, write(&read(text)))
}

/// The separator: a semicolon when the first line has more of them, outside
/// quotes, than commas.
fn separator(text: &str) -> char {
    let (mut commas, mut semis, mut quoted) = (0, 0, false);
    for c in text.chars() {
        match c {
            '"' => quoted = !quoted,
            ',' if !quoted => commas += 1,
            ';' if !quoted => semis += 1,
            '\n' if !quoted => break,
            _ => {}
        }
    }
    if semis > commas { ';' } else { ',' }
}

fn read_csv(text: &str) -> Rows {
    let sep = separator(text);
    let mut rows = Vec::new();
    let (mut row, mut field) = (Vec::new(), String::new());
    let (mut quoted, mut any) = (false, false);
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        any = true;
        if quoted {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    field.push('"');
                } else {
                    quoted = false;
                }
            } else {
                field.push(c);
            }
            continue;
        }
        match c {
            '"' if field.is_empty() => quoted = true,
            c if c == sep => row.push(std::mem::take(&mut field)),
            '\r' if chars.peek() == Some(&'\n') => {}
            '\n' => {
                row.push(std::mem::take(&mut field));
                rows.push(std::mem::take(&mut row));
                any = false;
            }
            c => field.push(c),
        }
    }
    if any {
        row.push(field);
        rows.push(row);
    }
    rows
}

fn read_tsv(text: &str) -> Rows {
    text.lines()
        .map(|l| l.split('\t').map(str::to_string).collect())
        .collect()
}

fn write_csv(rows: &Rows) -> String {
    let mut out = String::new();
    for row in rows {
        let fields: Vec<String> = row
            .iter()
            .map(|f| {
                if f.contains([',', '"', '\n', '\r']) || f.starts_with(' ') || f.ends_with(' ') {
                    format!("\"{}\"", f.replace('"', "\"\""))
                } else {
                    f.clone()
                }
            })
            .collect();
        out.push_str(&fields.join(","));
        out.push_str("\r\n");
    }
    out
}

fn write_tsv(rows: &Rows) -> String {
    let mut out = String::new();
    for row in rows {
        let fields: Vec<String> = row
            .iter()
            .map(|f| f.replace("\r\n", " ").replace(['\t', '\n', '\r'], " "))
            .collect();
        out.push_str(&fields.join("\t"));
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quoted_fields_hold_commas_quotes_and_line_breaks() {
        let rows = read_csv("name,note\r\n\"Smith, Jo\",\"said \"\"hi\"\"\nthen left\"\r\nAl,\r\n");
        assert_eq!(
            rows,
            [
                vec!["name", "note"],
                vec!["Smith, Jo", "said \"hi\"\nthen left"],
                vec!["Al", ""],
            ]
        );
        assert_eq!(
            write_tsv(&rows),
            "name\tnote\nSmith, Jo\tsaid \"hi\" then left\nAl\t\n"
        );
    }

    #[test]
    fn semicolons_when_the_header_uses_them() {
        assert_eq!(
            read_csv("a;b;c\n1,5;2;3\n"),
            [vec!["a", "b", "c"], vec!["1,5", "2", "3"]]
        );
    }

    #[test]
    fn tsv_to_csv_quotes_what_needs_it_and_back_again() {
        let rows = read_tsv("city\tpeople\nParis, FR\t2 102 650\nSay \"hi\"\t1\n");
        let csv = write_csv(&rows);
        assert_eq!(
            csv,
            "city,people\r\n\"Paris, FR\",2 102 650\r\n\"Say \"\"hi\"\"\",1\r\n"
        );
        assert_eq!(read_csv(&csv), rows);
    }
}
