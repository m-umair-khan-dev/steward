// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import QtQuick.Controls.Basic

// SharePoint libraries (plan §4.5, Phase 12.7): document libraries of the
// sites the user follows; add one to sync it like a drive.
Sheet {
    id: root
    property var info: ({ account: null })
    property var cloud: ({ libraries: null, accounts: [] })
    readonly property var list: cloud.libraries || null
    title: p.t("SharePoint Libraries")
    cardWidth: 520
    function added(drive) { return (root.cloud.accounts || []).some(a => a.id === root.info.account.id + ":" + drive) }
    Column {
        width: parent.width
        spacing: 8
        Text { width: parent.width; wrapMode: Text.WordWrap; color: Theme.muted; font.pixelSize: Theme.px(12)
               text: p.t("Libraries of the SharePoint sites you follow. Follow a site on the web to see it here.") }
        Text { visible: root.list === null; text: p.t("Loading…"); color: Theme.muted }
        Text { visible: root.list !== null && root.list.length === 0; text: p.t("No libraries found."); color: Theme.ink }
        Repeater {
            model: root.list || []
            delegate: Item {
                id: row
                required property var modelData
                width: parent.width; height: 44
                Icon { anchors.verticalCenter: parent.verticalCenter; name: "building"; size: 18; color: Theme.accentText }
                Column {
                    x: 28; anchors.verticalCenter: parent.verticalCenter
                    width: parent.width - 140
                    Text { text: row.modelData.name; color: Theme.ink; font.pixelSize: Theme.px(14) }
                    Text { text: row.modelData.site || ""; color: Theme.muted; font.pixelSize: Theme.px(11) }
                }
                PillButton { anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter
                             enabled: !root.added(row.modelData.drive)
                             text: root.added(row.modelData.drive) ? p.t("Added") : p.t("Add")
                             onClicked: p.activate("win.cloud-library-add", JSON.stringify({ account: root.info.account.id,
                                                    drive: row.modelData.drive, name: (row.modelData.site ? row.modelData.site + " - " : "") + row.modelData.name })) }
            }
        }
        Row {
            anchors.right: parent.right
            PillButton { text: p.t("Close"); primary: true; onClicked: root.close() }
        }
    }
}
