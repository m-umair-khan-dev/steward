// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! What this machine can do: the wanted conversions ([`crate::matrix`])
//! narrowed by the engines found, as the capabilities document every client
//! reads (`interfaces/capabilities.schema.json`).

use std::collections::BTreeMap;
use std::hash::{DefaultHasher, Hash, Hasher};

use serde::{Deserialize, Serialize};

use crate::engine::{Engine, EngineInfo};
use crate::format::Format;
use crate::matrix;

/// A stable operation id such as `convert:audio/mpeg`. Never a label.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct OperationId(pub String);

impl OperationId {
    pub fn convert(to: Format) -> Self {
        OperationId(format!("convert:{}", to.mime()))
    }

    /// The target of a `convert:` id.
    pub fn target(&self) -> Option<Format> {
        Format::from_mime(self.0.strip_prefix("convert:")?)
    }

    /// An id, or a short form a person might type ("mp3", "jpeg").
    pub fn parse(text: &str) -> Option<Self> {
        if text.contains(':') {
            let id = OperationId(text.to_string());
            return id.target().map(|_| id);
        }
        Format::from_name(text).map(OperationId::convert)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OperationKind {
    Convert,
    Tool,
    Action,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Operation {
    pub id: OperationId,
    pub kind: OperationKind,
    pub label: String,
    pub short_label: String,
    pub icon: String,
    pub order: i32,
    pub has_options: bool,
    pub engine: String,
    pub output_mime: String,
    pub destructive: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TypeEntry {
    pub mime: String,
    pub min_count: u32,
    pub max_count: Option<u32>,
    pub operations: Vec<Operation>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Capabilities {
    pub schema: String,
    pub engines_hash: String,
    pub types: Vec<TypeEntry>,
}

/// The engines found on this machine, and which one does each pair.
pub struct Registry {
    pub engines: Vec<(Box<dyn Engine>, EngineInfo)>,
    /// (from, to) → index into `engines`, the first engine that offers it.
    routes: BTreeMap<(Format, Format), usize>,
}

impl Registry {
    /// Probes every engine Pivot knows.
    pub fn detect() -> Self {
        Self::from_engines(crate::engine::all())
    }

    pub fn from_engines(candidates: Vec<Box<dyn Engine>>) -> Self {
        let engines: Vec<_> = candidates
            .into_iter()
            .filter_map(|e| e.probe().map(|info| (e, info)))
            .collect();
        Self::with_probed(engines)
    }

    /// For tests: engines with their probe results already given.
    pub fn with_probed(engines: Vec<(Box<dyn Engine>, EngineInfo)>) -> Self {
        let mut routes = BTreeMap::new();
        for (i, (engine, info)) in engines.iter().enumerate() {
            for pair in engine.conversions(info) {
                routes.entry(pair).or_insert(i);
            }
        }
        Registry { engines, routes }
    }

    /// The engine that converts `from` to `to`, if any.
    pub fn route(&self, from: Format, to: Format) -> Option<&(Box<dyn Engine>, EngineInfo)> {
        self.routes.get(&(from, to)).map(|i| &self.engines[*i])
    }

    /// Conversions offered for one format, in wheel order.
    pub fn operations(&self, from: Format) -> Vec<Operation> {
        matrix::targets(from)
            .into_iter()
            .enumerate()
            .filter_map(|(order, to)| {
                let (engine, _) = self.route(from, to)?;
                Some(convert_operation(to, order as i32, engine.id()))
            })
            .collect()
    }

    /// Operations that fit every one of these formats: the same family,
    /// targets they all offer, none of them their own format.
    pub fn operations_for(&self, formats: &[Format]) -> Vec<Operation> {
        let Some(first) = formats.first() else {
            return Vec::new();
        };
        if formats.iter().any(|f| f.family() != first.family()) {
            return Vec::new();
        }
        self.operations(*first)
            .into_iter()
            .filter(|op| {
                let to = op.id.target();
                formats
                    .iter()
                    .all(|f| to.is_some_and(|t| t != *f && self.route(*f, t).is_some()))
            })
            .collect()
    }

    pub fn capabilities(&self, mime_filter: Option<&str>) -> Capabilities {
        let types = Format::ALL
            .into_iter()
            .filter(|f| mime_filter.is_none_or(|m| mime_matches(m, f.mime())))
            .map(|f| TypeEntry {
                mime: f.mime().to_string(),
                min_count: 1,
                max_count: None,
                operations: self.operations(f),
            })
            .filter(|t| !t.operations.is_empty())
            .collect();
        Capabilities {
            schema: "pivot.capabilities/1".to_string(),
            engines_hash: self.engines_hash(),
            types,
        }
    }

    /// Changes whenever the engines or their features change.
    pub fn engines_hash(&self) -> String {
        let mut h = DefaultHasher::new();
        for (_, info) in &self.engines {
            (info.id, &info.version, &info.features).hash(&mut h);
        }
        format!("{:016x}", h.finish())
    }
}

fn convert_operation(to: Format, order: i32, engine: &str) -> Operation {
    Operation {
        id: OperationId::convert(to),
        kind: OperationKind::Convert,
        label: format!("Convert to {}", to.label()),
        short_label: to.label().to_string(),
        icon: icon_for(to).to_string(),
        order,
        has_options: false,
        engine: engine.to_string(),
        output_mime: to.mime().to_string(),
        destructive: false,
    }
}

fn icon_for(f: Format) -> &'static str {
    use crate::format::Family::*;
    match f.family() {
        Image => "image-x-generic",
        Video => "video-x-generic",
        Audio => "audio-x-generic",
        Document => "x-office-document",
        Archive => "package-x-generic",
        Subtitle | Text => "text-x-generic",
    }
}

/// "image/*" matches "image/png"; anything else must match exactly.
fn mime_matches(pattern: &str, mime: &str) -> bool {
    match pattern.strip_suffix("/*") {
        Some(group) => mime.split('/').next() == Some(group),
        None => pattern == "*/*" || pattern == mime,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::{ffmpeg::Ffmpeg, subtitle::Subtitles};

    fn ffmpeg_with(features: &[&str]) -> (Box<dyn Engine>, EngineInfo) {
        (
            Box::new(Ffmpeg),
            EngineInfo {
                id: "ffmpeg",
                program: "/usr/bin/ffmpeg".into(),
                version: "8".into(),
                features: features.iter().map(|s| s.to_string()).collect(),
            },
        )
    }

    fn registry() -> Registry {
        let subs = Subtitles.probe().unwrap();
        Registry::with_probed(vec![
            ffmpeg_with(&["libmp3lame", "flac", "pcm_s16le", "aac"]),
            (Box::new(Subtitles), subs),
        ])
    }

    #[test]
    fn offers_only_what_engines_can_do_in_wheel_order() {
        let r = registry();
        let ids: Vec<_> = r
            .operations(Format::Wav)
            .into_iter()
            .map(|o| o.short_label)
            .collect();
        assert_eq!(ids, ["MP3", "M4A", "FLAC"]);
        assert!(r.operations(Format::Heic).is_empty());
    }

    #[test]
    fn several_files_get_what_they_all_share() {
        let r = registry();
        let ops = r.operations_for(&[Format::Wav, Format::Flac]);
        let labels: Vec<_> = ops.iter().map(|o| o.short_label.as_str()).collect();
        assert_eq!(
            labels,
            ["MP3", "M4A"],
            "not WAV or FLAC: each is one of the inputs"
        );
        assert!(
            r.operations_for(&[Format::Wav, Format::Srt]).is_empty(),
            "different families"
        );
    }

    #[test]
    fn capabilities_follow_the_schema_shape() {
        let caps = registry().capabilities(Some("audio/*"));
        assert_eq!(caps.schema, "pivot.capabilities/1");
        assert!(caps.types.iter().all(|t| t.mime.starts_with("audio/")));
        let json = serde_json::to_value(&caps).unwrap();
        let op = &json["types"][0]["operations"][0];
        assert!(op["id"].as_str().unwrap().starts_with("convert:"));
        assert_eq!(op["kind"], "convert");
    }

    #[test]
    fn ids_parse_from_short_names() {
        assert_eq!(
            OperationId::parse("mp3"),
            Some(OperationId("convert:audio/mpeg".into()))
        );
        assert_eq!(
            OperationId::parse("convert:image/png").unwrap().target(),
            Some(Format::Png)
        );
        assert_eq!(OperationId::parse("convert:nope/nope"), None);
        assert_eq!(OperationId::parse("docx"), None);
    }

    #[test]
    fn hash_changes_with_engines() {
        let a = registry().engines_hash();
        let b = Registry::with_probed(vec![ffmpeg_with(&["aac"])]).engines_hash();
        assert_ne!(a, b);
    }
}
