// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Builds the app's own QML module, `Pivot.App` (its window), which uses
//! `Pivot.Ui` from the pivot-ui crate.

use cxx_qt_build::{CxxQtBuilder, QmlModule};

fn main() {
    CxxQtBuilder::new_qml_module(QmlModule::new("Pivot.App").qml_files(["qml/Main.qml"]))
        .qt_module("Quick")
        .build();
}
