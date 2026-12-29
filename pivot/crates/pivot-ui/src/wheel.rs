// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Which petals the wheel shows, where, and what its centre says. Plain Rust,
//! so the rules in `docs/tangerine-integration/ui-ux-integration.md` ("The
//! wheel") are tested without Qt; the QML only draws the result.

use pivot_core::Operation;
use serde::Serialize;

/// More than this and the last petal becomes "More", which opens a list.
pub const MAX_PETALS: usize = 8;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Petal {
    /// The operation id, or "more".
    pub id: String,
    /// Shown on the petal: "MP3", "JPEG", "More".
    pub label: String,
    /// For screen readers and tooltips: "Convert to MP3".
    pub name: String,
    pub icon: String,
    /// Degrees, screen convention: 0 is 3 o'clock, -90 is 12 o'clock.
    pub angle: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Wheel {
    pub petals: Vec<Petal>,
    /// What "More" opens, in the same order.
    pub more: Vec<Petal>,
}

/// The wheel for these operations (already in wheel order). The first petal
/// sits at 12 o'clock and the rest follow clockwise, or counter-clockwise
/// when the interface reads right to left.
pub fn wheel(ops: &[Operation], rtl: bool) -> Wheel {
    let petal = |op: &Operation| Petal {
        id: op.id.0.clone(),
        label: op.short_label.clone(),
        name: op.label.clone(),
        icon: op.icon.clone(),
        angle: 0.0,
    };
    let (mut petals, more): (Vec<Petal>, Vec<Petal>) = if ops.len() > MAX_PETALS {
        let mut shown: Vec<Petal> = ops[..MAX_PETALS - 1].iter().map(petal).collect();
        shown.push(Petal {
            id: "more".into(),
            label: "More".into(),
            name: "More choices".into(),
            icon: "view-more".into(),
            angle: 0.0,
        });
        (shown, ops[MAX_PETALS - 1..].iter().map(petal).collect())
    } else {
        (ops.iter().map(petal).collect(), Vec::new())
    };
    let n = petals.len().max(1) as f64;
    let step = if rtl { -360.0 / n } else { 360.0 / n };
    for (i, p) in petals.iter_mut().enumerate() {
        p.angle = normalise(-90.0 + step * i as f64);
    }
    Wheel { petals, more }
}

/// An angle in (-180, 180].
fn normalise(a: f64) -> f64 {
    let mut a = a % 360.0;
    if a <= -180.0 {
        a += 360.0;
    }
    if a > 180.0 {
        a -= 360.0;
    }
    a
}

/// The centre's first line before anything is highlighted: the file's size,
/// or how many files there are.
pub fn centre(count: usize, bytes: u64) -> String {
    match count {
        0 => String::new(),
        1 => size(bytes),
        n => format!("{n} files"),
    }
}

/// Sizes the way GNOME shows them (powers of 1000).
pub fn size(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["kB", "MB", "GB", "TB"];
    if bytes < 1000 {
        return format!("{bytes} bytes");
    }
    let mut value = bytes as f64 / 1000.0;
    let mut unit = 0;
    while value >= 1000.0 && unit < UNITS.len() - 1 {
        value /= 1000.0;
        unit += 1;
    }
    if value < 10.0 {
        format!("{value:.1} {}", UNITS[unit])
    } else {
        format!("{value:.0} {}", UNITS[unit])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pivot_core::registry::{OperationId, OperationKind};

    fn op(n: usize) -> Operation {
        Operation {
            id: OperationId(format!("convert:x/{n}")),
            kind: OperationKind::Convert,
            label: format!("Convert to F{n}"),
            short_label: format!("F{n}"),
            icon: String::new(),
            order: n as i32,
            has_options: false,
            engine: "e".into(),
            output_mime: format!("x/{n}"),
            destructive: false,
            description: String::new(),
            options: Vec::new(),
            combines: false,
        }
    }

    fn ops(n: usize) -> Vec<Operation> {
        (0..n).map(op).collect()
    }

    #[test]
    fn the_first_petal_is_at_twelve_and_the_rest_go_clockwise() {
        let w = wheel(&ops(4), false);
        let angles: Vec<f64> = w.petals.iter().map(|p| p.angle).collect();
        assert_eq!(angles, vec![-90.0, 0.0, 90.0, 180.0]);
        assert_eq!(w.petals[0].label, "F0");
        assert!(w.more.is_empty());
    }

    #[test]
    fn right_to_left_goes_the_other_way() {
        let w = wheel(&ops(4), true);
        let angles: Vec<f64> = w.petals.iter().map(|p| p.angle).collect();
        assert_eq!(angles, vec![-90.0, 180.0, 90.0, 0.0]);
    }

    #[test]
    fn eight_fit_and_nine_make_the_eighth_more() {
        assert_eq!(wheel(&ops(8), false).petals.len(), 8);
        let w = wheel(&ops(11), false);
        assert_eq!(w.petals.len(), 8);
        assert_eq!(w.petals[7].id, "more");
        let more: Vec<&str> = w.more.iter().map(|p| p.label.as_str()).collect();
        assert_eq!(more, vec!["F7", "F8", "F9", "F10"]);
    }

    #[test]
    fn the_centre_names_the_size_or_the_count() {
        assert_eq!(centre(1, 532), "532 bytes");
        assert_eq!(centre(1, 2_450_000), "2.5 MB");
        assert_eq!(centre(1, 35_281), "35 kB");
        assert_eq!(centre(3, 0), "3 files");
        assert_eq!(centre(0, 0), "");
    }
}
