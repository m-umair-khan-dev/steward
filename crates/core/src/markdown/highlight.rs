// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Colours for code blocks (P11-T18), by syntect with Sublime Text's
//! grammars. syntect's themes are not used: each kind of token gets a role
//! (keyword, string, …) and the window's palette gives the role its colour,
//! so code follows light, dark and every accent like the rest of the window.

use std::str::FromStr;
use std::sync::OnceLock;

use syntect::easy::HighlightLines;
use syntect::highlighting::{
    Color, FontStyle, ScopeSelectors, StyleModifier, Theme, ThemeItem, ThemeSettings,
};
use syntect::parsing::SyntaxSet;

/// The roles a token can have. The index is encoded in the colour syntect
/// returns (red = 1 + index), and read back in [`spans`].
pub const ROLES: [&str; 7] = [
    "plain", "comment", "string", "number", "keyword", "type", "function",
];

const SCOPES: [(&str, usize); 13] = [
    ("comment, punctuation.definition.comment", 1),
    ("string, constant.character, markup.raw", 2),
    ("constant.numeric, constant.language, constant.other", 3),
    ("keyword, storage.modifier, variable.language", 4),
    (
        "storage.type, entity.name.type, support.type, support.class",
        5,
    ),
    (
        "entity.name.class, entity.name.struct, entity.name.enum, entity.other.inherited-class",
        5,
    ),
    (
        "entity.name.function, support.function, meta.function-call variable.function",
        6,
    ),
    ("variable.function", 6),
    ("entity.name.tag", 4),
    ("entity.other.attribute-name", 5),
    ("markup.heading, markup.bold", 4),
    ("meta.diff.header, markup.inserted, markup.deleted", 2),
    // Words that declare something (Rust's fn, struct, impl; class in many
    // languages) are scoped storage.type.<what> but read as keywords, as on
    // GitHub; the longer selector wins over storage.type above.
    (
        "storage.type.function, storage.type.struct, storage.type.enum, storage.type.impl, storage.type.trait, storage.type.class, storage.type.module, storage.type.type",
        4,
    ),
];

fn syntaxes() -> &'static SyntaxSet {
    static SET: OnceLock<SyntaxSet> = OnceLock::new();
    SET.get_or_init(SyntaxSet::load_defaults_newlines)
}

fn theme() -> &'static Theme {
    static THEME: OnceLock<Theme> = OnceLock::new();
    THEME.get_or_init(|| {
        let mark = |role: usize| Color {
            r: role as u8 + 1,
            g: 0,
            b: 0,
            a: 255,
        };
        Theme {
            settings: ThemeSettings {
                foreground: Some(mark(0)),
                ..ThemeSettings::default()
            },
            scopes: SCOPES
                .iter()
                .filter_map(|(scope, role)| {
                    Some(ThemeItem {
                        scope: ScopeSelectors::from_str(scope).ok()?,
                        style: StyleModifier {
                            foreground: Some(mark(*role)),
                            font_style: (*role == 1).then_some(FontStyle::ITALIC),
                            ..StyleModifier::default()
                        },
                    })
                })
                .collect(),
            ..Theme::default()
        }
    })
}

/// Language names people write after ``` that syntect knows by another name.
fn alias(language: &str) -> &str {
    match language {
        "sh" | "bash" | "zsh" | "shell" | "console" => "Bourne Again Shell (bash)",
        "js" | "javascript" | "jsx" | "ts" | "typescript" | "tsx" => "js",
        "jsonc" | "json5" => "json",
        "py" | "python3" => "py",
        "c++" | "cpp" | "hpp" | "cxx" => "cpp",
        "yml" => "yaml",
        "rs" => "rs",
        "golang" => "go",
        "md" | "markdown" => "md",
        "html" | "xml" | "svg" => language,
        other => other,
    }
}

/// True when the language has a grammar (an unknown one is shown plain).
#[cfg(test)]
fn known(language: &str) -> bool {
    find(language).is_some()
}

fn find(language: &str) -> Option<&'static syntect::parsing::SyntaxReference> {
    let language = language.trim().to_ascii_lowercase();
    if language.is_empty() {
        return None;
    }
    let set = syntaxes();
    let name = alias(&language);
    set.find_syntax_by_token(name)
        .or_else(|| set.find_syntax_by_name(name))
        .or_else(|| set.find_syntax_by_token(&language))
}

/// The code cut into (role, text) runs, line ends kept. Unknown languages
/// and anything syntect cannot parse come back as one plain run.
pub fn spans(code: &str, language: &str) -> Vec<(usize, String)> {
    let Some(syntax) = find(language) else {
        return vec![(0, code.to_string())];
    };
    let mut lines = HighlightLines::new(syntax, theme());
    let mut out: Vec<(usize, String)> = Vec::new();
    for line in syntect::util::LinesWithEndings::from(code) {
        let Ok(runs) = lines.highlight_line(line, syntaxes()) else {
            return vec![(0, code.to_string())];
        };
        for (style, text) in runs {
            let role = (style.foreground.r as usize)
                .saturating_sub(1)
                .min(ROLES.len() - 1);
            match out.last_mut() {
                Some((last, joined)) if *last == role => joined.push_str(text),
                _ => out.push((role, text.to_string())),
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rust_gets_roles() {
        let runs = spans("// hi\nfn main() { let x = \"s\"; 42 }\n", "rust");
        let role = |needle: &str| {
            runs.iter()
                .find(|(_, t)| t.contains(needle))
                .map(|(r, _)| ROLES[*r])
        };
        assert_eq!(role("// hi"), Some("comment"));
        assert_eq!(role("fn"), Some("keyword"));
        assert_eq!(role("\"s\""), Some("string"));
        assert_eq!(role("42"), Some("number"));
        let joined: String = runs.iter().map(|(_, t)| t.as_str()).collect();
        assert_eq!(
            joined, "// hi\nfn main() { let x = \"s\"; 42 }\n",
            "no text lost"
        );
    }

    #[test]
    fn unknown_languages_are_plain() {
        assert_eq!(
            spans("a b", "no-such-language"),
            vec![(0, "a b".to_string())]
        );
        assert!(known("python") && known("sh") && known("json") && !known("mermaid"));
    }
}
