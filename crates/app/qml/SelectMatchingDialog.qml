// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import QtQuick.Controls.Basic

// Select Matching… (P11-T44, Ctrl+Shift+S): a name pattern such as *.jpg,
// several separated by commas, or a word in the name.
Sheet {
    id: root
    property var info: ({ pattern: "", error: "" })
    title: p.t("Select Matching")
    cardWidth: 440
    initialFocus: field
    onVisibleChanged: if (visible) { field.text = info.pattern || ""; field.selectAll() }
    function run() { if (field.text.trim() !== "") p.activate("win.select-matching", field.text) }

    Column {
        width: parent.width
        spacing: 10
        TextField {
            id: field
            width: parent.width
            placeholderText: p.t("e.g. *.jpg, *.png or report")
            Accessible.name: p.t("Pattern")
            color: Theme.ink
            background: Rectangle { radius: 9; color: Theme.pane; border.color: field.activeFocus ? Theme.accent : Theme.controlEdge }
            onAccepted: root.run()
            Keys.onEscapePressed: root.close()
        }
        Text {
            width: parent.width
            wrapMode: Text.WordWrap
            text: root.info.error || p.t("* stands for any characters and ? for one. A word alone matches names that contain it.")
            color: root.info.error ? Theme.dangerText : Theme.muted
            font.pixelSize: Theme.px(13)
            Accessible.role: Accessible.StaticText
            Accessible.name: text
        }
        Row {
            anchors.right: parent.right
            spacing: 8
            PillButton { text: p.t("Cancel"); onClicked: root.close() }
            PillButton { text: p.t("Select"); primary: true; onClicked: root.run() }
        }
    }
}
