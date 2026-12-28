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

pub mod compress;
pub mod metadata;
pub mod resize;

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
    /// Named fields to change (`Some`) or remove (`None`).
    Fields(Fields),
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

    /// The given value in this option's own type, or why not.
    /// Shown only while `key` has one of `values`.
    pub fn when(mut self, key: &str, values: &[&str]) -> Self {
        self.when = Some(When {
            key: key.into(),
            values: values.iter().map(|v| (*v).into()).collect(),
        });
        self
    }

    fn check(&self, given: &OptionValue) -> Result<OptionValue, String> {
        match &self.kind {
            OptionKind::Choice { choices } => {
                let text = match given {
                    OptionValue::Text(t) => t.clone(),
                    OptionValue::Number(n) => n.to_string(),
                    OptionValue::Bool(b) => b.to_string(),
                    OptionValue::Fields(_) => String::new(),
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
                    OptionValue::Bool(_) | OptionValue::Fields(_) => None,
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
                    OptionValue::Number(_) | OptionValue::Fields(_) => None,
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
        }
    }
}

/// Every option of `specs`, from `given` where present and valid, else its
/// default. Keys no spec names are ignored, as `interfaces/job.schema.json`
/// promises; a known key with a bad value is an error.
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
    /// Commands for one input. `options` went through [`resolve`].
    fn plan(
        &self,
        from: Format,
        info: &EngineInfo,
        options: &Options,
        paths: &Paths,
    ) -> Result<Plan, PlanError>;
}

/// Every tool Pivot knows, in wheel order.
pub fn all() -> &'static [&'static dyn Tool] {
    &[&compress::Compress, &metadata::Metadata, &resize::Resize]
}

pub fn by_name(name: &str) -> Option<&'static dyn Tool> {
    all().iter().copied().find(|t| t.name() == name)
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
