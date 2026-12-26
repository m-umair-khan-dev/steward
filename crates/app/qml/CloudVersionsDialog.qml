// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import QtQuick.Controls.Basic

// Version history (plan §4.5): earlier versions kept by OneDrive; download
// one (to Downloads) or restore it (OneDrive keeps the current one as a
// version too, so a restore can itself be undone from here).
Sheet {
    id: root
    property var info: ({ path: "", name: "" })
    property var cloud: ({ versions: null })
    readonly property var list: cloud.versions ? (cloud.versions.value || []) : null
    title: p.t("Version History")
    cardWidth: 540
    function size(n) { return n > 1048576 ? (n / 1048576).toFixed(1) + " MB" : Math.max(1, Math.round(n / 1024)) + " KB" }
    function date(s) { return s ? new Date(s).toLocaleString(Qt.locale(), Locale.ShortFormat) : "" }
    Column {
        width: parent.width
        spacing: 8
        Text { text: root.info.name || ""; color: Theme.muted; font.pixelSize: Theme.px(13) }
        Text { visible: root.list === null; text: p.t("Loading…"); color: Theme.muted }
        Repeater {
            model: root.list || []
            delegate: Item {
                id: row
                required property var modelData
                required property int index
                width: parent.width; height: 44
                Column {
                    anchors.verticalCenter: parent.verticalCenter
                    width: parent.width - 220
                    Text { text: root.date(row.modelData.lastModifiedDateTime) + (row.index === 0 ? p.t(" (current)") : "")
                           color: Theme.ink; font.pixelSize: Theme.px(13) }
                    Text { text: root.size(row.modelData.size || 0) + " · " + (((row.modelData.lastModifiedBy || {}).user || {}).displayName || "")
                           color: Theme.muted; font.pixelSize: Theme.px(11) }
                }
                Row {
                    anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter
                    spacing: 6
                    PillButton { text: p.t("Download"); onClicked: p.activate("win.cloud-version-download", root.info.path + "|" + row.modelData.id) }
                    PillButton { visible: row.index > 0; text: p.t("Restore")
                                 onClicked: p.activate("win.cloud-version-restore", root.info.path + "|" + row.modelData.id) }
                }
            }
        }
        Row {
            anchors.right: parent.right
            PillButton { text: p.t("Close"); primary: true; onClicked: root.close() }
        }
    }
}
