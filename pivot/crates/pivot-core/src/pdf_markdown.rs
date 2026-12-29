// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! A PDF's text as Markdown, from what Poppler's `pdftohtml -xml` reports:
//! each run of text with its place and font size. A PDF keeps no
//! structure, so it is guessed the way a reader sees it:
//!
//! - the size most of the text is set in is the body; larger sizes are
//!   headings, the largest first;
//! - lines close together are one paragraph, a larger gap starts another;
//! - lines starting with a bullet or a number are list items;
//! - page numbers and lines repeated in the margins of most pages
//!   (running headers and footers) are left out;
//! - a word broken with a hyphen at a line's end is joined again, and a
//!   paragraph cut by a page break is joined across it.
//!
//! Bold and italic runs keep their emphasis.

use std::collections::BTreeMap;

/// One run of text as pdftohtml placed it.
#[derive(Debug, Clone)]
struct Run {
    top: f64,
    left: f64,
    width: f64,
    height: f64,
    size: f64,
    text: String,
}

#[derive(Debug, Default)]
struct Page {
    height: f64,
    runs: Vec<Run>,
}

/// A line of a page: runs at the same height, left to right.
#[derive(Debug, Clone)]
struct Line {
    top: f64,
    height: f64,
    size: f64,
    text: String,
}

/// Reads `pdftohtml -xml` output.
fn parse(xml: &str) -> Vec<Page> {
    let mut pages = Vec::new();
    let mut fonts: BTreeMap<String, f64> = BTreeMap::new();
    let mut page = Page::default();
    let mut open = false;
    // A text element may span lines when it holds markup.
    let mut rest = xml;
    while let Some(start) = rest.find('<') {
        rest = &rest[start..];
        if rest.starts_with("<page ") {
            if open {
                pages.push(std::mem::take(&mut page));
            }
            let end = rest.find('>').unwrap_or(rest.len());
            page.height = attr(&rest[..end], "height").unwrap_or(0.0);
            open = true;
            rest = &rest[end..];
        } else if rest.starts_with("<fontspec ") {
            let end = rest.find('>').unwrap_or(rest.len());
            let tag = &rest[..end];
            if let (Some(id), Some(size)) = (text_attr(tag, "id"), attr(tag, "size")) {
                fonts.insert(id.to_string(), size);
            }
            rest = &rest[end..];
        } else if rest.starts_with("<text ") {
            let end = rest.find('>').unwrap_or(rest.len());
            let tag = &rest[..end];
            let body_end = rest[end..]
                .find("</text>")
                .map(|i| end + i)
                .unwrap_or(rest.len());
            let body = &rest[(end + 1).min(body_end)..body_end];
            let size = text_attr(tag, "font")
                .and_then(|id| fonts.get(id).copied())
                .unwrap_or(0.0);
            let text = inline(body);
            let width = attr(tag, "width").unwrap_or(0.0);
            // pdftohtml gives turned text no width: a margin stamp, the
            // labels inside a figure. It is not the document's text flow.
            if !text.trim().is_empty() && width > 0.0 {
                page.runs.push(Run {
                    top: attr(tag, "top").unwrap_or(0.0),
                    left: attr(tag, "left").unwrap_or(0.0),
                    width,
                    height: attr(tag, "height").unwrap_or(0.0),
                    size,
                    text,
                });
            }
            rest = &rest[body_end..];
        } else {
            rest = &rest[1..];
        }
    }
    if open {
        pages.push(page);
    }
    pages
}

fn text_attr<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let key = format!(" {name}=\"");
    let start = tag.find(&key)? + key.len();
    let end = tag[start..].find('"')? + start;
    Some(&tag[start..end])
}

fn attr(tag: &str, name: &str) -> Option<f64> {
    text_attr(tag, name)?.parse().ok()
}

