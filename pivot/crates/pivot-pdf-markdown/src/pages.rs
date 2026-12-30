// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! A document's pages as one text: pdf_oxide's page rules taken out, the
//! lines every page repeats at its top or bottom (running headers and
//! footers, page numbers) left out, and paragraphs a page break cut in two
//! joined again.

use std::collections::{HashMap, HashSet};

/// What pdf_oxide puts between pages.
const PAGE_BREAK: &str = "\n---\n\n";

/// How many lines at each end of a page can be a running header or footer.
const EDGE: usize = 6;

/// On how many pages a line must stand at an edge to be a running one, if
/// it has a number in it ("Chapter 3: sed scripts 5"), and on how many
/// numbers must go up with the pages to be page numbers. A line without a
/// number must stand on half the pages: a notice ("CAUTION") or a label
/// several pages begin with is the document's own text.
const RUNNING: usize = 3;

/// The longest line taken for a running header or footer.
const LONGEST: usize = 120;

/// The Markdown of each page, if the rules pdf_oxide parts them with can
/// be told apart: there is one fewer than there are pages. If the document
/// itself has such rules, which ones part pages cannot be told.
pub fn split(md: &str, pages: usize) -> Option<Vec<&str>> {
    (pages >= 2 && md.matches(PAGE_BREAK).count() == pages - 1)
        .then(|| md.split(PAGE_BREAK).collect())
}

/// The pages as one text, without the lines [`running`] finds and the
/// page numbers [`numbering`] finds.
pub fn join(pages: &[&str]) -> String {
    let lines: Vec<Vec<&str>> = pages.iter().map(|p| p.lines().collect()).collect();
    let edges = Edges {
        running: running(&lines),
        offsets: numbering(&lines),
    };
    let mut out = String::new();
    for (i, page) in lines.iter().enumerate() {
        let kept = edges.trim(page, i).join("\n");
        let kept = kept.trim_matches('\n');
        if kept.is_empty() {
            continue;
        }
        if !out.is_empty() {
            out.push_str(if continues(&out, kept) { " " } else { "\n\n" });
        }
        out.push_str(kept);
    }
    out.push('\n');
    out
}

/// A line as a running header or footer is recognised: without its
/// emphasis, list mark or heading mark, in lower case, numbers as `#`, so
/// "Chapter 3: sed scripts 5" and "… 6" are the same line. `None` for a
/// line that is never one: a table row, a long line, one word alone.
fn key(line: &str) -> Option<String> {
    let line = line.trim();
    if line.starts_with('|') || line.chars().count() > LONGEST {
        return None;
    }
    let line = line.trim_start_matches('#').trim_start();
    let line = line.strip_prefix("- ").unwrap_or(line);
    let mut key = String::with_capacity(line.len());
    let mut digits = false;
    for c in line.chars() {
        if matches!(c, '*' | '_' | '`') {
            continue;
        }
        if c.is_ascii_digit() {
            if !digits {
                key.push('#');
            }
            digits = true;
            continue;
        }
        digits = false;
        key.extend(c.to_lowercase());
    }
    let key = key.split_whitespace().collect::<Vec<_>>().join(" ");
    let words = key.split(' ').count();
    (!key.is_empty() && (words >= 2 || key.contains('#'))).then_some(key)
}

/// The first and last [`EDGE`] lines of a page that are not empty.
fn edge_lines<'a>(page: &[&'a str]) -> Vec<&'a str> {
    let filled: Vec<&str> = page
        .iter()
        .copied()
        .filter(|l| !l.trim().is_empty())
        .collect();
    let n = filled.len();
    if n <= 2 * EDGE {
        return filled;
    }
    [&filled[..EDGE], &filled[n - EDGE..]].concat()
}

/// The keys of lines that stand at an edge of enough pages (see
/// [`RUNNING`]).
fn running(pages: &[Vec<&str>]) -> HashSet<String> {
    let mut seen: HashMap<String, usize> = HashMap::new();
    for page in pages {
        let keys: HashSet<String> = edge_lines(page).iter().filter_map(|l| key(l)).collect();
        for k in keys {
            *seen.entry(k).or_default() += 1;
        }
    }
    let half = RUNNING.max(pages.len() / 2);
    seen.into_iter()
        .filter(|(k, n)| *n >= if k.contains('#') { RUNNING } else { half })
        .map(|(k, _)| k)
        .collect()
}

/// How a bare number at a page's edge is told from a page number: page
/// numbers go up with the pages, so the number less the page's place is
/// the same on many pages. These differences, each seen on at least
/// [`RUNNING`] pages.
fn numbering(pages: &[Vec<&str>]) -> HashSet<i64> {
    let mut seen: HashMap<i64, usize> = HashMap::new();
    for (i, page) in pages.iter().enumerate() {
        let offsets: HashSet<i64> = edge_lines(page)
            .iter()
            .filter_map(|l| match page_number(l) {
                Some(PageNumber::Bare(n)) => Some(n - i as i64),
                _ => None,
            })
            .collect();
        for o in offsets {
            *seen.entry(o).or_default() += 1;
        }
    }
    seen.into_iter()
        .filter(|(_, n)| *n >= RUNNING)
        .map(|(o, _)| o)
        .collect()
}

