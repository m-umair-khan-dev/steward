// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick

// Delete Permanently (P11-T39, Shift+Delete): always asks, as Empty Trash does.
Sheet {
    id: root
    property var info: ({ what: "" })
    title: p.t("Delete Permanently?")
    cardWidth: 420
    Column {
        width: parent.width
        spacing: 16
        Text {
            width: parent.width
            wrapMode: Text.WordWrap
            text: (root.info.what || "") + p.t(" will be deleted for good, without going to the Trash. This cannot be undone.")
            color: Theme.ink
            font.pixelSize: Theme.px(14)
        }
        Row {
            anchors.right: parent.right
            spacing: 8
            PillButton { text: p.t("Cancel"); onClicked: root.close() }
            PillButton { text: p.t("Delete"); destructive: true; onClicked: p.activate("win.delete-confirm", "") }
        }
    }
}
