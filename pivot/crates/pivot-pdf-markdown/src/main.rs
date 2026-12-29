// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! `pivot-pdf-markdown IN.pdf OUT.md`: a PDF's text as Markdown, with its
//! headings, lists, tables and links, by pdf_oxide. Pictures are left out.
//!
//! Pivot never reads a PDF itself: it runs this program inside its sandbox,
//! as it runs Poppler or Pandoc, so a broken or hostile PDF meets it there.
//! `--version` names it and pdf_oxide's version, for Pivot's probe.

use std::process::ExitCode;

/// The pdf_oxide version this is built with (kept with Cargo.toml).
const PDF_OXIDE: &str = "0.3.82";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("--version") {
        println!(
            "pivot-pdf-markdown {} (pdf_oxide {PDF_OXIDE})",
            env!("CARGO_PKG_VERSION")
        );
        return ExitCode::SUCCESS;
    }
    let [input, output] = args.as_slice() else {
        eprintln!("usage: pivot-pdf-markdown IN.pdf OUT.md");
        return ExitCode::from(2);
    };
    match convert(input).and_then(|md| std::fs::write(output, md).map_err(|e| e.to_string())) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("Could not read the PDF: {e}");
            ExitCode::FAILURE
        }
    }
}

fn convert(input: &str) -> Result<String, String> {
    let doc = pdf_oxide::PdfDocument::open(input).map_err(|e| e.to_string())?;
    let options = pdf_oxide::converters::ConversionOptions {
        detect_headings: true,
        extract_tables: true,
        include_images: false,
        // Page numbers and running headers are not the document's text.
        strip_running_headers_footers: true,
        ..Default::default()
    };
    let pages = doc.page_count().map_err(|e| e.to_string())?;
    // The same Markdown as one thread gives, on as many as there are cores.
    let md = doc
        .to_markdown_all_parallel(&options, 0)
        .map_err(|e| e.to_string())?;
    Ok(numbered_headings(&join_pages(&md, pages)))
}

/// What pdf_oxide puts between pages.
const PAGE_BREAK: &str = "\n---\n\n";

/// pdf_oxide parts pages with a rule; a document's pages are one text. A
/// paragraph broken by the page (no closing mark, the next page going on
/// in lower case) is one paragraph again. If the document itself has such
/// rules, which pages they part cannot be told, and the Markdown is kept.
fn join_pages(md: &str, pages: usize) -> String {
    if pages < 2 || md.matches(PAGE_BREAK).count() != pages - 1 {
        return md.to_string();
    }
    let mut out = String::with_capacity(md.len());
    for page in md.split(PAGE_BREAK) {
        let page = page.trim_matches('\n');
        if page.is_empty() {
            continue;
        }
        if !out.is_empty() {
            out.push_str(if continues(&out, page) { " " } else { "\n\n" });
        }
        out.push_str(page);
    }
    out.push('\n');
    out
}

/// Whether `next` goes on with the paragraph `before` ends with.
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

/// Papers and reports set their numbered sections ("3.2 Attention") in bold
/// at body size, which pdf_oxide keeps as bold text. A paragraph that is
/// only such a line becomes a heading, one level deeper for each part of
/// its number: "1 Introduction" `##`, "3.2 Attention" `###`.
fn numbered_headings(md: &str) -> String {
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
    fn pages_are_one_text_and_broken_paragraphs_join() {
        let md = "Page 1\n\n---\n\nPage 2\n---\n\nPage 3\n";
        assert_eq!(join_pages(md, 3), "Page 1\n\nPage 2\n\nPage 3\n");
        let md = "It ran over the\n---\n\nnext page.\n\n---\n\n## Results\n";
        assert_eq!(
            join_pages(md, 3),
            "It ran over the next page.\n\n## Results\n"
        );
        // A list or table at the break is not joined.
        let md = "- one\n---\n\nmore\n";
        assert_eq!(join_pages(md, 2), "- one\n\nmore\n");
    }

    #[test]
    fn a_rule_of_the_documents_own_keeps_the_markdown_as_it_is() {
        let md = "A\n---\n\nB\n---\n\nC\n";
        assert_eq!(join_pages(md, 2), md);
        assert_eq!(join_pages("Only\n", 1), "Only\n");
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
