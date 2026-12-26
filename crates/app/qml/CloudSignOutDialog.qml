// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick

// Sign out: the sign-in is removed from the keyring and syncing stops.
// Files already on this computer stay unless the user asks (then: Trash).
Sheet {
    id: root
    property var info: ({ account: null })
    property bool removeFiles: false
    title: p.t("Sign Out of OneDrive?")
    cardWidth: 460
    onVisibleChanged: if (visible) removeFiles = false
    Column {
        width: parent.width
        spacing: 12
        Text { width: parent.width; wrapMode: Text.WordWrap; color: Theme.ink; font.pixelSize: Theme.px(14)
               text: (root.info.account ? root.info.account.name : "") + p.t(" stops syncing. Your files stay in OneDrive.") }
        Row {
            spacing: 10
            visible: !!root.info.account && root.info.account.mode !== "browse"
            TickBox { id: tick; checked: root.removeFiles; label: p.t("Also move the files on this computer to the Trash")
                      onToggled: root.removeFiles = !root.removeFiles }
            Text { anchors.verticalCenter: parent.verticalCenter; text: tick.label; color: Theme.ink; font.pixelSize: Theme.px(13) }
        }
        Row {
            anchors.right: parent.right
            spacing: 8
            PillButton { text: p.t("Cancel"); onClicked: root.close() }
            PillButton { text: p.t("Sign Out"); destructive: true
                         onClicked: p.activate("win.cloud-signout", JSON.stringify({ id: root.info.account.id, removeFiles: root.removeFiles })) }
        }
    }
}
