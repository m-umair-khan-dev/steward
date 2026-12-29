// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tools: operations that change a file without converting it, such as
//! Compress. Each tool names the engines that can do it for a format, the
//! options it reads with their defaults, and plans the commands. Options are
//! checked here, so the command line, D-Bus and the windows behave the same.
//!
//! Tool ids are `tool:<name>` and sit beside conversions in the registry and
//! the capabilities document. A tool's result keeps the input's name with a
//! word added: `photo (compressed).jpg`.

pub mod archive_pdf;
pub mod bleep;
pub mod channels;
pub mod collage;
pub mod compress;
pub mod create_pdf;
pub mod crop;
pub mod join;
pub mod merge_pdfs;
pub mod metadata;
pub mod mute;
pub mod normalize;
pub mod ocr;
pub mod organize_pdf;
pub mod redact;
pub mod resize;
pub mod snapshots;
pub mod speed;
pub mod split;
pub mod split_pdf;
pub mod trim;
pub mod visualizer;

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::engine::{EngineInfo, Paths, Plan, PlanError};
use crate::format::Format;

/// An option value as it arrives: from JSON, a D-Bus variant or `--set`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum OptionValue {
    Bool(bool),
    Number(f64),
    Text(String),
    // Lists come before the structs: serde reads a struct from a list
    // too, so `[0, 1]` would otherwise become a Span.
    /// Moments, in seconds from the start.
    Times(Vec<f64>),
    /// Boxes to cover, each maybe for a stretch of time. Before Spans: a
    /// cover with a time also has a `start`, and would read as a Span.
    Covers(Vec<Cover>),
    /// Stretches of time, each with an end.
    Spans(Vec<Span>),
    /// Pages of a document in a new order, each maybe turned.
    Pages(Vec<PageChoice>),
    /// A part of the picture, as fractions of its width and height.
    Area(Area),
    /// A stretch of time in seconds.
    Span(Span),
    /// Named fields to change (`Some`) or remove (`None`).
    Fields(Fields),
}

/// A stretch of a video or recording, in seconds from its start; no end is
/// "to the end".
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Span {
    pub start: f64,
    #[serde(default)]
    pub end: Option<f64>,
}

/// A box to cover (Redact), as fractions like [`Area`]; on a video, from
/// `start` to `end` seconds (no start: from the beginning; no end: to the
/// end).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Cover {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end: Option<f64>,
    /// On a PDF: the page, from 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<u32>,
}

impl Cover {
    pub fn area(&self) -> Area {
        Area {
            x: self.x,
            y: self.y,
            w: self.w,
            h: self.h,
        }
    }

    fn fits(&self) -> bool {
        let time = |t: Option<f64>| t.is_none_or(|t| t.is_finite() && t >= 0.0);
        self.area().fits()
            && time(self.start)
            && time(self.end)
            && match (self.start, self.end) {
                (Some(a), Some(b)) => b > a,
                _ => true,
            }
            && self.page.is_none_or(|p| p >= 1)
    }
}

/// Most boxes one request may cover.
const MOST_COVERS: usize = 500;

/// One page of a document as it will be: which page (from 1), and how far
/// it is turned clockwise (0, 90, 180 or 270).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PageChoice {
    pub page: u32,
    #[serde(default)]
    pub rotate: u32,
}

/// Most pages one request may name.
const MOST_PAGES: usize = 10_000;

/// `3, 1:90, 2` → page 3, page 1 turned a quarter, page 2; or JSON.
fn pages_from_text(text: &str) -> Option<Vec<PageChoice>> {
    if let Ok(pages) = serde_json::from_str(text) {
        return Some(pages);
    }
    text.split(',')
        .filter(|p| !p.trim().is_empty())
        .map(|p| {
            let (page, rotate) = p.split_once(':').unwrap_or((p, "0"));
            Some(PageChoice {
                page: page.trim().parse().ok()?,
                rotate: rotate.trim().parse().ok()?,
            })
        })
        .collect()
}

/// Most moments one request may name.
const MOST_TIMES: usize = 100;

