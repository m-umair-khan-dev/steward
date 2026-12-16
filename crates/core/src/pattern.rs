// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Name patterns for "Select Matching…" (P11-T44): `*` stands for any run
//! of characters, `?` for one, and case does not matter. Several patterns
//! can be given, separated by commas ("*.jpg, *.png"). A pattern without a
//! wildcard matches names that contain it, so "report" finds
//! "Q3 report.pdf" as a person would expect.

/// The patterns in what was typed: trimmed, empty ones left out.
pub fn split(typed: &str) -> Vec<String> {
    typed
        .split(',')
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .map(str::to_string)
        .collect()
}

/// Whether `name` matches any of `patterns`.
pub fn matches_any(patterns: &[String], name: &str) -> bool {
    patterns.iter().any(|p| matches(p, name))
}

/// Whether `name` matches `pattern`.
pub fn matches(pattern: &str, name: &str) -> bool {
    let pattern: Vec<char> = pattern.to_lowercase().chars().collect();
    let name: Vec<char> = name.to_lowercase().chars().collect();
    if !pattern.iter().any(|c| *c == '*' || *c == '?') {
        let needle: String = pattern.iter().collect();
        let hay: String = name.iter().collect();
        return hay.contains(&needle);
    }
    glob(&pattern, &name)
}

/// `*` and `?` matching, without recursion (the classic two-pointer walk
/// that backtracks to the last `*`).
fn glob(pattern: &[char], name: &[char]) -> bool {
    let (mut p, mut n) = (0, 0);
    let mut star: Option<(usize, usize)> = None;
    while n < name.len() {
        if p < pattern.len() && (pattern[p] == '?' || pattern[p] == name[n]) {
            p += 1;
            n += 1;
        } else if p < pattern.len() && pattern[p] == '*' {
            star = Some((p, n));
            p += 1;
        } else if let Some((sp, sn)) = star {
            p = sp + 1;
            n = sn + 1;
            star = Some((sp, sn + 1));
        } else {
            return false;
        }
    }
    pattern[p..].iter().all(|c| *c == '*')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wildcards_match_whole_names() {
        assert!(matches("*.jpg", "beach.jpg"));
        assert!(matches("*.JPG", "Beach.jpg"));
        assert!(!matches("*.jpg", "beach.jpg.txt"));
        assert!(matches("img_??.png", "IMG_01.png"));
        assert!(!matches("img_??.png", "IMG_001.png"));
        assert!(matches("*", ""));
        assert!(matches("a*b*c", "aXXbYYc"));
        assert!(!matches("a*b*c", "aXXbYY"));
        assert!(matches("*report*", "Q3 Report final.pdf"));
    }

    #[test]
    fn plain_words_match_inside_names() {
        assert!(matches("report", "Q3 report.pdf"));
        assert!(matches("REPORT", "q3 report.pdf"));
        assert!(!matches("invoice", "Q3 report.pdf"));
    }

    #[test]
    fn several_patterns_split_on_commas() {
        let p = split(" *.jpg, *.png ,, ");
        assert_eq!(p, vec!["*.jpg", "*.png"]);
        assert!(matches_any(&p, "a.png"));
        assert!(!matches_any(&p, "a.gif"));
        assert!(split("  ").is_empty());
    }

    #[test]
    fn non_ascii_names_match_by_character() {
        assert!(matches("caf?.txt", "café.txt"));
        assert!(matches("*Ü*", "grüße"));
    }
}
