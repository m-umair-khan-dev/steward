// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The Markdown preview (P11-T18): comrak parses the document as GitHub
//! does (CommonMark and GitHub Flavored Markdown, plus alerts, footnotes,
//! math, front matter and emoji shortcodes), this module writes it as the
//! HTML subset Qt's rich text draws, in the window's colours, and ammonia
//! sanitizes the result, the HTML the document carries included.
//!
//! Nothing is fetched from the network: images load only from the
//! document's own folder (anything else shows its alt text), every address
//! is limited to a few schemes, and CSS that could load something is
//! dropped. Qt's rich text runs no scripts.

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use comrak::nodes::{AlertType, ListType, NodeValue, TableAlignment};
use comrak::{Anchorizer, Arena, Options, parse_document};
use serde_json::Value;

use super::highlight;
use super::local_image;

/// The window's colours, as "#rrggbb", and the widest an image may be.
#[derive(Debug, Clone)]
pub struct Palette {
    pub ink: String,
    pub muted: String,
    pub link: String,
    pub line: String,
    /// Code blocks, inline code and the table header.
    pub code: String,
    pub mark: String,
    /// Token colours, in [`highlight::ROLES`] order.
    pub roles: Vec<String>,
    /// (text, background) for note, tip, important, warning, caution.
    pub alerts: Vec<(String, String)>,
    pub max_image: u32,
}

impl Default for Palette {
    fn default() -> Self {
        let s = |v: &str| v.to_string();
        Palette {
            ink: s("#26191f"),
            muted: s("#57494f"),
            link: s("#77216f"),
            line: s("#e3dcd6"),
            code: s("#f2ede7"),
            mark: s("#fff2a8"),
            roles: [
                "#26191f", "#71656d", "#1d6b3a", "#a3312a", "#77216f", "#8a4a00", "#26191f",
            ]
            .map(s)
            .to_vec(),
            alerts: vec![
                (s("#1f5fa8"), s("#eef4fb")),
                (s("#1d6b3a"), s("#edf7f0")),
                (s("#6b3fa0"), s("#f4effa")),
                (s("#8a5a00"), s("#fdf6e7")),
                (s("#a3312a"), s("#fcefee")),
            ],
            max_image: 760,
        }
    }
}

impl Palette {
    /// From the page's JSON (`{ink, muted, …, roles: [], alerts: [[fg, bg]]}`);
    /// anything missing or not a colour keeps the default.
    pub fn from_json(value: &Value) -> Palette {
        let mut out = Palette::default();
        let colour = |v: &Value| -> Option<String> {
            let s = v.as_str()?;
            (s.len() == 7 && s.starts_with('#') && s[1..].chars().all(|c| c.is_ascii_hexdigit()))
                .then(|| s.to_string())
        };
        for (key, slot) in [
            ("ink", &mut out.ink),
            ("muted", &mut out.muted),
            ("link", &mut out.link),
            ("line", &mut out.line),
            ("code", &mut out.code),
            ("mark", &mut out.mark),
        ] {
            if let Some(c) = value.get(key).and_then(colour) {
                *slot = c;
            }
        }
        if let Some(roles) = value.get("roles").and_then(Value::as_array) {
            for (slot, v) in out.roles.iter_mut().zip(roles) {
                if let Some(c) = colour(v) {
                    *slot = c;
                }
            }
        }
        if let Some(alerts) = value.get("alerts").and_then(Value::as_array) {
            for (slot, v) in out.alerts.iter_mut().zip(alerts) {
                if let (Some(fg), Some(bg)) = (v.get(0).and_then(colour), v.get(1).and_then(colour))
                {
                    *slot = (fg, bg);
                }
            }
        }
        if let Some(w) = value.get("maxImage").and_then(Value::as_u64) {
            out.max_image = w.clamp(80, 4000) as u32;
        }
        out
    }
}

/// The words the preview shows, translated by the app.
#[derive(Debug, Clone)]
pub struct Labels {
    pub alerts: [String; 5],
    pub copy: String,
    pub footnotes: String,
    pub diagram: String,
    pub math: String,
}

impl Default for Labels {
    fn default() -> Self {
        Labels {
            alerts: ["Note", "Tip", "Important", "Warning", "Caution"].map(String::from),
            copy: "Copy".into(),
            footnotes: "Footnotes".into(),
            diagram: "Mermaid diagram".into(),
            math: "Math".into(),
        }
    }
}

