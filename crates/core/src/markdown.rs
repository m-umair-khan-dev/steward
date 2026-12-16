// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Markdown (P7-T07, P11-T18; DESIGN.md §4.2, §8.5): the outline of a
//! document, and the preview (`render`): GitHub-compatible parsing by comrak,
//! code colours by syntect, drawn by Qt's rich text. The preview has no
//! scripts (no web engine) and no network: images load only from the
//! document's folder, and ammonia sanitizes the HTML.

use std::path::Path;

mod highlight;
mod render;

pub use render::{Anchor, Labels, Palette, Rendered, render};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Heading {
    pub level: usize,
    pub text: String,
    /// 0-based line in the document.
    pub line: usize,
}

/// ATX headings ("# Title"), not counting lines inside code fences.
pub fn outline(text: &str) -> Vec<Heading> {
    let mut out = Vec::new();
    let mut fence: Option<&str> = None;
    for (line_no, line) in text.lines().enumerate() {
        let trimmed = line.trim_start();
        for marker in ["```", "~~~"] {
            if trimmed.starts_with(marker) {
                fence = match fence {
                    Some(open) if open == marker => None,
                    None => Some(marker),
                    other => other,
                };
            }
        }
        if fence.is_some() || trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            continue;
        }
        let level = trimmed.chars().take_while(|c| *c == '#').count();
        if (1..=6).contains(&level) && trimmed[level..].starts_with(' ') {
            let text = trimmed[level..]
                .trim()
                .trim_end_matches('#')
                .trim()
                .to_string();
            if !text.is_empty() {
                out.push(Heading {
                    level,
                    text,
                    line: line_no,
                });
            }
        }
    }
    out
}

/// True if an image address is a local file inside `folder` (relative, or
/// file:// under it). Everything else (http, https, data, other folders)
/// is not loaded.
fn local_image(address: &str, folder: &Path) -> Option<String> {
    let address = address.trim().trim_start_matches('<').trim_end_matches('>');
    if address.contains("://") && !address.starts_with("file://") {
        return None;
    }
    if address.starts_with("data:") || address.starts_with("//") {
        return None;
    }
    let path = address.strip_prefix("file://").unwrap_or(address);
    let full = if Path::new(path).is_absolute() {
        Path::new(path).to_path_buf()
    } else {
        folder.join(path)
    };
    // Only inside the document's folder; ".." may not climb out.
    let full = full.canonicalize().ok()?;
    let folder = folder.canonicalize().ok()?;
    full.starts_with(&folder)
        .then(|| format!("file://{}", full.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outline_skips_code() {
        let text =
            "# Title\n\nText\n\n## Part one ##\n```\n# not a heading\n```\n### Deep\n#nospace\n";
        let o = outline(text);
        assert_eq!(
            o.iter()
                .map(|h| (h.level, h.text.as_str(), h.line))
                .collect::<Vec<_>>(),
            [(1, "Title", 0), (2, "Part one", 4), (3, "Deep", 8)]
        );
    }

    fn folder(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("steward-md-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn html(text: &str, dir: &Path) -> String {
        render(text, dir, &Palette::default(), &Labels::default()).html
    }

    #[test]
    fn remote_images_are_removed_and_local_ones_kept() {
        let dir = folder("img");
        std::fs::write(dir.join("pic.png"), b"x").unwrap();
        let text = "A ![logo](https://example.invalid/logo.png) and ![](pic.png \"t\") and ![up](../etc/passwd)\n\n<img src=\"http://x.invalid/a.png\"> <IMG src='pic.png'>\n\n![a][r1] ![b][]\n\n[r1]: https://one.invalid/a.png\n[b]: pic.png\n";
        let out = html(text, &dir);
        assert!(!out.contains(".invalid"), "{out}");
        assert!(
            out.contains("[logo]") && out.contains("[up]") && out.contains("[a]"),
            "{out}"
        );
        let local = format!(
            "file://{}",
            dir.join("pic.png").canonicalize().unwrap().display()
        );
        assert_eq!(out.matches(&local).count(), 3, "{out}");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn github_markdown_renders() {
        let dir = folder("gfm");
        let text = "---\ntitle: Notes\ndate: 2026-12-04\n---\n\n# Intro\n\n> [!WARNING]\n> Back up first.\n\n| a | b |\n|:-|-:|\n| 1 | 2 |\n\n- [x] done\n- [ ] todo\n\nA note[^n] and ~~old~~ :rocket: and $x^2$.\n\n```rust\nfn main() {}\n```\n\n[^n]: The footnote.\n";
        let r = render(text, &dir, &Palette::default(), &Labels::default());
        let out = &r.html;
        for want in [
            "Notes",
            "2026-12-04",
            "Warning",
            "Back up first",
            "<th",
            "align=\"right\"",
            "☑",
            "☐",
            "<s>old</s>",
            "🚀",
            "x^2",
            "copy:0",
            "fn-n",
            "The footnote",
            "Footnotes",
        ] {
            assert!(out.contains(want), "{want} missing in {out}");
        }
        assert!(
            !out.contains("title: Notes"),
            "front matter is a table, not text"
        );
        assert_eq!(r.codes, ["fn main() {}"]);
        let names: Vec<&str> = r.anchors.iter().map(|a| a.name.as_str()).collect();
        assert_eq!(names, ["intro", "fnref-n", "fn-n"]);
        assert_eq!(r.anchors[0].needle, "Intro");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn html_is_sanitized() {
        let dir = folder("html");
        let text = "<script>alert(1)</script>\n\n<a href=\"javascript:alert(1)\">x</a> <span style=\"color:red; background-image:url(http://e.invalid/)\">y</span> <kbd>Ctrl</kbd>\n\n<iframe src=\"https://e.invalid\"></iframe>\n";
        let out = html(text, &dir);
        assert!(
            !out.contains("script") && !out.contains("alert") && !out.contains("javascript"),
            "{out}"
        );
        assert!(
            !out.contains("e.invalid") && !out.contains("iframe"),
            "{out}"
        );
        assert!(
            out.contains("<kbd>Ctrl</kbd>") && out.contains("color:red"),
            "{out}"
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn heading_anchors_match_github() {
        let dir = folder("anchor");
        let r = render(
            "# Hello, World!\n\n## Hello, World!\n\n## `code` here\n",
            &dir,
            &Palette::default(),
            &Labels::default(),
        );
        let names: Vec<&str> = r.anchors.iter().map(|a| a.name.as_str()).collect();
        assert_eq!(names, ["hello-world", "hello-world-1", "code-here"]);
        let _ = std::fs::remove_dir_all(dir);
    }
}