/// A line that is only a number, as page numbers are written.
#[derive(Debug, PartialEq)]
enum PageNumber {
    /// "12" or "**12**": a page number only if it goes up with the pages.
    Bare(i64),
    /// "Page 3", "3 of 8", "2/9", or front matter's "xiv": always one.
    Plain,
}

/// The page number a line is, if it is only that: "12", "xiv", "Page 3",
/// "3 of 8", "- 4 -", bold or not.
fn page_number(line: &str) -> Option<PageNumber> {
    let t: String = line
        .chars()
        .filter(|c| !matches!(c, '*' | '_' | '-' | '–'))
        .collect::<String>()
        .trim()
        .to_lowercase();
    let (t, named) = match t.strip_prefix("page ") {
        Some(rest) => (rest.trim(), true),
        None => (t.as_str(), false),
    };
    let digits = |s: &str| {
        let s = s.trim();
        (!s.is_empty() && s.len() <= 5 && s.bytes().all(|b| b.is_ascii_digit()))
            .then(|| s.parse::<i64>().ok())
            .flatten()
    };
    let roman = |s: &str| !s.is_empty() && s.len() <= 6 && s.chars().all(|c| "ivxlc".contains(c));
    if let Some((a, b)) = t.split_once(" of ").or_else(|| t.split_once('/')) {
        return (digits(a).is_some() && digits(b).is_some()).then_some(PageNumber::Plain);
    }
    match digits(t) {
        Some(_) if named => Some(PageNumber::Plain),
        Some(n) => Some(PageNumber::Bare(n)),
        None if roman(t) => Some(PageNumber::Plain),
        None => None,
    }
}

/// What a document repeats at its pages' edges.
struct Edges {
    running: HashSet<String>,
    offsets: HashSet<i64>,
}

impl Edges {
    /// Whether a line at the edge of page `i` (from 0) is not the text's.
    fn repeated(&self, line: &str, i: usize) -> bool {
        line.trim().is_empty()
            || match page_number(line) {
                Some(PageNumber::Plain) => true,
                Some(PageNumber::Bare(n)) => self.offsets.contains(&(n - i as i64)),
                None => key(line).is_some_and(|k| self.running.contains(&k)),
            }
    }

    /// Page `i` without what it repeats at its top and bottom: from each
    /// end, lines go while they are repeated, and the first that is not
    /// stays with all after it. A page that would lose all its text loses
    /// only the lines it shares word for word with half the pages (a title
    /// at every top): what is left is its own, even if it looks like a
    /// page number ("Page 1" alone) or a numbered line ("Section 3 …").
    fn trim<'a>(&self, page: &[&'a str], i: usize) -> Vec<&'a str> {
        let Some(start) = page.iter().position(|l| !self.repeated(l, i)) else {
            return page
                .iter()
                .copied()
                .filter(|l| !key(l).is_some_and(|k| !k.contains('#') && self.running.contains(&k)))
                .collect();
        };
        let end = page
            .iter()
            .rposition(|l| !self.repeated(l, i))
            .map_or(start, |e| e + 1);
        page[start..end.max(start)].to_vec()
    }
}

