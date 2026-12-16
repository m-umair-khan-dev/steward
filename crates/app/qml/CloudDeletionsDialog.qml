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
        Text { visible: root.held[0] > 0; width: parent.width; wrapMode: Text.WordWrap; color: Theme.ink; font.pixelSize: 14
               text: root.held[0] + p.t(" items were deleted in OneDrive. Delete them on this computer too? They go to the Trash.") }
        Text { visible: root.held[1] > 0; width: parent.width; wrapMode: Text.WordWrap; color: Theme.ink; font.pixelSize: 14
               text: root.held[1] + p.t(" items were deleted on this computer. Delete them in OneDrive too? OneDrive keeps them in its recycle bin.") }
        Row {
            anchors.right: parent.right
            spacing: 8
            PillButton { text: p.t("Restore Them"); onClicked: p.activate("win.cloud-deletions", root.info.account.id + "|restore") }
            PillButton { text: p.t("Delete"); destructive: true; onClicked: p.activate("win.cloud-deletions", root.info.account.id + "|delete") }
        }
    }
}
