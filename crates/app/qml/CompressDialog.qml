// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import QtQuick.Controls.Basic

// Compress… (P11-T36): the archive's name and format; it is made beside
// the selection.
Sheet {
    id: root
    property var info: ({ name: "", what: "", formats: [] })
    property string ending: ".zip"
    title: p.t("Compress")
    cardWidth: 460
    onVisibleChanged: if (visible) { name.text = root.info.name || ""; name.selectAll(); name.forceActiveFocus() }
    function save() { if (name.text.trim() !== "") p.activate("win.compress", name.text.trim() + root.ending) }

    Column {
        width: parent.width
        spacing: 14
        Text { width: parent.width; text: root.info.what || ""; color: Theme.muted; font.pixelSize: 13
               elide: Text.ElideMiddle }
        TextField {
            id: name
            width: parent.width
            Accessible.name: p.t("Archive name")
            color: Theme.ink
            background: Rectangle { radius: 9; color: Theme.pane; border.color: name.activeFocus ? Theme.accent : Theme.line }
            onAccepted: root.save()
        }
        Segmented {
            name: p.t("Archive format")
            current: root.ending
            options: (root.info.formats || []).map(f => ({ id: f, label: f, a11y: f }))
            onPicked: id => root.ending = id
        }
        Row {
            anchors.right: parent.right
            spacing: 8
            PillButton { text: p.t("Cancel"); onClicked: root.close() }
            PillButton { text: p.t("Create Archive"); primary: true; onClicked: root.save() }
        }
    }
}