/// `1.5, 3, 0:10` → seconds.
fn times_from_text(text: &str) -> Option<Vec<f64>> {
    if let Ok(times) = serde_json::from_str(text) {
        return Some(times);
    }
    text.split(',')
        .filter(|p| !p.trim().is_empty())
        .map(clock)
        .collect()
}

/// Longest time a span may name: a day.
const LONGEST_SPAN: f64 = 86_400.0;

impl Span {
    /// All of it.
    pub const ALL: Span = Span {
        start: 0.0,
        end: None,
    };

    fn fits(&self) -> bool {
        self.start.is_finite()
            && self.start >= 0.0
            && self.start < LONGEST_SPAN
            && self
                .end
                .is_none_or(|e| e.is_finite() && e > self.start && e <= LONGEST_SPAN)
    }

    pub fn is_all(&self) -> bool {
        self.start < 0.001 && self.end.is_none()
    }

    /// `start-end` as typed after `--set span=`: seconds or clock times
    /// (`1:05.5`), the end left out for "to the end"; or JSON.
    fn from_text(text: &str) -> Option<Span> {
        if let Ok(span) = serde_json::from_str(text) {
            return Some(span);
        }
        let (a, b) = text.split_once('-')?;
        let start = if a.trim().is_empty() { 0.0 } else { clock(a)? };
        let end = if b.trim().is_empty() {
            None
        } else {
            Some(clock(b)?)
        };
        Some(Span { start, end })
    }
}

/// `75`, `1:15`, `0:01:15.5` → seconds.
pub fn clock(text: &str) -> Option<f64> {
    let mut seconds = 0.0;
    let parts: Vec<&str> = text.trim().split(':').collect();
    if parts.len() > 3 {
        return None;
    }
    for (i, part) in parts.iter().enumerate() {
        let n: f64 = part.trim().parse().ok()?;
        if !n.is_finite() || n < 0.0 || (i > 0 && n >= 60.0) {
            return None;
        }
        seconds = seconds * 60.0 + n;
    }
    Some(seconds)
}

/// A box on a picture: left, top, width and height, each a fraction of the
/// picture's width or height, so it fits any size of the same picture.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Area {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Area {
    /// The whole picture.
    pub const ALL: Area = Area {
        x: 0.0,
        y: 0.0,
        w: 1.0,
        h: 1.0,
    };

    /// Inside the picture and not empty.
    fn fits(&self) -> bool {
        const SLACK: f64 = 1e-6;
        [self.x, self.y, self.w, self.h]
            .iter()
            .all(|v| v.is_finite())
            && self.x >= 0.0
            && self.y >= 0.0
            && self.w > 0.0
            && self.h > 0.0
            && self.x + self.w <= 1.0 + SLACK
            && self.y + self.h <= 1.0 + SLACK
    }

    /// Whether it covers the picture, give or take a pixel in a thousand.
    pub fn is_all(&self) -> bool {
        const PIXEL: f64 = 1e-3;
        self.x < PIXEL && self.y < PIXEL && self.w > 1.0 - PIXEL && self.h > 1.0 - PIXEL
    }

    /// From `x,y,w,h` as typed after `--set area=`, or JSON.
    fn from_text(text: &str) -> Option<Area> {
        if let Ok(area) = serde_json::from_str(text) {
            return Some(area);
        }
        let n: Vec<f64> = text
            .split(',')
            .map(|p| p.trim().parse().ok())
            .collect::<Option<_>>()?;
        match n[..] {
            [x, y, w, h] => Some(Area { x, y, w, h }),
            _ => None,
        }
    }
}

/// `"Group:Name"` → new text, or `None` to remove the field.
pub type Fields = BTreeMap<String, Option<String>>;

/// Most fields one request may change.
const MOST_FIELDS: usize = 500;
/// Longest text one field may be given.
const LONGEST_FIELD: usize = 64 * 1024;

