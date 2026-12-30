// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Builds the QML module (dev.steward.files) and the cxx-qt bridge, embeds the
//! icons, and compiles the settings schema for development builds.

use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

use cxx_qt_build::{CxxQtBuilder, QmlFile, QmlModule};

const QML_FILES: &[&str] = &[
    "qml/Main.qml",
    "qml/Theme.qml",
    "qml/Icon.qml",
    "qml/IconButton.qml",
    "qml/FocusRing.qml",
    "qml/LazyDialog.qml",
    "qml/LazyPage.qml",
    "qml/ToolbarDialog.qml",
    "qml/Segmented.qml",
    "qml/Sidebar.qml",
    "qml/Rail.qml",
    "qml/Header.qml",
    "qml/PathBar.qml",
    "qml/ChipRow.qml",
    "qml/FolderGrid.qml",
    "qml/FolderList.qml",
    "qml/GlassFolder.qml",
    "qml/FileCard.qml",
    "qml/PreviewPane.qml",
    "qml/StatusPage.qml",
    "qml/Toast.qml",
    "qml/Sheet.qml",
    "qml/AboutDialog.qml",
    "qml/PreferencesDialog.qml",
    "qml/ShortcutsDialog.qml",
    "qml/OpenWithDialog.qml",
    "qml/TabStrip.qml",
    "qml/TagDots.qml",
    "qml/CompressDialog.qml",
    "qml/PropertiesDialog.qml",
    "qml/AssistantPlanDialog.qml",
    "qml/AssistantActivityDialog.qml",
    "qml/DeleteDialog.qml",
    "qml/FileListPage.qml",
    "qml/RenameField.qml",
    "qml/PillButton.qml",
    "qml/ClashDialog.qml",
    "qml/EmptyTrashDialog.qml",
    "qml/ReportDialog.qml",
    "qml/UpdateDialog.qml",
    "qml/TrashBar.qml",
    "qml/JobsPopup.qml",
    "qml/DragSource.qml",
    "qml/FolderDrop.qml",
    "qml/SearchOverlay.qml",
    "qml/PeekOverlay.qml",
    "qml/PeekPdf.qml",
    "qml/TidyDialog.qml",
    "qml/TipScene.qml",
    "qml/TipsDialog.qml",
    "qml/SelectMatchingDialog.qml",
    "qml/AdminBar.qml",
    "qml/ArchivePage.qml",
    "qml/ColumnView.qml",
    "qml/CommandPalette.qml",
    "qml/RightPane.qml",
    "qml/PaneHeader.qml",
    "qml/MiniFolder.qml",
    "qml/WorkspaceDialog.qml",
    "qml/WorkspacePage.qml",
    "qml/FolderStyleDialog.qml",
    "qml/MenuPopup.qml",
    "qml/FxShadow.qml",
    "qml/FxBlur.qml",
    "qml/SymbolFolder.qml",
    "qml/TickBox.qml",
    "qml/OptionalCard.qml",
    "qml/SmartSearchOptions.qml",
    "qml/CleanPage.qml",
    "qml/InstalledPage.qml",
    "qml/AboutPage.qml",
    "qml/AgentsPage.qml",
    "qml/MarkdownPage.qml",
    "qml/BookmarksPage.qml",
    "qml/ShelfWindow.qml",
    "qml/AddLinkDialog.qml",
    "qml/BookmarkDialog.qml",
    "qml/CollectionDialog.qml",
    "qml/StopServerDialog.qml",
    "qml/WelcomeDialog.qml",
    "qml/WhatsNewDialog.qml",
    "qml/CloudBadge.qml",
    "qml/CloudFlyout.qml",
    "qml/CloudPrefs.qml",
    "qml/CloudPage.qml",
    "qml/CloudAccountDialog.qml",
    "qml/CloudFoldersDialog.qml",
    "qml/CloudShareDialog.qml",
    "qml/CloudAccessDialog.qml",
    "qml/CloudVersionsDialog.qml",
    "qml/CloudDeletionsDialog.qml",
    "qml/CloudSignOutDialog.qml",
    "qml/CloudLibrariesDialog.qml",
];

