// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import QtQuick.Controls.Basic

// Customise Toolbar (UX_GUIDELINES T36): which optional buttons the toolbar
// shows. Switches, not dragging, so it works from the keyboard and with a
// screen reader; whatever is hidden stays in the menus and keeps its key.
Sheet {
    id: root
    property var prefs: ({})
    readonly property var shown: root.prefs.toolbar || []
    title: p.t("Customise Toolbar")
    cardWidth: 440

    readonly property var items: [
        { id: "new-folder", icon: "folder-plus", label: p.t("New Folder") },
        { id: "search", icon: "search", label: p.t("Find Anything") },
        { id: "dual-pane", icon: "columns", label: p.t("Two Panes") },
        { id: "show-hidden", icon: "eye", label: p.t("Show Hidden Files") },
        { id: "terminal", icon: "terminal", label: p.t("Open in Terminal") },
        { id: "group", icon: "list", label: p.t("Group By") },
        { id: "view", icon: "grid", label: p.t("View") },
        { id: "sort", icon: "sort", label: p.t("Sort and Size") },
        { id: "preview", icon: "preview", label: p.t("Preview Pane") },
        { id: "filter", icon: "search", label: p.t("Filter This Folder") }
    ]

    Column {
        width: parent.width
        spacing: Theme.space2
        Text {
            width: parent.width
            wrapMode: Text.WordWrap
            color: Theme.muted
            font.pixelSize: Theme.textBody
            text: p.t("Choose the buttons at the top of the window. Hidden ones stay in the menus.")
        }
        Repeater {
            model: root.items
            delegate: Item {
                id: row
                required property var modelData
                readonly property bool on: root.shown.indexOf(modelData.id) >= 0
                width: parent.width
                height: 40
                Icon {
                    anchors.verticalCenter: parent.verticalCenter
                    name: row.modelData.icon; size: 18; color: Theme.muted
                }
                Text {
                    x: 30
                    anchors.verticalCenter: parent.verticalCenter
                    text: row.modelData.label
                    // The switch carries the name; read once, not twice.
                    Accessible.ignored: true
                    color: Theme.ink
                    font.pixelSize: Theme.textBodyLarge
                }
                Switch {
                    anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter
                    checked: row.on
                    Accessible.name: row.modelData.label
                    // Any change (a click, Space, an accessibility Toggle);
                    // acts only on a real change.
                    onCheckedChanged: if (checked !== row.on) p.activate("win.toolbar-toggle", row.modelData.id)
                }
            }
        }
        Row {
            anchors.right: parent.right
            spacing: Theme.space2
            PillButton { text: p.t("Restore Defaults"); onClicked: p.activate("win.toolbar-reset", "") }
            PillButton { text: p.t("Done"); primary: true; onClicked: root.close() }
        }
    }
}