impl OptionValue {
    pub fn as_text(&self) -> Option<&str> {
        match self {
            OptionValue::Text(t) => Some(t),
            _ => None,
        }
    }
    pub fn as_bool(&self) -> Option<bool> {
        match self {
            OptionValue::Bool(b) => Some(*b),
            _ => None,
        }
    }
    pub fn as_number(&self) -> Option<f64> {
        match self {
            OptionValue::Number(n) => Some(*n),
            _ => None,
        }
    }
    pub fn as_area(&self) -> Option<Area> {
        match self {
            OptionValue::Area(a) => Some(*a),
            _ => None,
        }
    }
    pub fn as_span(&self) -> Option<Span> {
        match self {
            OptionValue::Span(a) => Some(*a),
            _ => None,
        }
    }
    pub fn as_times(&self) -> Option<&[f64]> {
        match self {
            OptionValue::Times(t) => Some(t),
            _ => None,
        }
    }
    pub fn as_spans(&self) -> Option<&[Span]> {
        match self {
            OptionValue::Spans(s) => Some(s),
            _ => None,
        }
    }
    pub fn as_covers(&self) -> Option<&[Cover]> {
        match self {
            OptionValue::Covers(c) => Some(c),
            _ => None,
        }
    }
    pub fn as_pages(&self) -> Option<&[PageChoice]> {
        match self {
            OptionValue::Pages(p) => Some(p),
            _ => None,
        }
    }
    pub fn as_fields(&self) -> Option<&Fields> {
        match self {
            OptionValue::Fields(f) => Some(f),
            _ => None,
        }
    }

    /// What a person typed after `--set key=`: yes/no words stay text until
    /// [`resolve`] knows the option wants a toggle.
    pub fn parse(text: &str) -> Self {
        match text.parse::<f64>() {
            Ok(n) if n.is_finite() => OptionValue::Number(n),
            _ => OptionValue::Text(text.to_string()),
        }
    }

    /// The text as fields: a JSON object of text or null.
    fn fields_from_text(text: &str) -> Option<Fields> {
        serde_json::from_str(text).ok()
    }
}

/// Options by key.
pub type Options = BTreeMap<String, OptionValue>;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Choice {
    pub value: String,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum OptionKind {
    /// One of several named values.
    Choice { choices: Vec<Choice> },
    /// A number in a range. `unit` is for showing ("%", "px", "s").
    Number {
        min: f64,
        max: f64,
        step: f64,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        unit: String,
    },
    /// On or off.
    Toggle,
    /// Named fields to change or remove; the default is none.
    Fields,
    /// A part of the picture; the default is all of it.
    Area,
    /// A stretch of time; the default is all of it.
    Span,
    /// Moments in time; the default is none.
    Times,
    /// Stretches of time, each with an end; the default is none.
    Spans,
    /// A document's pages in order, each maybe turned; the default (none)
    /// leaves the document as it is.
    Pages,
    /// Boxes to cover on a picture or video, each maybe with a time; the
    /// default is none.
    Covers,
}

/// One option a tool reads, as windows and the command line show it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OptionSpec {
    pub key: String,
    pub label: String,
    #[serde(flatten)]
    pub kind: OptionKind,
    pub default: OptionValue,
    /// Shown only while another option has one of these values; hidden,
    /// it still has its default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub when: Option<When>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct When {
    pub key: String,
    pub values: Vec<String>,
}

impl OptionSpec {
    pub fn choice(key: &str, label: &str, choices: &[(&str, &str)], default: &str) -> Self {
        OptionSpec {
            key: key.into(),
            label: label.into(),
            kind: OptionKind::Choice {
                choices: choices
                    .iter()
                    .map(|(value, label)| Choice {
                        value: (*value).into(),
                        label: (*label).into(),
                    })
                    .collect(),
            },
            default: OptionValue::Text(default.into()),
            when: None,
        }
    }

    pub fn toggle(key: &str, label: &str, default: bool) -> Self {
        OptionSpec {
            key: key.into(),
            label: label.into(),
            kind: OptionKind::Toggle,
            default: OptionValue::Bool(default),
            when: None,
        }
    }

    pub fn fields(key: &str, label: &str) -> Self {
        OptionSpec {
            key: key.into(),
            label: label.into(),
            kind: OptionKind::Fields,
            default: OptionValue::Fields(Fields::new()),
            when: None,
        }
    }

