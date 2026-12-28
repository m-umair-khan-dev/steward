// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Builds the QML module `Pivot.Ui` and exports it, so the binaries that
//! depend on this crate (Pivot's app, and Steward) link it.

use cxx_qt_build::{CxxQtBuilder, QmlModule};

const QML_FILES: &[&str] = &[
    "qml/PivotTheme.qml",
    "qml/PivotButton.qml",
    "qml/Wheel.qml",
    "qml/JobsView.qml",
    "qml/PivotIcon.qml",
    "qml/ToolWindow.qml",
];

fn main() {
    CxxQtBuilder::new_qml_module(QmlModule::new("Pivot.Ui").qml_files(QML_FILES.iter().copied()))
        .qt_module("Quick")
        .files(["src/bridge.rs"])
        .build()
        .export();
}
