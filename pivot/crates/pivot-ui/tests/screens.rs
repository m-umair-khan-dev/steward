// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! PX-T04a: Pivot's screens are also installed as plain files, the QML
//! module `Pivot.Screens` (data/screens/qmldir), for a host that loads them
//! without linking Pivot (Steward). It must name every screen Pivot builds
//! into `Pivot.Ui`, and nothing else.

use std::collections::BTreeSet;
use std::path::Path;

#[test]
fn the_installed_module_names_every_screen() {
    let crate_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let built: BTreeSet<String> = std::fs::read_dir(crate_dir.join("qml"))
        .unwrap()
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter(|name| name.ends_with(".qml"))
        .collect();
    let qmldir = std::fs::read_to_string(crate_dir.join("../../data/screens/qmldir")).unwrap();
    let mut lines = qmldir.lines();
    assert_eq!(lines.next(), Some("module Pivot.Screens"));
    let installed: BTreeSet<String> = lines
        .filter(|l| !l.trim().is_empty())
        .map(|l| {
            let parts: Vec<&str> = l.split_whitespace().collect();
            assert_eq!(parts.len(), 3, "type, version, file: {l}");
            assert_eq!(format!("{}.qml", parts[0]), parts[2], "{l}");
            parts[2].to_string()
        })
        .collect();
    assert_eq!(installed, built);
}

#[test]
fn the_screens_need_only_qt_quick() {
    // Loaded from files, a screen can use only what any Qt 6.4 has: no
    // compiled-in resources and no Rust types (it is handed `theme` and `host`).
    let qml = Path::new(env!("CARGO_MANIFEST_DIR")).join("qml");
    for entry in std::fs::read_dir(qml).unwrap() {
        let path = entry.unwrap().path();
        let text = std::fs::read_to_string(&path).unwrap();
        for line in text.lines().filter(|l| l.starts_with("import ")) {
            assert!(
                matches!(line.trim(), "import QtQuick" | "import QtQuick.Shapes"),
                "{}: {line}",
                path.display()
            );
        }
        assert!(
            !text.contains("qrc:"),
            "{}: a compiled-in resource",
            path.display()
        );
    }
}
