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
    // Said under the field as it is typed, instead of after the dialog has
    // closed (UX_GUIDELINES T27).
    readonly property string problem: name.text.indexOf("/") >= 0 ? p.t("A name can't contain “/”") : ""
    readonly property bool ready: name.text.trim() !== "" && problem === ""
    function save() { if (ready) p.activate("win.compress", name.text.trim() + root.ending) }

    Column {
        width: parent.width
        spacing: 14
        Text { width: parent.width; text: root.info.what || ""; color: Theme.muted; font.pixelSize: Theme.px(13)
               elide: Text.ElideMiddle }
        TextField {
            id: name
            width: parent.width
            Accessible.name: p.t("Archive name")
            Accessible.description: root.problem
            color: Theme.ink
            font.pixelSize: Theme.textBody
            background: Rectangle {
                radius: Theme.radiusMedium; color: Theme.pane; border.width: name.activeFocus || root.problem !== "" ? 2 : 1
                border.color: root.problem !== "" ? Theme.danger : name.activeFocus ? Theme.accent : Theme.controlEdge
            }
            onAccepted: root.save()
        }
        Text {
            width: parent.width
            visible: root.problem !== ""
            text: root.problem
            color: Theme.dangerText
            font.pixelSize: Theme.textBody
            wrapMode: Text.Wrap
            Accessible.role: Accessible.AlertMessage
            Accessible.name: text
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
            PillButton { text: p.t("Create Archive"); primary: true; enabled: root.ready; onClicked: root.save() }
        }
    }
}
