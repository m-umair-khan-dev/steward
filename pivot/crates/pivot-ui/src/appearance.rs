// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The look the standalone app answers `GetAppearance` with
//! (interfaces/appearance.schema.json): Pivot's own colours, light or dark
//! and with the text size and motion the desktop asks for.

use serde_json::{Value, json};

/// What the desktop says, read from GNOME's settings where they exist.
#[derive(Debug, Clone, PartialEq)]
pub struct Desktop {
    pub dark: bool,
    pub high_contrast: bool,
    pub text_scale: f64,
    pub animations: bool,
    pub family: String,
}

impl Default for Desktop {
    fn default() -> Self {
        Desktop {
            dark: false,
            high_contrast: false,
            text_scale: 1.0,
            animations: true,
            family: "Ubuntu Sans".into(),
        }
    }
}

const INTERFACE: &str = "org.gnome.desktop.interface";
const A11Y: &str = "org.gnome.desktop.a11y.interface";

fn settings(schema: &str) -> Option<gio::Settings> {
    let source = gio::SettingsSchemaSource::default()?;
    source.lookup(schema, true)?;
    Some(gio::Settings::new(schema))
}

impl Desktop {
    /// Reads GNOME's settings; anything missing keeps the default.
    pub fn read() -> Self {
        use gio::prelude::*;
        let mut d = Desktop::default();
        if let Some(s) = settings(INTERFACE) {
            let has = |key: &str| s.settings_schema().is_some_and(|sc| sc.has_key(key));
            if has("color-scheme") {
                d.dark = s.string("color-scheme") == "prefer-dark";
            }
            if has("text-scaling-factor") {
                d.text_scale = s.double("text-scaling-factor").clamp(0.5, 3.0);
            }
            if has("enable-animations") {
                d.animations = s.boolean("enable-animations");
            }
            if has("font-name") {
                d.family = family_of(&s.string("font-name"));
            }
        }
        if let Some(s) = settings(A11Y)
            && s.settings_schema()
                .is_some_and(|sc| sc.has_key("high-contrast"))
        {
            d.high_contrast = s.boolean("high-contrast");
        }
        d
    }
}

/// "Ubuntu Sans 11" → "Ubuntu Sans".
fn family_of(font: &str) -> String {
    let mut words: Vec<&str> = font.split_whitespace().collect();
    if words.last().is_some_and(|w| w.parse::<f64>().is_ok()) {
        words.pop();
    }
    let name = words.join(" ");
    if name.is_empty() {
        Desktop::default().family
    } else {
        name
    }
}

/// The snapshot for these desktop settings. The colours match
/// `PivotTheme.qml`'s defaults.
pub fn snapshot(d: &Desktop) -> Value {
    let (accent, on_accent, surface, raised, on_surface, muted, outline, danger, scrim) = if d.dark
    {
        (
            "#6cc4d4",
            "#0b2328",
            "#1d1b20",
            "#29262d",
            "#f3eff6",
            "#bdb6c4",
            "#4a4550",
            "#ff9b91",
            "#00000099",
        )
    } else {
        (
            "#1f6f7d",
            "#ffffff",
            "#faf7f2",
            "#ffffff",
            "#1c1a1f",
            "#57515c",
            "#d6cfc7",
            "#b3261e",
            "#00000059",
        )
    };
    let (muted, outline) = if d.high_contrast {
        (on_surface, on_surface)
    } else {
        (muted, outline)
    };
    json!({
        "schema": "pivot.appearance/1",
        "source": "pivot",
        "dark": d.dark,
        "high_contrast": d.high_contrast,
        "colors": {
            "accent": accent,
            "on_accent": on_accent,
            "surface": surface,
            "surface_raised": raised,
            "on_surface": on_surface,
            "muted": muted,
            "outline": outline,
            "focus": accent,
            "danger": danger,
            "scrim": scrim,
        },
        "text": {
            "family": d.family,
            "scale": d.text_scale,
            "body_px": 14.0 * d.text_scale,
            "small_px": 12.5 * d.text_scale,
        },
        "shape": { "radius_px": 14, "radius_small_px": 9 },
        "motion": {
            "enabled": d.animations,
            "duration_ms": if d.animations { 120 } else { 0 },
        },
    })
}

/// The snapshot for the desktop as it is now.
pub fn current() -> Value {
    snapshot(&Desktop::read())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_snapshot_has_every_field_the_schema_requires() {
        let v = snapshot(&Desktop::default());
        for key in [
            "schema", "source", "dark", "colors", "text", "shape", "motion",
        ] {
            assert!(v.get(key).is_some(), "{key}");
        }
        for key in [
            "accent",
            "on_accent",
            "surface",
            "on_surface",
            "muted",
            "outline",
            "focus",
        ] {
            assert!(v["colors"][key].as_str().unwrap().starts_with('#'), "{key}");
        }
        assert_eq!(v["schema"], "pivot.appearance/1");
    }

    #[test]
    fn dark_high_contrast_and_still_motion_carry_through() {
        let d = Desktop {
            dark: true,
            high_contrast: true,
            text_scale: 1.5,
            animations: false,
            family: "Cantarell".into(),
        };
        let v = snapshot(&d);
        assert_eq!(v["dark"], true);
        assert_eq!(v["colors"]["muted"], v["colors"]["on_surface"]);
        assert_eq!(v["text"]["body_px"], 21.0);
        assert_eq!(v["motion"]["enabled"], false);
        assert_eq!(v["text"]["family"], "Cantarell");
    }

    #[test]
    fn the_font_size_is_dropped_from_the_family() {
        assert_eq!(family_of("Ubuntu Sans 11"), "Ubuntu Sans");
        assert_eq!(family_of("Noto Sans CJK JP 10.5"), "Noto Sans CJK JP");
        assert_eq!(family_of(""), "Ubuntu Sans");
    }
}
