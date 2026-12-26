// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick

// A plan from an AI assistant (P13-T07): what it wants to change, in the
// folders the user marked "may change". Nothing moves until Approve; one
// Undo reverses every approved plan of the session.
Sheet {
    id: root
    property var info: ({ reason: "", changes: [], count: 0 })
    title: p.t("An assistant asks to make changes")
    cardWidth: 520
    Column {
        width: parent.width
        spacing: 12
        Text {
            width: parent.width
            wrapMode: Text.WordWrap
            visible: !!root.info.reason
            text: root.info.reason || ""
            color: Theme.ink
            font.pixelSize: Theme.px(14)
            Accessible.role: Accessible.StaticText
            Accessible.name: text
        }
        ListView {
            id: planList
            width: parent.width
            height: Math.min(contentHeight, 8 * 30)
            clip: true
            interactive: contentHeight > height
            model: root.info.changes || []
            Accessible.role: Accessible.List
            Accessible.name: p.t("Planned changes")
            delegate: Text {
                required property string modelData
                width: planList.width
                height: 30
                verticalAlignment: Text.AlignVCenter
                elide: Text.ElideMiddle
                text: "• " + modelData
                color: Theme.ink
                font.pixelSize: Theme.px(13)
                Accessible.role: Accessible.ListItem
                Accessible.name: modelData
            }
        }
        Text {
            width: parent.width
            wrapMode: Text.WordWrap
            text: p.t("Nothing changes until you approve. Deleting is never possible: items only go to the Trash, and Undo reverses this assistant’s changes.")
            color: Theme.muted
            font.pixelSize: Theme.px(12)
        }
        Row {
            anchors.right: parent.right
            spacing: 8
            PillButton { text: p.t("Decline"); onClicked: p.activate("win.assistant-decline", "") }
            PillButton { text: p.t("Approve"); primary: true; onClicked: p.activate("win.assistant-approve", "") }
        }
    }
}