    pub fn area(key: &str, label: &str) -> Self {
        OptionSpec {
            key: key.into(),
            label: label.into(),
            kind: OptionKind::Area,
            default: OptionValue::Area(Area::ALL),
            when: None,
        }
    }

    pub fn span(key: &str, label: &str) -> Self {
        OptionSpec {
            key: key.into(),
            label: label.into(),
            kind: OptionKind::Span,
            default: OptionValue::Span(Span::ALL),
            when: None,
        }
    }

    pub fn times(key: &str, label: &str) -> Self {
        OptionSpec {
            key: key.into(),
            label: label.into(),
            kind: OptionKind::Times,
            default: OptionValue::Times(Vec::new()),
            when: None,
        }
    }

    pub fn covers(key: &str, label: &str) -> Self {
        OptionSpec {
            key: key.into(),
            label: label.into(),
            kind: OptionKind::Covers,
            default: OptionValue::Covers(Vec::new()),
            when: None,
        }
    }

    pub fn pages(key: &str, label: &str) -> Self {
        OptionSpec {
            key: key.into(),
            label: label.into(),
            kind: OptionKind::Pages,
            default: OptionValue::Pages(Vec::new()),
            when: None,
        }
    }

    pub fn spans(key: &str, label: &str) -> Self {
        OptionSpec {
            key: key.into(),
            label: label.into(),
            kind: OptionKind::Spans,
            default: OptionValue::Spans(Vec::new()),
            when: None,
        }
    }

    pub fn number(
        key: &str,
        label: &str,
        range: (f64, f64, f64),
        unit: &str,
        default: f64,
    ) -> Self {
        OptionSpec {
            key: key.into(),
            label: label.into(),
            kind: OptionKind::Number {
                min: range.0,
                max: range.1,
                step: range.2,
                unit: unit.into(),
            },
            default: OptionValue::Number(default),
            when: None,
        }
    }

    /// Shown only while `key` has one of `values`.
    pub fn when(mut self, key: &str, values: &[&str]) -> Self {
        self.when = Some(When {
            key: key.into(),
            values: values.iter().map(|v| (*v).into()).collect(),
        });
        self
    }