/// A place a link can jump to: the anchor's name, and the text right after
/// it as the page will show it (the page finds that text to scroll there).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Anchor {
    pub name: String,
    pub needle: String,
}

#[derive(Debug, Clone, Default)]
pub struct Rendered {
    pub html: String,
    pub anchors: Vec<Anchor>,
    /// The text of each code block, for its Copy link (`copy:<index>`).
    pub codes: Vec<String>,
}

pub fn options() -> Options<'static> {
    let mut o = Options::default();
    let e = &mut o.extension;
    e.strikethrough = true;
    e.table = true;
    e.autolink = true;
    e.tasklist = true;
    e.footnotes = true;
    e.alerts = true;
    e.math_dollars = true;
    e.math_code = true;
    e.shortcodes = true;
    e.front_matter_delimiter = Some("---".into());
    o.render.r#unsafe = true; // raw HTML reaches ammonia, which decides
    o
}

const SYMBOLS: [&str; 5] = ["ℹ", "✓", "‼", "⚠", "✖"];

fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            _ => out.push(c),
        }
    }
    out
}

type Node<'a> = comrak::nodes::Node<'a>;

/// The text of a node as the page shows it (for anchors).
fn plain(node: Node<'_>) -> String {
    let mut out = String::new();
    for d in node.descendants() {
        match &d.data().value {
            NodeValue::Text(t) => out.push_str(t),
            NodeValue::Code(c) => {
                out.push('\u{a0}');
                out.push_str(&c.literal);
                out.push('\u{a0}');
            }
            NodeValue::SoftBreak | NodeValue::LineBreak => out.push(' '),
            NodeValue::ShortCode(s) => out.push_str(&s.emoji),
            NodeValue::Math(m) => out.push_str(&m.literal),
            _ => {}
        }
    }
    let out = out.split_whitespace().collect::<Vec<_>>().join(" ");
    out.chars().take(60).collect()
}

struct Writer<'p> {
    out: String,
    palette: &'p Palette,
    labels: &'p Labels,
    folder: PathBuf,
    anchorizer: Anchorizer,
    anchors: Vec<Anchor>,
    codes: Vec<String>,
    footnotes: HashMap<String, u32>,
    footnotes_open: bool,
    block_needle: String,
    tight: Vec<bool>,
    alignments: Vec<TableAlignment>,
    cell: usize,
    header_row: bool,
}

