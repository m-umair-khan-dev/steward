// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick

// Large deletion (plan §4.5): many items deleted on one side at once wait
// for the user. Deleting sends local copies to the Trash; restoring puts
// everything back where it was deleted.
Sheet {
    id: root
    property var info: ({ account: null })
    readonly property var held: info.account && info.account.status ? (info.account.status.heldDeletions || [0, 0]) : [0, 0]
    title: p.t("Many Deletions")
    cardWidth: 480
    Column {
        width: parent.width
        spacing: 12
        Text { visible: root.held[0] > 0; width: parent.width; wrapMode: Text.WordWrap; color: Theme.ink; font.pixelSize: Theme.px(14)
               text: root.held[0] + p.t(" items were deleted in OneDrive. Delete them on this computer too? They go to the Trash.") }
        Text { visible: root.held[1] > 0; width: parent.width; wrapMode: Text.WordWrap; color: Theme.ink; font.pixelSize: Theme.px(14)
               text: root.held[1] + p.t(" items were deleted on this computer. Delete them in OneDrive too? OneDrive keeps them in its recycle bin.") }
        // Which ones: the answer is for these alone.
        Rectangle {
            width: parent.width
            height: Math.min(180, names.contentHeight + 16)
            radius: 8
            color: Theme.sunken
            visible: names.count > 0
            ListView {
                id: names
                anchors.fill: parent
                anchors.margins: 8
                clip: true
                boundsBehavior: Flickable.StopAtBounds
                Accessible.role: Accessible.List
                Accessible.name: p.t("Deleted items")
                model: {
                    const list = root.info.account && root.info.account.status ? (root.info.account.status.heldList || []) : []
                    return root.held[0] + root.held[1] > list.length ? list.concat("…") : list
                }
                delegate: Text {
                    required property string modelData
                    width: ListView.view.width
                    text: modelData
                    textFormat: Text.PlainText
                    elide: Text.ElideMiddle
                    color: Theme.muted
                    font.pixelSize: Theme.px(12)
                    lineHeight: 1.3
                }
            }
        }
        Row {
            anchors.right: parent.right
            spacing: 8
            PillButton { text: p.t("Restore Them"); onClicked: p.activate("win.cloud-deletions", root.info.account.id + "|restore") }
            PillButton { text: p.t("Delete"); destructive: true; onClicked: p.activate("win.cloud-deletions", root.info.account.id + "|delete") }
        }
    }
}