    /// The given value in this option's own type, or why not.
    fn check(&self, given: &OptionValue) -> Result<OptionValue, String> {
        match &self.kind {
            OptionKind::Choice { choices } => {
                let text = match given {
                    OptionValue::Text(t) => t.clone(),
                    OptionValue::Number(n) => n.to_string(),
                    OptionValue::Bool(b) => b.to_string(),
                    OptionValue::Area(_) | OptionValue::Span(_) | OptionValue::Times(_) | OptionValue::Spans(_) | OptionValue::Pages(_) | OptionValue::Covers(_) | OptionValue::Fields(_) => String::new(),
                };
                if choices.iter().any(|c| c.value == text) {
                    Ok(OptionValue::Text(text))
                } else {
                    let names: Vec<_> = choices.iter().map(|c| c.value.as_str()).collect();
                    Err(format!("{} must be one of {}", self.key, names.join(", ")))
                }
            }
            OptionKind::Number { min, max, .. } => {
                let n = match given {
                    OptionValue::Number(n) => Some(*n),
                    OptionValue::Text(t) => t.trim().parse::<f64>().ok(),
                    OptionValue::Bool(_) | OptionValue::Area(_) | OptionValue::Span(_) | OptionValue::Times(_) | OptionValue::Spans(_) | OptionValue::Pages(_) | OptionValue::Covers(_) | OptionValue::Fields(_) => None,
                };
                match n {
                    Some(n) if n.is_finite() && n >= *min && n <= *max => {
                        Ok(OptionValue::Number(n))
                    }
                    _ => Err(format!("{} must be a number from {min} to {max}", self.key)),
                }
            }
            OptionKind::Toggle => {
                let b = match given {
                    OptionValue::Bool(b) => Some(*b),
                    OptionValue::Number(n) if *n == 0.0 || *n == 1.0 => Some(*n == 1.0),
                    OptionValue::Text(t) => match t.trim().to_ascii_lowercase().as_str() {
                        "true" | "yes" | "on" => Some(true),
                        "false" | "no" | "off" => Some(false),
                        _ => None,
                    },
                    OptionValue::Number(_) | OptionValue::Area(_) | OptionValue::Span(_) | OptionValue::Times(_) | OptionValue::Spans(_) | OptionValue::Pages(_) | OptionValue::Covers(_) | OptionValue::Fields(_) => None,
                };
                b.map(OptionValue::Bool)
                    .ok_or_else(|| format!("{} must be yes or no", self.key))
            }
            OptionKind::Fields => {
                let fields = match given {
                    OptionValue::Fields(f) => Some(f.clone()),
                    OptionValue::Text(t) => OptionValue::fields_from_text(t),
                    _ => None,
                }
                .ok_or_else(|| {
                    format!(
                        "{} must be fields such as {{\"XMP-dc:Title\": \"Trip\"}}",
                        self.key
                    )
                })?;
                if fields.len() > MOST_FIELDS {
                    return Err(format!(
                        "{} can change at most {MOST_FIELDS} fields",
                        self.key
                    ));
                }
                for (name, value) in &fields {
                    if !is_field_name(name) {
                        return Err(format!("{name:?} is not a field name such as XMP-dc:Title"));
                    }
                    if let Some(text) = value
                        && (text.len() > LONGEST_FIELD || text.contains('\0'))
                    {
                        return Err(format!("the text for {name} is too long or not text"));
                    }
                }
                Ok(OptionValue::Fields(fields))
            }
            OptionKind::Times => {
                let mut times = match given {
                    OptionValue::Times(t) => Some(t.clone()),
                    OptionValue::Number(n) => Some(vec![*n]),
                    OptionValue::Text(t) => times_from_text(t),
                    _ => None,
                }
                .filter(|t| {
                    t.len() <= MOST_TIMES
                        && t.iter().all(|s| s.is_finite() && *s >= 0.0 && *s <= LONGEST_SPAN)
                })
                .ok_or_else(|| {
                    format!(
                        "{} must be at most {MOST_TIMES} times in seconds or as 1:05.5, separated by commas",
                        self.key
                    )
                })?;
                times.sort_by(f64::total_cmp);
                times.dedup_by(|a, b| (*a - *b).abs() < 0.001);
                Ok(OptionValue::Times(times))
            }
            OptionKind::Covers => match given {
                OptionValue::Covers(c) => Some(c.clone()),
                OptionValue::Times(t) if t.is_empty() => Some(Vec::new()),
                OptionValue::Text(t) => serde_json::from_str(t).ok(),
                _ => None,
            }
            .filter(|c| c.len() <= MOST_COVERS && c.iter().all(Cover::fits))
            .map(OptionValue::Covers)
            .ok_or_else(|| {
                format!(
                    "{} must be boxes inside the picture, each {{x, y, w, h}} in fractions, with start and end seconds on a video",
                    self.key
                )
            }),
            OptionKind::Pages => {
                let pages = match given {
                    OptionValue::Pages(p) => Some(p.clone()),
                    // An empty JSON list reads as no times.
                    OptionValue::Times(t) if t.is_empty() => Some(Vec::new()),
                    OptionValue::Number(n) if n.fract() == 0.0 && *n >= 1.0 => {
                        Some(vec![PageChoice {
                            page: *n as u32,
                            rotate: 0,
                        }])
                    }
                    OptionValue::Text(t) => pages_from_text(t),
                    _ => None,
                }
                .filter(|p| {
                    p.len() <= MOST_PAGES
                        && p.iter()
                            .all(|c| c.page >= 1 && matches!(c.rotate, 0 | 90 | 180 | 270))
                })
                .ok_or_else(|| {
                    format!(
                        "{} must be pages from 1, each maybe turned by 90, 180 or 270, such as 3, 1:90, 2",
                        self.key
                    )
                })?;
                Ok(OptionValue::Pages(pages))
            }
            OptionKind::Spans => {
                let mut spans = match given {
                    OptionValue::Spans(s) => Some(s.clone()),
                    OptionValue::Text(t) => serde_json::from_str::<Vec<Span>>(t).ok().or_else(|| {
                        t.split(',')
                            .filter(|p| !p.trim().is_empty())
                            .map(Span::from_text)
                            .collect()
                    }),
                    _ => None,
                }
                .filter(|s| {
                    s.len() <= MOST_TIMES && s.iter().all(|s| s.fits() && s.end.is_some())
                })
                .ok_or_else(|| {
                    format!(
                        "{} must be at most {MOST_TIMES} start-end pairs in seconds, each with an end, separated by commas",
                        self.key
                    )
                })?;
                spans.sort_by(|a, b| a.start.total_cmp(&b.start));
                Ok(OptionValue::Spans(spans))
            }
            OptionKind::Span => match given {
                OptionValue::Span(a) => Some(*a),
                OptionValue::Text(t) => Span::from_text(t),
                // `--set span=-3` reads as a number: up to 3 seconds.
                OptionValue::Number(n) if *n < 0.0 => Some(Span {
                    start: 0.0,
                    end: Some(-n),
                }),
                _ => None,
            }
            .filter(Span::fits)
            .map(OptionValue::Span)
            .ok_or_else(|| {
                format!(
                    "{} must be start-end in seconds or as 1:05.5, the end after the start; leave out the end for the rest",
                    self.key
                )
            }),
            OptionKind::Area => match given {
                OptionValue::Area(a) => Some(*a),
                OptionValue::Text(t) => Area::from_text(t),
                _ => None,
            }
            .filter(Area::fits)
            .map(OptionValue::Area)
            .ok_or_else(|| {
                format!(
                    "{} must be left,top,width,height as fractions of the picture, such as 0.1,0.1,0.8,0.8",
                    self.key
                )
            }),
        }
    }
}