/// A text element's content as Markdown: bold and italic kept, links'
/// text kept, entities decoded, Markdown's own characters escaped.
fn inline(body: &str) -> String {
    let mut out = String::new();
    let mut rest = body;
    while !rest.is_empty() {
        if let Some(tag_end) = rest.strip_prefix('<').and_then(|r| r.find('>')) {
            let tag = &rest[1..=tag_end];
            match tag.trim_end_matches('/') {
                "b" | "/b" => out.push_str("**"),
                "i" | "/i" => out.push('*'),
                _ => {}
            }
            rest = &rest[tag_end + 2..];
            continue;
        }
        let next = rest.find('<').unwrap_or(rest.len());
        out.push_str(&escape(&decode(&rest[..next])));
        rest = &rest[next..];
    }
    // "**" pairs around nothing come from empty bold runs.
    out.replace("****", "")
}

fn decode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let Some(end) = rest.find(';').filter(|e| *e <= 10) else {
            out.push('&');
            rest = &rest[1..];
            continue;
        };
        let entity = &rest[1..end];
        let decoded = match entity {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            "nbsp" | "#160" => Some(' '),
            e if e.starts_with("#x") => u32::from_str_radix(&e[2..], 16)
                .ok()
                .and_then(char::from_u32),
            e if e.starts_with('#') => e[1..].parse().ok().and_then(char::from_u32),
            _ => None,
        };
        match decoded {
            Some(c) => {
                out.push(c);
                rest = &rest[end + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// Escapes what Markdown would read as markup inside running text.
fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if matches!(c, '\\' | '*' | '_' | '`' | '[' | ']' | '<' | '>' | '#') {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// Whether two runs share more than half the narrower one's width.
fn overlap_across(a: &Run, b: &Run) -> bool {
    let shared = (a.left + a.width).min(b.left + b.width) - a.left.max(b.left);
    shared > a.width.min(b.width) * 0.5
}

/// Runs at the same height joined into lines, top to bottom; each line's
/// runs left to right, a space where there is a gap between them.
fn lines(page: &Page) -> Vec<Line> {
    let mut runs = page.runs.clone();
    runs.sort_by(|a, b| a.top.total_cmp(&b.top));
    // Runs whose middles fall within a line's band belong to it: a bullet
    // or a different font may sit a little higher or lower.
    let mut groups: Vec<Vec<Run>> = Vec::new();
    for run in runs {
        let middle = run.top + run.height / 2.0;
        match groups.last_mut() {
            // Not a run drawn over another, though: two pieces of text in
            // the same place across are on different lines (a figure's
            // title behind a heading).
            Some(group)
                if group
                    .iter()
                    .any(|r| middle > r.top && middle < r.top + r.height)
                    && !group.iter().any(|r| overlap_across(r, &run)) =>
            {
                group.push(run)
            }
            _ => groups.push(vec![run]),
        }
    }
    groups
        .into_iter()
        .map(|mut group| {
            group.sort_by(|a, b| a.left.total_cmp(&b.left));
            let mut text = String::new();
            let mut right = f64::MIN;
            for run in &group {
                let gap = run.left - right;
                if !text.is_empty()
                    && gap > run.height * 0.1
                    && !text.ends_with(' ')
                    && !run.text.starts_with(' ')
                {
                    text.push(' ');
                }
                text.push_str(&run.text);
                right = right.max(run.left + run.width);
            }
            let first = &group[0];
            Line {
                top: group.iter().map(|r| r.top).fold(f64::MAX, f64::min),
                height: group.iter().map(|r| r.height).fold(0.0, f64::max),
                size: group.iter().map(|r| r.size).fold(first.size, f64::max),
                text: text.trim().to_string(),
            }
        })
        .collect()
}

/// A heading's text without emphasis that covers all of it: the size
/// already says it stands out.
fn plain_heading(text: &str) -> String {
    for mark in ["**", "*"] {
        if let Some(inner) = text.strip_prefix(mark).and_then(|t| t.strip_suffix(mark))
            && !inner.contains(mark)
            && !inner.is_empty()
        {
            return inner.to_string();
        }
    }
    text.to_string()
}

/// A line in a page's top or bottom tenth.
fn in_margin(line: &Line, height: f64) -> bool {
    height > 0.0 && (line.top < height * 0.1 || line.top + line.height > height * 0.9)
}

/// A line's text with its digits blanked, so "Page 3 of 9" on every page
/// counts as the same footer.
fn shape(text: &str) -> String {
    text.chars()
        .map(|c| if c.is_ascii_digit() { '#' } else { c })
        .collect()
}

#[derive(Debug, PartialEq)]
enum Block {
    Heading(usize, String),
    Item(String),
    Paragraph(String),
}

const BULLETS: [&str; 7] = ["•", "◦", "▪", "‣", "-", "–", "∙"];

/// The rest of the line after a bullet or "1." / "1)", if it is a list item.
fn list_item(text: &str) -> Option<&str> {
    for b in BULLETS {
        if let Some(rest) = text.strip_prefix(b)
            && rest.starts_with(' ')
        {
            return Some(rest.trim_start());
        }
    }
    let digits = text.chars().take_while(char::is_ascii_digit).count();
    if (1..=3).contains(&digits) {
        let rest = &text[digits..];
        if let Some(r) = rest.strip_prefix(". ").or_else(|| rest.strip_prefix(") ")) {
            return Some(r.trim_start());
        }
    }
    None
}

/// Adds `next` to a paragraph, joining a word broken at the line's end.
fn join(text: &mut String, next: &str) {
    let broken = text.ends_with('-') && !text.ends_with(" -");
    let first_word = next.split_whitespace().next().unwrap_or("");
    if broken && first_word.contains('-') {
        // "English-" + "to-German": a compound, so the hyphen stays and the
        // parts meet.
    } else if broken && next.starts_with(|c: char| c.is_lowercase()) {
        text.pop();
    } else if !text.is_empty() {
        text.push(' ');
    }
    text.push_str(next);
}

/// Markdown for the text of `pdftohtml -xml` output.
pub fn from_pdftohtml_xml(xml: &str) -> String {
    let pages = parse(xml);
    let per_page: Vec<(f64, Vec<Line>)> = pages.iter().map(|p| (p.height, lines(p))).collect();

    // Margin lines on at least half the pages (and at least two) repeat.
    let mut seen: BTreeMap<String, usize> = BTreeMap::new();
    for (height, ls) in &per_page {
        let mut here: Vec<String> = ls
            .iter()
            .filter(|l| in_margin(l, *height))
            .map(|l| shape(&l.text))
            .collect();
        here.sort();
        here.dedup();
        for s in here {
            *seen.entry(s).or_default() += 1;
        }
    }
    let pages_count = per_page.len();
    let repeated =
        |s: &str| pages_count >= 2 && seen.get(s).copied().unwrap_or(0) * 2 >= pages_count;

    let kept: Vec<Vec<Line>> = per_page
        .into_iter()
        .map(|(height, ls)| {
            ls.into_iter()
                .filter(|l| {
                    let margin = in_margin(l, height);
                    let number = l.text.chars().all(|c| c.is_ascii_digit() || c == ' ');
                    !(margin && (number || repeated(&shape(&l.text))))
                })
                .collect()
        })
        .collect();

    // The body size: most characters are set in it.
    let mut weight: BTreeMap<u64, usize> = BTreeMap::new();
    for l in kept.iter().flatten() {
        *weight.entry((l.size * 10.0) as u64).or_default() += l.text.chars().count();
    }
    let body = weight
        .iter()
        .max_by_key(|(_, n)| **n)
        .map(|(s, _)| *s as f64 / 10.0)
        .unwrap_or(0.0);
    // Larger sizes, largest first, are heading levels 1 to 3.
    let mut larger: Vec<u64> = weight
        .keys()
        .copied()
        .filter(|s| (*s as f64 / 10.0) >= body * 1.15)
        .collect();
    larger.sort_unstable_by(|a, b| b.cmp(a));
    let level = |size: f64| {
        larger
            .iter()
            .position(|s| *s == (size * 10.0) as u64)
            .map(|i| (i + 1).min(3))
    };

    let mut blocks: Vec<Block> = Vec::new();
    // The open paragraph or item, and the line it last took.
    let mut last: Option<Line> = None;
    for page in kept {
        for (i, line) in page.iter().enumerate() {
            if let Some(n) = level(line.size) {
                // A heading set on two lines is one heading.
                if let (Some(Block::Heading(m, text)), Some(prev)) = (blocks.last_mut(), &last)
                    && *m == n
                    && i > 0
                    && (prev.size - line.size).abs() < 0.5
                    && line.top - prev.top < line.height * 1.6
                {
                    text.push(' ');
                    text.push_str(&line.text);
                } else {
                    blocks.push(Block::Heading(n, line.text.clone()));
                }
                last = Some(line.clone());
                continue;
            }
            if let Some(item) = list_item(&line.text) {
                blocks.push(Block::Item(item.to_string()));
                last = Some(line.clone());
                continue;
            }
            // Close to the line before (or the first line of a page after a
            // sentence that did not end): the same paragraph or item.
            let continues = match (&last, blocks.last()) {
                (Some(prev), Some(Block::Paragraph(_) | Block::Item(_))) if i > 0 => {
                    line.top - prev.top < prev.height.max(line.height) * 1.7
                }
                (Some(_), Some(Block::Paragraph(text))) if i == 0 => {
                    !text.ends_with(['.', '!', '?', ':', '"', '”'])
                        && line.text.starts_with(|c: char| c.is_lowercase())
                }
                _ => false,
            };
            match blocks.last_mut() {
                Some(Block::Paragraph(text) | Block::Item(text)) if continues => {
                    join(text, &line.text)
                }
                _ => blocks.push(Block::Paragraph(line.text.clone())),
            }
            last = Some(line.clone());
        }
    }

    let mut out = String::new();
    let mut previous_item = false;
    for block in blocks {
        let item = matches!(block, Block::Item(_));
        if !out.is_empty() {
            out.push_str(if item && previous_item { "\n" } else { "\n\n" });
        }
        match block {
            Block::Heading(n, text) => {
                out.push_str(&"#".repeat(n));
                out.push(' ');
                out.push_str(&plain_heading(&text));
            }
            Block::Item(text) => {
                out.push_str("- ");
                out.push_str(&text);
            }
            Block::Paragraph(text) => out.push_str(&text),
        }
        previous_item = item;
    }
    if !out.is_empty() {
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(number: u32, fonts: &str, texts: &[(u32, u32, u32, &str)]) -> String {
        let mut s = format!(
            "<page number=\"{number}\" position=\"absolute\" top=\"0\" left=\"0\" height=\"1000\" width=\"700\">\n{fonts}"
        );
        for (top, height, font, text) in texts {
            s.push_str(&format!(
                "<text top=\"{top}\" left=\"80\" width=\"400\" height=\"{height}\" font=\"{font}\">{text}</text>\n"
            ));
        }
        s.push_str("</page>\n");
        s
    }

    const FONTS: &str = "<fontspec id=\"0\" size=\"24\" family=\"Sans\" color=\"#000\"/>\n\
        <fontspec id=\"1\" size=\"12\" family=\"Serif\" color=\"#000\"/>\n\
        <fontspec id=\"2\" size=\"16\" family=\"Sans\" color=\"#000\"/>\n\
        <fontspec id=\"3\" size=\"9\" family=\"Serif\" color=\"#000\"/>\n";

    #[test]
    fn headings_paragraphs_lists_and_no_page_furniture() {
        let xml = format!(
            "<pdf2xml>\n{}{}</pdf2xml>",
            page(
                1,
                FONTS,
                &[
                    (40, 12, 3, "Annual Report 2026"),
                    (120, 30, 0, "Our year"),
                    (170, 15, 1, "We grew in every region and opened two"),
                    (186, 15, 1, "new offices, in Lyon and in Porto."),
                    (230, 20, 2, "What we <b>made</b>"),
                    (260, 15, 1, "• Tents &amp; stoves"),
                    (276, 15, 1, "• Boots"),
                    (310, 15, 1, "Sales of boots rose by a quar-"),
                    (326, 15, 1, "ter over the year, and"),
                    (960, 12, 3, "1"),
                ]
            ),
            page(
                2,
                "",
                &[
                    (40, 12, 3, "Annual Report 2026"),
                    (100, 15, 1, "tents by a third."),
                    (960, 12, 3, "2"),
                ]
            ),
        );
        assert_eq!(
            from_pdftohtml_xml(&xml),
            "# Our year\n\n\
             We grew in every region and opened two new offices, in Lyon and in Porto.\n\n\
             ## What we **made**\n\n\
             - Tents & stoves\n\
             - Boots\n\n\
             Sales of boots rose by a quarter over the year, and tents by a third.\n"
        );
    }

    #[test]
    fn markdown_in_the_text_stays_text() {
        let xml = format!(
            "<pdf2xml>\n{}</pdf2xml>",
            page(
                1,
                FONTS,
                &[(100, 15, 1, "Use *stars* and #tags &lt;here&gt;")]
            )
        );
        assert_eq!(
            from_pdftohtml_xml(&xml),
            "Use \\*stars\\* and \\#tags \\<here\\>\n"
        );
    }

    #[test]
    fn a_bullet_set_a_little_lower_still_leads_its_line() {
        let xml = "<pdf2xml><page number=\"1\" height=\"1000\">\
            <fontspec id=\"1\" size=\"12\"/>\
            <text top=\"100\" left=\"100\" width=\"120\" height=\"15\" font=\"1\">Look in</text>\
            <text top=\"102\" left=\"80\" width=\"8\" height=\"15\" font=\"1\">•</text>\
            <text top=\"100\" left=\"226\" width=\"40\" height=\"15\" font=\"1\">/usr</text>\
            <text top=\"100\" left=\"266\" width=\"10\" height=\"15\" font=\"1\">.</text>\
            </page></pdf2xml>";
        assert_eq!(from_pdftohtml_xml(xml), "- Look in /usr.\n");
    }

    #[test]
    fn a_heading_in_bold_loses_the_stars() {
        assert_eq!(plain_heading("**Introduction**"), "Introduction");
        assert_eq!(plain_heading("**A** and **B**"), "**A** and **B**");
    }

    #[test]
    fn numbered_items_and_hyphenated_compounds() {
        assert_eq!(list_item("1. First"), Some("First"));
        assert_eq!(list_item("12) Twelfth"), Some("Twelfth"));
        assert_eq!(list_item("2026 was good"), None);
        let mut t = "a well-".to_string();
        join(&mut t, "Known name");
        assert_eq!(t, "a well- Known name", "only a lower-case word joins");
        let mut t = "the trans-".to_string();
        join(&mut t, "lation task");
        assert_eq!(t, "the translation task");
        let mut t = "the English-".to_string();
        join(&mut t, "to-German task");
        assert_eq!(
            t, "the English-to-German task",
            "a compound keeps its hyphen"
        );
    }

    #[test]
    fn text_drawn_over_text_is_not_one_line() {
        let xml = "<pdf2xml><page number=\"1\" height=\"1000\">\
            <fontspec id=\"1\" size=\"12\" family=\"Times\" color=\"#000000\"/>\
            <fontspec id=\"2\" size=\"16\" family=\"Times\" color=\"#000000\"/>\
            <text top=\"300\" left=\"100\" width=\"300\" height=\"15\" font=\"1\">Body text here.</text>\
            <text top=\"111\" left=\"162\" width=\"184\" height=\"16\" font=\"1\">Attention Visualizations</text>\
            <text top=\"91\" left=\"162\" width=\"214\" height=\"34\" font=\"2\">Input Layer</text>\
            </page></pdf2xml>";
        let md = from_pdftohtml_xml(xml);
        assert!(
            !md.contains("LayerAttention") && !md.contains("Layer Attention"),
            "{md}"
        );
        assert!(md.contains("Attention Visualizations"), "{md}");
    }

    #[test]
    fn turned_text_is_left_out() {
        let xml = "<pdf2xml><page number=\"1\" height=\"1000\">\
            <fontspec id=\"1\" size=\"12\" family=\"Times\" color=\"#000000\"/>\
            <fontspec id=\"9\" size=\"30\" family=\"Times\" color=\"#7f7f7f\"/>\
            <text top=\"300\" left=\"100\" width=\"300\" height=\"15\" font=\"1\">Body text here.</text>\
            <text top=\"290\" left=\"40\" width=\"0\" height=\"27\" font=\"9\">arXiv:1706.03762v7</text>\
            </page></pdf2xml>";
        let md = from_pdftohtml_xml(xml);
        assert_eq!(md.trim(), "Body text here.");
    }
}
