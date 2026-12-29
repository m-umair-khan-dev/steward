// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Headings pdf_oxide leaves as bold text.

/// Papers and reports set their numbered sections ("3.2 Attention") in bold
/// at body size, which pdf_oxide keeps as bold text. A paragraph that is
/// only such a line becomes a heading, one level deeper for each part of
/// its number: "1 Introduction" `##`, "3.2 Attention" `###`.
pub fn numbered_headings(md: &str) -> String {
    let lines: Vec<&str> = md.lines().collect();
    let blank = |i: Option<&&str>| i.is_none_or(|l| l.trim().is_empty());
    let mut out = String::with_capacity(md.len());
    for (i, line) in lines.iter().enumerate() {
        let alone = blank(i.checked_sub(1).and_then(|p| lines.get(p))) && blank(lines.get(i + 1));
        match section(line).filter(|_| alone) {
            Some((depth, text)) => {
                out.push_str(&"#".repeat((depth + 1).min(6)));
                out.push(' ');
                out.push_str(text);
            }
            None => out.push_str(line),
        }
        out.push('\n');
    }
    if !md.ends_with('\n') {
        out.pop();
    }
    out
}

/// `**3.2 Attention**` gives (2, "3.2 Attention"): a number of one to four
/// parts, a space, then words starting with a letter, all in one bold run
/// of at most 80 characters that does not end like a sentence.
fn section(line: &str) -> Option<(usize, &str)> {
    let text = line.trim().strip_prefix("**")?.strip_suffix("**")?;
    if text.contains("**") || text.chars().count() > 80 || text.ends_with(['.', ':', ',']) {
        return None;
    }
    let (number, words) = text.split_once(' ')?;
    let number = number.strip_suffix('.').unwrap_or(number);
    let parts: Vec<&str> = number.split('.').collect();
    let numeric = parts
        .iter()
        .all(|p| !p.is_empty() && p.len() <= 3 && p.bytes().all(|b| b.is_ascii_digit()));
    let lettered = words.trim_start().starts_with(|c: char| c.is_alphabetic());
    (numeric && parts.len() <= 4 && lettered).then_some((parts.len(), text))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bold_numbered_paragraphs_become_headings_by_depth() {
        let md = "## Title\n\n**1 Introduction**\n\nText.\n\n**3.2.1 Scaled Attention**\n\nMore.\n";
        assert_eq!(
            numbered_headings(md),
            "## Title\n\n## 1 Introduction\n\nText.\n\n#### 3.2.1 Scaled Attention\n\nMore.\n"
        );
    }

    #[test]
    fn numbers_names_and_sentences_stay_as_they_are() {
        for line in [
            "**28.4** **41.8**",
            "**3.3 · 1018** 2.3 · 1019",
            "**3.3 · 1018**",
            "**Ashish Vaswani**∗",
            "**1 We show that this works.**",
            "**2024 Annual report and accounts for the year ended 31 March 2024 in full detail here**",
        ] {
            assert_eq!(numbered_headings(line), line, "{line}");
        }
        // Inside a paragraph, not alone: left alone.
        let md = "Some text\n**1 Introduction**\n";
        assert_eq!(numbered_headings(md), md);
    }
}