/// `Group:Name`, each part letters, digits, `-` or `_`. Names become
/// engine arguments, so nothing else gets through.
pub fn is_field_name(name: &str) -> bool {
    let part = |p: &str| {
        !p.is_empty()
            && p.len() <= 64
            && p.chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
            && !p.starts_with('-')
    };
    matches!(name.split_once(':'), Some((group, tag)) if part(group) && part(tag))
}

/// Every option of `specs`, from `given` where present and valid, else its
/// default. Keys no spec names are ignored, as `interfaces/job.schema.json`
/// promises; a known key with a bad value is an error.
pub fn resolve(specs: &[OptionSpec], given: &Options) -> Result<Options, String> {
    specs
        .iter()
        .map(|spec| {
            let value = match given.get(&spec.key) {
                Some(v) => spec.check(v)?,
                None => spec.default.clone(),
            };
            Ok((spec.key.clone(), value))
        })
        .collect()
}

/// What the job found out about an input before planning, for tools that
/// ask (see [`Tool::needs_size`], [`Tool::needs_media`], [`Tool::combines`]).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Facts {
    /// Width and height as shown, turned upright.
    pub size: Option<(u32, u32)>,
    /// A combining tool's inputs as its commands see them, in order; the
    /// first is also `Paths::input`.
    pub inputs: Vec<std::path::PathBuf>,
    /// For each of `inputs`, what FFprobe found, when the tool asks.
    pub media: Vec<Media>,
    /// Whether the picture has an alpha band, read with its size.
    pub alpha: bool,
    /// A PDF's pages as shown, in order: width and height in points,
    /// turned as the page says.
    pub pages: Vec<(f64, f64)>,
}

/// A video's or recording's shape, as FFprobe reads it.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Media {
    /// Width and height as shown, turned upright; 0 for a recording.
    pub width: u32,
    pub height: u32,
    pub audio: bool,
    pub video: bool,
    /// Frames a second of the first video stream; 0 when unknown.
    pub fps: f64,
    /// In seconds; 0 when unknown.
    pub duration: f64,
    /// Of the first sound stream; 0 when there is none.
    pub sample_rate: u32,
    pub channels: u32,
}

