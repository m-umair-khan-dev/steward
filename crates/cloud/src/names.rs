// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The rules OneDrive puts on names and paths (Microsoft's "Restrictions and
//! limitations in OneDrive and SharePoint"). A name that breaks one is held
//! back from sync, so Steward checks before copying into OneDrive and
//! suggests a name that works.

/// Characters OneDrive does not accept in a name.
pub const INVALID_CHARS: &[char] = &['"', '*', ':', '<', '>', '?', '/', '\\', '|'];

/// Names OneDrive reserves (compared without letter case).
const RESERVED: &[&str] = &[
    ".lock",
    "con",
    "prn",
    "aux",
    "nul",
    "com0",
    "com1",
    "com2",
    "com3",
    "com4",
    "com5",
    "com6",
    "com7",
    "com8",
    "com9",
    "lpt0",
    "lpt1",
    "lpt2",
    "lpt3",
    "lpt4",
    "lpt5",
    "lpt6",
    "lpt7",
    "lpt8",
    "lpt9",
    "desktop.ini",
];

/// Longest name, in characters.
pub const MAX_NAME: usize = 255;
/// Longest path inside OneDrive, in characters, including the name.
pub const MAX_PATH: usize = 400;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Problem {
    /// A character OneDrive refuses.
    InvalidChar(char),
    /// Starts or ends with a space.
    EdgeSpace,
    /// A name OneDrive reserves (`CON`, `desktop.ini`, …), or one starting
    /// with `~$` (Office's lock files).
    Reserved,
    /// Longer than [`MAX_NAME`].
    NameTooLong,
    /// The whole path is longer than [`MAX_PATH`].
    PathTooLong,
    /// Empty, `.` or `..`.
    Empty,
}

/// The first problem with one name, if any.
pub fn check_name(name: &str) -> Option<Problem> {
    if name.is_empty() || name == "." || name == ".." {
        return Some(Problem::Empty);
    }
    if let Some(c) = name.chars().find(|c| INVALID_CHARS.contains(c)) {
        return Some(Problem::InvalidChar(c));
    }
    if name.starts_with(' ') || name.ends_with(' ') {
        return Some(Problem::EdgeSpace);
    }
    let lower = name.to_lowercase();
    let stem = lower.split('.').next().unwrap_or("");
    if RESERVED.contains(&lower.as_str())
        || RESERVED.contains(&stem)
        || lower.starts_with("~$")
        || lower.contains("_vti_")
    {
        return Some(Problem::Reserved);
    }
    if name.chars().count() > MAX_NAME {
        return Some(Problem::NameTooLong);
    }
    None
}

/// The first problem with a path inside OneDrive (`Documents/a.txt`, no
/// leading slash), checking every part and the total length.
pub fn check_path(path: &str) -> Option<Problem> {
    if path.chars().count() > MAX_PATH {
        return Some(Problem::PathTooLong);
    }
    path.split('/')
        .filter(|part| !part.is_empty())
        .find_map(check_name)
}

/// A name OneDrive accepts, as close to `name` as possible: refused
/// characters become `_`, edge spaces are trimmed, reserved names get a
/// `_` in front, and long names are shortened keeping the extension.
pub fn suggest(name: &str) -> String {
    let mut out: String = name
        .chars()
        .map(|c| if INVALID_CHARS.contains(&c) { '_' } else { c })
        .collect::<String>()
        .trim()
        .to_string();
    if out.is_empty() || out == "." || out == ".." {
        out = "_".into();
    }
    out = out.replace("_vti_", "_vti-");
    if check_name(&out) == Some(Problem::Reserved) {
        out = format!("_{}", out.trim_start_matches("~$"));
    }
    if out.chars().count() > MAX_NAME {
        let ext = out
            .rfind('.')
            .filter(|&i| i > 0 && out.len() - i <= 16)
            .map(|i| out[i..].to_string())
            .unwrap_or_default();
        let keep = MAX_NAME - ext.chars().count();
        out = out.chars().take(keep).collect::<String>() + &ext;
    }
    out
}

/// Pairs of names in one folder that OneDrive would see as the same, because
/// it ignores letter case and Linux does not.
pub fn case_clashes<'a>(names: &[&'a str]) -> Vec<(&'a str, &'a str)> {
    let mut seen: std::collections::HashMap<String, &'a str> = std::collections::HashMap::new();
    let mut out = Vec::new();
    for &name in names {
        if let Some(first) = seen.get(&name.to_lowercase()) {
            out.push((*first, name));
        } else {
            seen.insert(name.to_lowercase(), name);
        }
    }
    out
}

/// Whether a file is one of Office's own formats, by its ending.
pub fn is_office(name: &str) -> bool {
    const OFFICE: &[&str] = &[
        "doc", "docm", "docx", "dotm", "dotx", "pot", "potm", "potx", "pps", "ppsm", "ppsx", "ppt",
        "pptm", "pptx", "vsdx", "xls", "xlsb", "xlsm", "xlsx", "xlt", "xltm", "xltx",
    ];
    let ext = name.rsplit_once('.').map(|(_, e)| e.to_lowercase());
    ext.is_some_and(|e| OFFICE.contains(&e.as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn good_names_pass() {
        for name in [
            "Report.pdf",
            "notes",
            ".bashrc",
            "a b c.txt",
            "año.md",
            "日本.txt",
        ] {
            assert_eq!(check_name(name), None, "{name}");
        }
    }

    #[test]
    fn refused_names_are_named() {
        assert_eq!(check_name("a:b"), Some(Problem::InvalidChar(':')));
        assert_eq!(check_name("what?"), Some(Problem::InvalidChar('?')));
        assert_eq!(check_name(" lead"), Some(Problem::EdgeSpace));
        assert_eq!(check_name("trail "), Some(Problem::EdgeSpace));
        assert_eq!(check_name("CON"), Some(Problem::Reserved));
        assert_eq!(check_name("con.txt"), Some(Problem::Reserved));
        assert_eq!(check_name("Desktop.ini"), Some(Problem::Reserved));
        assert_eq!(check_name("~$draft.docx"), Some(Problem::Reserved));
        assert_eq!(check_name("my_vti_cnf"), Some(Problem::Reserved));
        assert_eq!(check_name(&"x".repeat(256)), Some(Problem::NameTooLong));
        assert_eq!(check_name(".."), Some(Problem::Empty));
    }

    #[test]
    fn paths_check_every_part_and_the_length() {
        assert_eq!(check_path("Documents/Taxes/2026.pdf"), None);
        assert_eq!(
            check_path("Documents/a|b/c.txt"),
            Some(Problem::InvalidChar('|'))
        );
        let deep = format!("{}/x.txt", "folder/".repeat(60));
        assert_eq!(check_path(&deep), Some(Problem::PathTooLong));
    }

    #[test]
    fn suggestions_are_accepted() {
        for name in [
            "a:b?.txt",
            " spaced ",
            "CON",
            "~$lock.docx",
            "..",
            "x_vti_y",
            &"y".repeat(300),
        ] {
            let fixed = suggest(name);
            assert_eq!(check_name(&fixed), None, "{name} -> {fixed}");
        }
        assert_eq!(suggest("a:b?.txt"), "a_b_.txt");
        let long = format!("{}.pdf", "z".repeat(300));
        assert!(suggest(&long).ends_with(".pdf"), "the extension is kept");
    }

    #[test]
    fn names_differing_only_in_case_clash() {
        assert_eq!(
            case_clashes(&["Report.pdf", "notes", "report.PDF"]),
            vec![("Report.pdf", "report.PDF")]
        );
        assert!(case_clashes(&["a", "b"]).is_empty());
    }
}
