// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import QtQuick.Controls.Basic

// Manage access (plan §4.5): links and people that can open the item;
// remove each.
Sheet {
    id: root
    property var info: ({ path: "" })
    property var cloud: ({ permissions: null })
    readonly property var list: cloud.permissions ? (cloud.permissions.value || []).filter(x => (x.roles || []).indexOf("owner") < 0) : null
    title: p.t("Manage Access")
    cardWidth: 500
    function who(x) {
        if (x.link) return (x.link.scope === "organization" ? p.t("People in your organisation") : p.t("Anyone with the link"))
                           + " · " + ((x.link.type === "edit") ? p.t("can edit") : p.t("can view"))
        const g = x.grantedToV2 || x.grantedTo || {}
        const u = g.user || g.siteUser || {}
        return (u.displayName || u.email || p.t("Someone")) + " · " + ((x.roles || []).indexOf("write") >= 0 ? p.t("can edit") : p.t("can view"))
    }
    Column {
        width: parent.width
        spacing: 10
        Text { visible: root.list === null; text: p.t("Loading…"); color: Theme.muted }
        Text { visible: root.list !== null && root.list.length === 0; text: p.t("Only you can open it."); color: Theme.ink; font.pixelSize: Theme.px(14) }
        Repeater {
            model: root.list || []
            delegate: Item {
                id: row
                required property var modelData
                width: parent.width; height: 40
                Icon { anchors.verticalCenter: parent.verticalCenter; name: row.modelData.link ? "link" : "people"; size: 18; color: Theme.accentText }
                Text { x: 28; anchors.verticalCenter: parent.verticalCenter; width: parent.width - 130; elide: Text.ElideRight
                       text: root.who(row.modelData); color: Theme.ink; font.pixelSize: Theme.px(13) }
                PillButton { anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter; text: p.t("Remove")
                             onClicked: p.activate("win.cloud-access-remove", root.info.path + "|" + row.modelData.id) }
            }
        }
        Row {
            anchors.right: parent.right
            PillButton { text: p.t("Close"); primary: true; onClicked: root.close() }
        }
    }
}