pub trait Tool: Send + Sync {
    /// The name in `tool:<name>`, also what `pivot run` takes.
    fn name(&self) -> &'static str;
    fn label(&self) -> String;
    fn short_label(&self) -> String;
    /// One sentence for the tool window: what the result is.
    fn description(&self) -> String;
    /// A freedesktop icon name.
    fn icon(&self) -> &'static str;
    /// Wheel order among tools; lower first.
    fn order(&self) -> i32;
    /// The word added to the result's name: `photo (compressed).jpg`.
    fn suffix(&self) -> &'static str;
    /// The format this run writes; most tools always write [`Tool::output`].
    fn output_for(&self, from: Format, _options: &Options) -> Format {
        self.output(from)
    }
    /// The word for this run's result; most tools always use [`Tool::suffix`].
    fn suffix_for(&self, _options: &Options) -> &'static str {
        self.suffix()
    }
    /// Checks resolved options as a whole, such as "something to change".
    fn check(&self, _options: &Options) -> Result<(), String> {
        Ok(())
    }
    /// Engines that might do this tool for `from`, best first.
    fn engines(&self, from: Format) -> &'static [&'static str];
    /// Whether this engine, with what its probe found, can do it.
    fn supports(&self, from: Format, info: &EngineInfo) -> bool;
    /// The options for these formats, shown together in one window. A
    /// plan reads only the keys that matter for its own format.
    fn options(&self, formats: &[Format]) -> Vec<OptionSpec>;
    /// The result's format.
    fn output(&self, from: Format) -> Format {
        from
    }
    /// Whether planning needs the picture's size ([`Facts::size`]).
    fn needs_size(&self, _from: Format) -> bool {
        false
    }
    /// Whether planning needs each input's [`Media`] ([`Facts::media`]).
    fn needs_media(&self, _from: Format) -> bool {
        false
    }
    /// Whether planning needs a PDF's pages as shown ([`Facts::pages`]).
    fn needs_pages(&self, _from: Format) -> bool {
        false
    }
    /// Whether the tool makes one result from all its files together, in
    /// the order given (see [`Facts::inputs`]), rather than one per file.
    fn combines(&self) -> bool {
        false
    }
    /// Fewest files the tool is offered for.
    fn min_inputs(&self) -> usize {
        1
    }
    /// Commands for one input. `options` went through [`resolve`].
    fn plan(
        &self,
        from: Format,
        info: &EngineInfo,
        options: &Options,
        facts: &Facts,
        paths: &Paths,
    ) -> Result<Plan, PlanError>;
}

/// Every tool Pivot knows, in wheel order.
pub fn all() -> &'static [&'static dyn Tool] {
    &[
        &compress::Compress,
        &metadata::Metadata,
        &resize::Resize,
        &crop::Crop,
        &trim::Trim,
        &speed::Speed,
        &mute::Mute,
        &snapshots::Snapshots,
        &split::Split,
        &join::Join,
        &normalize::Normalize,
        &channels::Channels,
        &bleep::Bleep,
        &visualizer::Visualizer,
        &create_pdf::CreatePdf,
        &collage::Collage,
        &merge_pdfs::MergePdfs,
        &organize_pdf::OrganizePdf,
        &redact::Redact,
        &split_pdf::SplitPdf,
        &archive_pdf::ArchivePdf,
        &ocr::Ocr,
    ]
}