impl Writer<'_> {
    fn children<'a>(&mut self, node: Node<'a>) {
        for child in node.children() {
            self.node(child);
        }
    }

    fn boxed(&mut self, bar: &str, background: Option<&str>, inner: impl FnOnce(&mut Self)) {
        let bg = background
            .map(|b| format!(" bgcolor=\"{b}\""))
            .unwrap_or_default();
        let _ = write!(
            self.out,
            "<table width=\"100%\" cellspacing=\"0\" cellpadding=\"0\" style=\"margin-top:2px; margin-bottom:14px\">\
             <tr><td width=\"4\" bgcolor=\"{bar}\"></td><td{bg} style=\"padding:8px 14px\">"
        );
        inner(self);
        self.out.push_str("</td></tr></table>");
    }

    fn code_block(&mut self, info: &str, literal: &str) {
        let language = info.split_whitespace().next().unwrap_or("").to_string();
        let index = self.codes.len();
        self.codes.push(literal.trim_end_matches('\n').to_string());
        let label = match language.as_str() {
            "mermaid" => self.labels.diagram.clone(),
            "math" | "latex" | "tex" => self.labels.math.clone(),
            _ => language.clone(),
        };
        let p = self.palette;
        let _ = write!(
            self.out,
            "<table width=\"100%\" cellspacing=\"0\" cellpadding=\"0\" bgcolor=\"{code}\" style=\"margin-top:2px; margin-bottom:14px\">\
             <tr><td style=\"padding:6px 12px 0 12px\"><span style=\"color:{muted}; font-size:small\">{label}</span></td>\
             <td align=\"right\" style=\"padding:6px 12px 0 12px\"><a href=\"copy:{index}\" style=\"color:{link}; font-size:small; text-decoration:none\">{copy}</a></td></tr>\
             <tr><td colspan=\"2\" style=\"padding:4px 12px 10px 12px\"><pre style=\"margin:0; font-family:monospace\">",
            code = p.code,
            muted = p.muted,
            link = p.link,
            label = escape(&label),
            copy = escape(&self.labels.copy),
        );
        let code = literal.trim_end_matches('\n');
        for (role, text) in highlight::spans(code, &language) {
            let text = escape(&text);
            if role == 0 {
                self.out.push_str(&text);
            } else {
                let italic = if highlight::ROLES[role] == "comment" {
                    " font-style:italic;"
                } else {
                    ""
                };
                let bold = if highlight::ROLES[role] == "function" {
                    " font-weight:600;"
                } else {
                    ""
                };
                let _ = write!(
                    self.out,
                    "<span style=\"color:{};{italic}{bold}\">{text}</span>",
                    p.roles[role]
                );
            }
        }
        self.out.push_str("</pre></td></tr></table>");
    }

    fn image(&mut self, url: &str, alt: &str) {
        match local_image(url, &self.folder) {
            Some(src) => {
                let path = src.trim_start_matches("file://");
                let width = imagesize::size(path)
                    .ok()
                    .map(|s| s.width.min(self.palette.max_image as usize));
                let width = width.map(|w| format!(" width=\"{w}\"")).unwrap_or_default();
                let _ = write!(
                    self.out,
                    "<img src=\"{}\" alt=\"{}\"{width}>",
                    escape(&src),
                    escape(alt)
                );
            }
            None => {
                let shown = if alt.is_empty() { "image" } else { alt };
                let _ = write!(
                    self.out,
                    "<span style=\"color:{}\">[{}]</span>",
                    self.palette.muted,
                    escape(shown)
                );
            }
        }
    }

    fn front_matter(&mut self, raw: &str) {
        let body: Vec<&str> = raw.lines().filter(|l| l.trim() != "---").collect();
        let pairs: Vec<(&str, &str)> = body
            .iter()
            .filter(|l| !l.starts_with([' ', '\t', '-', '#']) && !l.trim().is_empty())
            .filter_map(|l| l.split_once(':'))
            .map(|(k, v)| (k.trim(), v.trim().trim_matches('"').trim_matches('\'')))
            .collect();
        let p = self.palette;
        let _ = write!(
            self.out,
            "<table cellspacing=\"0\" cellpadding=\"3\" bgcolor=\"{}\" style=\"margin-bottom:16px; padding:6px\">",
            p.code
        );
        if pairs.is_empty() {
            let _ = write!(
                self.out,
                "<tr><td><pre style=\"margin:0\">{}</pre></td></tr>",
                escape(&body.join("\n"))
            );
        }
        for (key, value) in pairs {
            let _ = write!(
                self.out,
                "<tr><td style=\"color:{}; padding-right:14px\">{}</td><td>{}</td></tr>",
                p.muted,
                escape(key),
                escape(value)
            );
        }
        self.out.push_str("</table>");
    }

    fn node<'a>(&mut self, node: Node<'a>) {
        let value = node.data().value.clone();
        let p = self.palette;
        match value {
            NodeValue::Document => self.children(node),
            NodeValue::FrontMatter(raw) => self.front_matter(&raw),
            NodeValue::Paragraph => {
                self.block_needle = plain(node);
                if self.tight.last().copied().unwrap_or(false) {
                    self.children(node);
                    let next_is_text = node
                        .next_sibling()
                        .is_some_and(|n| matches!(n.data().value, NodeValue::Paragraph));
                    if next_is_text {
                        self.out.push_str("<br>");
                    }
                } else {
                    self.out
                        .push_str("<p style=\"margin-top:0; margin-bottom:12px\">");
                    self.children(node);
                    self.out.push_str("</p>");
                }
            }
            NodeValue::Heading(h) => {
                let text = plain(node);
                let name = self.anchorizer.anchorize(&text);
                self.anchors.push(Anchor {
                    name: name.clone(),
                    needle: text.clone(),
                });
                self.block_needle = text;
                let (size, top) = match h.level {
                    1 => ("xx-large", 22),
                    2 => ("x-large", 20),
                    3 => ("large", 16),
                    _ => ("medium", 14),
                };
                let _ = write!(
                    self.out,
                    "<h{l} style=\"font-size:{size}; font-weight:600; margin-top:{top}px; margin-bottom:8px\"><a name=\"{n}\"></a>",
                    l = h.level,
                    n = escape(&name)
                );
                self.children(node);
                let _ = write!(self.out, "</h{}>", h.level);
                if h.level <= 2 {
                    let _ = write!(
                        self.out,
                        "<table width=\"100%\" cellspacing=\"0\" cellpadding=\"0\" style=\"margin-bottom:10px\"><tr><td height=\"1\" bgcolor=\"{}\"></td></tr></table>",
                        p.line
                    );
                }
            }
            NodeValue::ThematicBreak(_) => self.out.push_str("<hr>"),
            NodeValue::BlockQuote | NodeValue::MultilineBlockQuote(_) => {
                let (line, muted) = (p.line.clone(), p.muted.clone());
                self.boxed(&line, None, |w| {
                    let _ = write!(w.out, "<div style=\"color:{muted}\">");
                    w.children(node);
                    w.out.push_str("</div>");
                });
            }
            NodeValue::Alert(alert) => {
                let i = match alert.alert_type {
                    AlertType::Note => 0,
                    AlertType::Tip => 1,
                    AlertType::Important => 2,
                    AlertType::Warning => 3,
                    AlertType::Caution => 4,
                    _ => 0,
                };
                let (fg, bg) = p.alerts[i].clone();
                let title = alert
                    .title
                    .clone()
                    .unwrap_or_else(|| self.labels.alerts[i].clone());
                self.boxed(&fg.clone(), Some(&bg), |w| {
                    let _ = write!(
                        w.out,
                        "<p style=\"margin-top:0; margin-bottom:6px; color:{fg}; font-weight:600\">{} {}</p>",
                        SYMBOLS[i],
                        escape(&title)
                    );
                    w.children(node);
                });
            }
            NodeValue::List(list) => {
                let tag = if list.list_type == ListType::Ordered {
                    "ol"
                } else {
                    "ul"
                };
                let style = if list.is_task_list {
                    " style=\"list-style-type:none\""
                } else {
                    ""
                };
                let start = if list.list_type == ListType::Ordered && list.start != 1 {
                    format!(" start=\"{}\"", list.start)
                } else {
                    String::new()
                };
                let _ = write!(self.out, "<{tag}{start}{style}>");
                self.tight.push(list.tight);
                self.children(node);
                self.tight.pop();
                let _ = write!(self.out, "</{tag}>");
            }
            NodeValue::Item(_) => {
                self.out.push_str("<li>");
                self.children(node);
                self.out.push_str("</li>");
            }
            NodeValue::TaskItem(task) => {
                let done = task.symbol.is_some();
                let _ = write!(
                    self.out,
                    "<li><span style=\"color:{}\">{}</span>&nbsp;",
                    if done { &p.link } else { &p.muted },
                    if done { "☑" } else { "☐" }
                );
                self.children(node);
                self.out.push_str("</li>");
            }
            NodeValue::CodeBlock(block) => self.code_block(&block.info, &block.literal),
            NodeValue::MathBlock(block) => self.code_block("math", &block.literal),
            NodeValue::HtmlBlock(html) => self.out.push_str(&html.literal),
            NodeValue::HtmlInline(html) | NodeValue::Raw(html) => self.out.push_str(&html),
            NodeValue::Table(table) => {
                self.alignments = table.alignments.clone();
                let _ = write!(
                    self.out,
                    "<table cellspacing=\"0\" cellpadding=\"7\" border=\"1\" style=\"border-color:{}; border-collapse:collapse; margin-bottom:14px\">",
                    p.line
                );
                self.children(node);
                self.out.push_str("</table>");
            }
            NodeValue::TableRow(row) => {
                self.cell = 0;
                self.header_row = row.header;
                self.out.push_str("<tr>");
                self.children(node);
                self.out.push_str("</tr>");
            }
            NodeValue::TableCell => {
                let tag = if self.header_row { "th" } else { "td" };
                let align = match self.alignments.get(self.cell) {
                    Some(TableAlignment::Center) => " align=\"center\"",
                    Some(TableAlignment::Right) => " align=\"right\"",
                    _ => " align=\"left\"",
                };
                let bg = if self.header_row {
                    format!(" bgcolor=\"{}\"", p.code)
                } else {
                    String::new()
                };
                let _ = write!(self.out, "<{tag}{align}{bg}>");
                self.children(node);
                let _ = write!(self.out, "</{tag}>");
                self.cell += 1;
            }
            NodeValue::Text(text) => self.out.push_str(&escape(&text)),
            NodeValue::SoftBreak => self.out.push(' '),
            NodeValue::LineBreak => self.out.push_str("<br>"),
            NodeValue::Code(code) => {
                let _ = write!(
                    self.out,
                    "<code style=\"background-color:{}\">&nbsp;{}&nbsp;</code>",
                    p.code,
                    escape(&code.literal)
                );
            }
            NodeValue::Emph(_) => self.wrap("<i>", "</i>", node),
            NodeValue::Strong(_) => self.wrap("<b>", "</b>", node),
            NodeValue::Strikethrough(_) => self.wrap("<s>", "</s>", node),
            NodeValue::Underline => self.wrap("<u>", "</u>", node),
            NodeValue::Superscript => self.wrap("<sup>", "</sup>", node),
            NodeValue::Subscript => self.wrap("<sub>", "</sub>", node),
            NodeValue::Highlight => {
                let open = format!("<span style=\"background-color:{}\">", p.mark);
                self.wrap(&open, "</span>", node)
            }
            NodeValue::Link(link) => {
                let open = format!(
                    "<a href=\"{}\" style=\"color:{}\">",
                    escape(&link.url),
                    p.link
                );
                self.wrap(&open, "</a>", node);
            }
            NodeValue::Image(link) => {
                let alt = plain(node);
                self.image(&link.url, &alt);
            }
            NodeValue::ShortCode(code) => self.out.push_str(&escape(&code.emoji)),
            NodeValue::Math(math) => {
                if math.display_math {
                    let _ = write!(
                        self.out,
                        "<br><span style=\"font-family:serif; font-style:italic\">&nbsp;&nbsp;{}</span><br>",
                        escape(&math.literal)
                    );
                } else {
                    let _ = write!(
                        self.out,
                        "<span style=\"font-family:serif; font-style:italic\">{}</span>",
                        escape(&math.literal)
                    );
                }
            }
            NodeValue::FootnoteReference(r) => {
                let number = *self.footnotes.entry(r.name.clone()).or_insert(r.ix);
                let back = format!("fnref-{}", r.name);
                if !self.anchors.iter().any(|a| a.name == back) {
                    self.anchors.push(Anchor {
                        name: back.clone(),
                        needle: self.block_needle.clone(),
                    });
                }
                let _ = write!(
                    self.out,
                    "<a name=\"{b}\"></a><sup><a href=\"#fn-{n}\" style=\"color:{c}; text-decoration:none\">{number}</a></sup>",
                    b = escape(&back),
                    n = escape(&r.name),
                    c = p.link
                );
            }
            NodeValue::FootnoteDefinition(def) => {
                if !self.footnotes_open {
                    self.footnotes_open = true;
                    let _ = write!(
                        self.out,
                        "<hr><p style=\"color:{}; font-size:small; font-weight:600; margin-bottom:6px\">{}</p>",
                        p.muted,
                        escape(&self.labels.footnotes)
                    );
                }
                let number = self.footnotes.get(&def.name).copied().unwrap_or(0);
                let name = format!("fn-{}", def.name);
                let needle = plain(node);
                self.anchors.push(Anchor {
                    name: name.clone(),
                    needle: format!("{number} {needle}")
                        .trim()
                        .chars()
                        .take(60)
                        .collect(),
                });
                let _ = write!(
                    self.out,
                    "<table cellspacing=\"0\" cellpadding=\"0\" style=\"margin-bottom:6px; font-size:small\"><tr>\
                     <td valign=\"top\" style=\"padding-right:8px\"><a name=\"{a}\"></a>{number}</td><td>",
                    a = escape(&name)
                );
                self.tight.push(true);
                self.children(node);
                self.tight.pop();
                let _ = write!(
                    self.out,
                    " <a href=\"#fnref-{}\" style=\"color:{}; text-decoration:none\">↩</a></td></tr></table>",
                    escape(&def.name),
                    p.link
                );
            }
            // Anything else (description lists, wiki links, extensions not
            // switched on): its content, without decoration.
            _ => self.children(node),
        }
    }

    fn wrap<'a>(&mut self, open: &str, close: &str, node: Node<'a>) {
        self.out.push_str(open);
        self.children(node);
        self.out.push_str(close);
    }
}