/// Whether `next` goes on with the paragraph `before` ends with: no closing
/// mark before the break, lower case after it, and both plain text.
fn continues(before: &str, next: &str) -> bool {
    let last = before.lines().last().unwrap_or("").trim_end();
    let first = next.lines().next().unwrap_or("");
    let prose = |l: &str| {
        let l = l.trim_start();
        !l.is_empty()
            && !l.starts_with(['#', '|', '>', '-', '*', '+', '`', '!', '['])
            && !l.starts_with(|c: char| c.is_ascii_digit())
    };
    prose(last)
        && prose(first)
        && !last.ends_with(['.', '!', '?', ':', ';', '"', '”', ')'])
        && first.starts_with(|c: char| c.is_lowercase())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one_text(md: &str, pages: usize) -> String {
        join(&split(md, pages).expect("pages told apart"))
    }

    #[test]
    fn pages_are_one_text_and_broken_paragraphs_join() {
        let md = "Alpha\n\n---\n\nBeta\n---\n\nGamma\n";
        assert_eq!(one_text(md, 3), "Alpha\n\nBeta\n\nGamma\n");
        let md = "It ran over the\n---\n\nnext page.\n\n---\n\n## Results\n";
        assert_eq!(
            one_text(md, 3),
            "It ran over the next page.\n\n## Results\n"
        );
        // A list or table at the break is not joined.
        assert_eq!(one_text("- one\n---\n\nmore\n", 2), "- one\n\nmore\n");
    }

    #[test]
    fn a_page_whose_only_text_looks_like_a_page_number_keeps_it() {
        let md = "Page 1\n\n---\n\nPage 2\n\n---\n\nPage 3\n";
        assert_eq!(one_text(md, 3), "Page 1\n\nPage 2\n\nPage 3\n");
    }

    #[test]
    fn a_rule_of_the_documents_own_leaves_the_pages_untold() {
        assert!(split("A\n---\n\nB\n---\n\nC\n", 2).is_none());
        assert!(split("Only\n", 1).is_none());
    }

    #[test]
    fn running_headers_footers_and_page_numbers_go() {
        let page = |n: usize, body: &str| {
            format!(
                "NIST SP 800-63B\nDIGITAL IDENTITY GUIDELINES\n{body}\n\
                 This publication is available free of charge\n- 63b\n{n}"
            )
        };
        let bodies = ["Purpose.", "Scope.", "Terms.", "Rules."];
        let md = (1..=4)
            .map(|n| page(n, bodies[n - 1]))
            .collect::<Vec<_>>()
            .join(PAGE_BREAK);
        assert_eq!(one_text(&md, 4), "Purpose.\n\nScope.\n\nTerms.\n\nRules.\n");
    }

    #[test]
    fn chapter_headers_with_their_numbers_are_one_running_line() {
        let bodies = ["Overview.", "Syntax.", "Commands.", "Options."];
        let md = (5..=8)
            .map(|n| format!("Chapter 3: sed scripts {n}\n{}", bodies[n - 5]))
            .collect::<Vec<_>>()
            .join(PAGE_BREAK);
        assert_eq!(
            one_text(&md, 4),
            "Overview.\n\nSyntax.\n\nCommands.\n\nOptions.\n"
        );
    }

    #[test]
    fn a_cover_table_rows_and_lines_seen_twice_stay() {
        let md = [
            "Publication 501 (2025) Catalog Number 15000U\nDepartment of the Treasury\nIntro.",
            "| Who | Must file |\n|---|---|\n| You | Yes |\nPublication 501 (2025)",
            "| Who | Must file |\n|---|---|\n| Them | No |\nPublication 501 (2025)",
            "| Who | Must file |\n|---|---|\n| All | Maybe |\nPublication 501 (2025)",
            "Summary here\nEnd.",
            "Summary here\nThe end.",
        ]
        .join(PAGE_BREAK);
        let text = one_text(&md, 6);
        assert!(
            text.starts_with("Publication 501 (2025) Catalog Number"),
            "{text}"
        );
        assert!(text.contains("Department of the Treasury"), "{text}");
        assert_eq!(text.matches("| Who | Must file |").count(), 3, "{text}");
        assert_eq!(text.matches("Summary here").count(), 2, "{text}");
        assert!(!text.contains("Publication 501 (2025)\n"), "{text}");
    }

    #[test]
    fn page_numbers_in_their_usual_forms() {
        for l in ["xiv", "Page 3", "3 of 8", "Page **3**", "2/9"] {
            assert_eq!(page_number(l), Some(PageNumber::Plain), "{l}");
        }
        assert_eq!(page_number("12"), Some(PageNumber::Bare(12)));
        assert_eq!(page_number("**4**"), Some(PageNumber::Bare(4)));
        assert_eq!(page_number("- 4 -"), Some(PageNumber::Bare(4)));
        for l in ["1040-X", "Table 2.", "Mix", "2024 report", "123456"] {
            assert_eq!(page_number(l), None, "{l}");
        }
    }

    #[test]
    fn bare_numbers_are_page_numbers_only_if_they_go_up_with_the_pages() {
        let bodies = [
            "Who must file.",
            "Forms you may need:\n2848",
            "Dependents.",
            "Tables.",
        ];
        let md = bodies
            .iter()
            .enumerate()
            .map(|(i, b)| format!("{b}\n**{}**", i + 1))
            .collect::<Vec<_>>()
            .join(PAGE_BREAK);
        let text = one_text(&md, 4);
        assert!(text.contains("2848"), "{text}");
        for n in 1..=4 {
            assert!(!text.contains(&format!("**{n}**")), "{text}");
        }
    }

    #[test]
    fn a_notice_on_some_pages_is_the_documents_own() {
        let page = |i: usize| {
            let notice = if i.is_multiple_of(3) {
                "! CAUTION\n"
            } else {
                ""
            };
            format!("Tax Guide For Students\n{notice}Section {i} body text here.")
        };
        let md = (0..9).map(page).collect::<Vec<_>>().join(PAGE_BREAK);
        let text = one_text(&md, 9);
        assert_eq!(text.matches("! CAUTION").count(), 3, "{text}");
        assert!(!text.contains("Tax Guide"), "{text}");
    }
}