pub fn by_name(name: &str) -> Option<&'static dyn Tool> {
    all().iter().copied().find(|t| t.name() == name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pages_read_from_text_json_or_a_number_and_turns_are_quarters() {
        let spec = OptionSpec::pages("pages", "Pages");
        let page = |page, rotate| PageChoice { page, rotate };
        let read = |v: OptionValue| spec.check(&v);
        assert_eq!(
            read(OptionValue::parse("3, 1:90,2")),
            Ok(OptionValue::Pages(vec![
                page(3, 0),
                page(1, 90),
                page(2, 0)
            ]))
        );
        let json: OptionValue =
            serde_json::from_str(r#"[{"page":2,"rotate":270},{"page":1}]"#).unwrap();
        assert_eq!(
            read(json),
            Ok(OptionValue::Pages(vec![page(2, 270), page(1, 0)]))
        );
        let empty: OptionValue = serde_json::from_str("[]").unwrap();
        assert_eq!(read(empty), Ok(OptionValue::Pages(Vec::new())));
        assert_eq!(
            read(OptionValue::Number(4.0)),
            Ok(OptionValue::Pages(vec![page(4, 0)]))
        );
        assert!(read(OptionValue::parse("1:45")).is_err());
        assert!(read(OptionValue::parse("0")).is_err());
        assert!(read(OptionValue::parse("two")).is_err());
    }

    fn specs() -> Vec<OptionSpec> {
        vec![
            OptionSpec::choice(
                "level",
                "Level",
                &[("light", "Light"), ("strong", "Strong")],
                "light",
            ),
            OptionSpec::toggle("strip_metadata", "Remove details", true),
            OptionSpec::number("width", "Width", (1.0, 100.0, 1.0), "px", 50.0),
        ]
    }

    fn given(pairs: &[(&str, OptionValue)]) -> Options {
        pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.clone()))
            .collect()
    }

    #[test]
    fn missing_options_take_their_defaults() {
        let o = resolve(&specs(), &Options::new()).unwrap();
        assert_eq!(o["level"], OptionValue::Text("light".into()));
        assert_eq!(o["strip_metadata"], OptionValue::Bool(true));
        assert_eq!(o["width"], OptionValue::Number(50.0));
    }

    #[test]
    fn typed_text_becomes_the_option_type() {
        let o = resolve(
            &specs(),
            &given(&[
                ("level", OptionValue::parse("strong")),
                ("strip_metadata", OptionValue::parse("no")),
                ("width", OptionValue::parse("80")),
            ]),
        )
        .unwrap();
        assert_eq!(o["level"], OptionValue::Text("strong".into()));
        assert_eq!(o["strip_metadata"], OptionValue::Bool(false));
        assert_eq!(o["width"], OptionValue::Number(80.0));
    }

    #[test]
    fn bad_values_are_refused_and_unknown_keys_ignored() {
        let bad = |k: &str, v: OptionValue| resolve(&specs(), &given(&[(k, v)]));
        assert!(
            bad("level", OptionValue::parse("huge"))
                .unwrap_err()
                .contains("light, strong")
        );
        assert!(bad("width", OptionValue::Number(0.0)).is_err());
        assert!(bad("width", OptionValue::Number(f64::NAN)).is_err());
        assert!(bad("strip_metadata", OptionValue::parse("maybe")).is_err());
        assert!(bad("colour", OptionValue::parse("red")).is_ok());
    }

    #[test]
    fn specs_read_back_from_json() {
        for spec in specs() {
            let json = serde_json::to_string(&spec).unwrap();
            assert_eq!(
                serde_json::from_str::<OptionSpec>(&json).unwrap(),
                spec,
                "{json}"
            );
        }
        let json = serde_json::to_value(&specs()[0]).unwrap();
        assert_eq!(json["type"], "choice");
        assert_eq!(json["choices"][1]["value"], "strong");
    }

    #[test]
    fn tool_names_are_unique_and_found() {
        let mut names: Vec<_> = all().iter().map(|t| t.name()).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), all().len());
        assert!(by_name("compress").is_some());
        assert!(by_name("nothing").is_none());
    }

    /// Options as a window sends them, JSON from JavaScript, keep their type.
    #[test]
    fn window_json_reads_as_each_kind() {
        let options: Options = serde_json::from_str(
            r#"{"times": [0, 1], "bleeps": [{"start": 1, "end": 2}],
                "area": {"x": 0.1, "y": 0, "w": 0.5, "h": 1}, "span": {"start": 2, "end": null},
                "fields": {"XMP-dc:Title": "Trip"}, "level": "strong", "on": true, "n": 3}"#,
        )
        .unwrap();
        assert_eq!(options["times"], OptionValue::Times(vec![0.0, 1.0]));
        assert!(matches!(options["bleeps"], OptionValue::Spans(_)));
        assert!(matches!(options["area"], OptionValue::Area(_)));
        assert_eq!(
            options["span"],
            OptionValue::Span(Span {
                start: 2.0,
                end: None
            })
        );
        assert!(matches!(options["fields"], OptionValue::Fields(_)));
        assert_eq!(options["n"], OptionValue::Number(3.0));
        let back = serde_json::to_string(&options).unwrap();
        let again: Options = serde_json::from_str(&back).unwrap();
        assert_eq!(again, options, "round trip");
    }
}