/// Tags and attributes the preview keeps: what Qt's rich text draws, and
/// nothing that runs or fetches.
fn sanitizer(folder: PathBuf) -> ammonia::Builder<'static> {
    let mut b = ammonia::Builder::empty();
    b.add_tags([
        "a",
        "abbr",
        "b",
        "big",
        "blockquote",
        "br",
        "center",
        "cite",
        "code",
        "dd",
        "del",
        "details",
        "div",
        "dl",
        "dt",
        "em",
        "h1",
        "h2",
        "h3",
        "h4",
        "h5",
        "h6",
        "hr",
        "i",
        "img",
        "ins",
        "kbd",
        "li",
        "mark",
        "ol",
        "p",
        "pre",
        "q",
        "s",
        "samp",
        "small",
        "span",
        "strike",
        "strong",
        "sub",
        "summary",
        "sup",
        "table",
        "tbody",
        "td",
        "tfoot",
        "th",
        "thead",
        "tr",
        "tt",
        "u",
        "ul",
        "var",
    ]);
    b.clean_content_tags(HashSet::from(["script", "style"]));
    let mut attrs: HashMap<&str, HashSet<&str>> = HashMap::new();
    attrs.insert("a", HashSet::from(["href", "name", "title"]));
    attrs.insert("img", HashSet::from(["src", "alt", "width", "height"]));
    attrs.insert(
        "table",
        HashSet::from([
            "width",
            "cellspacing",
            "cellpadding",
            "border",
            "bgcolor",
            "align",
        ]),
    );
    for cell in ["td", "th"] {
        attrs.insert(
            cell,
            HashSet::from([
                "width", "height", "bgcolor", "colspan", "rowspan", "align", "valign",
            ]),
        );
    }
    attrs.insert("tr", HashSet::from(["bgcolor", "align", "valign"]));
    attrs.insert("ol", HashSet::from(["start", "type"]));
    for block in ["p", "div", "h1", "h2", "h3", "h4", "h5", "h6"] {
        attrs.insert(block, HashSet::from(["align"]));
    }
    b.tag_attributes(attrs);
    b.generic_attributes(HashSet::from(["style"]));
    b.filter_style_properties(HashSet::from([
        "color",
        "background-color",
        "font-family",
        "font-size",
        "font-style",
        "font-weight",
        "text-decoration",
        "text-align",
        "vertical-align",
        "white-space",
        "margin",
        "margin-top",
        "margin-bottom",
        "margin-left",
        "margin-right",
        "padding",
        "padding-top",
        "padding-bottom",
        "padding-left",
        "padding-right",
        "border-color",
        "border-collapse",
        "list-style-type",
    ]));
    b.url_schemes(HashSet::from(["http", "https", "mailto", "file", "copy"]));
    b.url_relative(ammonia::UrlRelative::PassThrough);
    b.link_rel(None);
    b.strip_comments(true);
    b.attribute_filter(move |element, attribute, value| {
        if element == "img" && attribute == "src" {
            return local_image(value, &folder).map(Into::into);
        }
        Some(value.into())
    });
    b
}

/// The document as the preview shows it.
pub fn render(text: &str, folder: &Path, palette: &Palette, labels: &Labels) -> Rendered {
    let arena = Arena::new();
    let root = parse_document(&arena, text, &options());
    let mut writer = Writer {
        out: String::with_capacity(text.len() * 2),
        palette,
        labels,
        folder: folder.to_path_buf(),
        anchorizer: Anchorizer::new(),
        anchors: Vec::new(),
        codes: Vec::new(),
        footnotes: HashMap::new(),
        footnotes_open: false,
        block_needle: String::new(),
        tight: Vec::new(),
        alignments: Vec::new(),
        cell: 0,
        header_row: false,
    };
    writer.node(root);
    let html = sanitizer(folder.to_path_buf())
        .clean(&writer.out)
        .to_string();
    Rendered {
        html,
        anchors: writer.anchors,
        codes: writer.codes,
    }
}