fn main() {
    // Theme.qml holds the colour tokens (DESIGN.md §3.6) as a singleton.
    let files = QML_FILES.iter().map(|path| {
        let file = QmlFile::from(*path);
        if path.ends_with("Theme.qml") {
            file.singleton(true)
        } else {
            file
        }
    });
    let builder =
        CxxQtBuilder::new_qml_module(QmlModule::new("dev.steward.files").qml_files(files))
            .qt_module("Quick")
            .qrc("qml/icons.qrc")
            // Qt 6.5+ effects, outside the QML module (see qml/fx.qrc).
            .qrc("qml/fx.qrc")
            .qrc("qml/local.qrc")
            .qrc("qml/brand.qrc")
            .files(["src/bridge.rs", "src/rows.rs"]);
    // The QML profiler switch (P14-T69) is built only with the `observe`
    // feature, never in release packages.
    let observe = env::var_os("CARGO_FEATURE_OBSERVE").is_some();
    let builder = if observe {
        builder.files(["src/profiling.rs"])
    } else {
        builder
    };
    // Pivot inside Steward (PV3): its QML layer only with the feature, so a
    // build without Pivot never loads the Pivot.Ui module.
    let builder = if env::var_os("CARGO_FEATURE_PIVOT").is_some() {
        builder.qrc("qml/pivot.qrc")
    } else {
        builder
    };
    // SAFETY: `cc_builder` is unsafe because changing compiler flags could
    // make the generated code unsound. We only add an include folder and our
    // own source files (the clipboard and, with `observe`, the QML profiling
    // helper); no flags change.
    #[allow(unsafe_code)]
    let builder = unsafe {
        builder.cc_builder(move |cc| {
            cc.include("cpp");
            cc.file("cpp/clipboard.cpp");
            if observe {
                cc.file("cpp/profiling.cpp");
            }
        })
    };
    builder.build();
    println!("cargo:rerun-if-changed=cpp");

    // Development and test builds load the settings schema from OUT_DIR, so
    // nothing has to be installed system-wide (see src/settings.rs).
    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR is set by cargo"));
    let manifest_dir =
        PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR is set by cargo"));
    let schema = manifest_dir.join("../../data/io.github.m_umair_khan_dev.steward.gschema.xml");
    println!("cargo:rerun-if-changed={}", schema.display());
    let schema_out = out_dir.join("schemas");
    fs::create_dir_all(&schema_out).expect("create OUT_DIR/schemas");
    fs::copy(
        &schema,
        schema_out.join("io.github.m_umair_khan_dev.steward.gschema.xml"),
    )
    .expect("copy schema");
    let status = Command::new("glib-compile-schemas")
        .arg("--strict")
        .arg(&schema_out)
        .status()
        .expect("run glib-compile-schemas");
    assert!(status.success(), "glib-compile-schemas failed");

    // Icons as text, for recolouring them on Qt 6.4 (src/icons.rs).
    let icons_dir = manifest_dir.join("qml/icons");
    println!("cargo:rerun-if-changed={}", icons_dir.display());
    let mut names: Vec<String> = fs::read_dir(&icons_dir)
        .expect("qml/icons")
        .flatten()
        .filter_map(|e| {
            e.file_name()
                .to_str()?
                .strip_suffix(".svg")
                .map(str::to_string)
        })
        .collect();
    names.sort();
    let table: String = names
        .iter()
        .map(|n| {
            format!(
                "    ({n:?}, include_str!({:?})),\n",
                icons_dir.join(format!("{n}.svg")).display().to_string()
            )
        })
        .collect();
    fs::write(
        out_dir.join("icons.rs"),
        format!("pub const ICONS: &[(&str, &str)] = &[\n{table}];\n"),
    )
    .expect("write icons.rs");

    // Translations (P6-T04): po/<lang>.po -> OUT_DIR/locale/<lang>/LC_MESSAGES/steward.mo
    // for development and test builds (installed builds use /usr/share/locale).
    let po = manifest_dir.join("../../po");
    println!("cargo:rerun-if-changed={}", po.display());
    for entry in fs::read_dir(&po).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.extension().is_none_or(|e| e != "po") {
            continue;
        }
        println!("cargo:rerun-if-changed={}", path.display());
        let lang = path
            .file_stem()
            .expect("a po file has a name")
            .to_string_lossy()
            .into_owned();
        let dir = out_dir.join("locale").join(&lang).join("LC_MESSAGES");
        fs::create_dir_all(&dir).expect("create the locale folder");
        let status = Command::new("msgfmt")
            .arg("--check")
            .arg("-o")
            .arg(dir.join("steward.mo"))
            .arg(&path)
            .status()
            .expect("run msgfmt");
        assert!(status.success(), "msgfmt failed for {}", path.display());
    }

    // Every version's release notes, newest first, for Preferences › What's
    // New (P11-T33): site/src/content/changelog/<version>.md, the same files
    // as the website's changelog and the What's New dialog.
    let changelog = manifest_dir.join("../../site/src/content/changelog");
    println!("cargo:rerun-if-changed={}", changelog.display());
    let mut notes: Vec<(Vec<u64>, PathBuf)> = fs::read_dir(&changelog)
        .expect("read the changelog folder")
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|e| e == "md"))
        .map(|path| {
            let stem = path
                .file_stem()
                .expect("a note has a name")
                .to_string_lossy();
            let version = stem.split('.').map(|n| n.parse().unwrap_or(0)).collect();
            (version, path)
        })
        .collect();
    notes.sort_by(|a, b| b.0.cmp(&a.0));
    let list: String = notes
        .iter()
        .map(|(_, path)| {
            println!("cargo:rerun-if-changed={}", path.display());
            format!("    include_str!({:?}),\n", path.display().to_string())
        })
        .collect();
    fs::write(
        out_dir.join("releases.rs"),
        format!("pub const RELEASES: &[&str] = &[\n{list}];\n"),
    )
    .expect("write releases.rs");
}
