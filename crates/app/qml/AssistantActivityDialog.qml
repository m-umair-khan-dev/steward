// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick

// Assistant activity (P13-T08): every request that came through
// "steward mcp", allowed or refused, and every plan, newest first.
Sheet {
    id: root
    property var info: ({ rows: [] })
    title: p.t("Assistant Activity")
    cardWidth: 640
    Column {
        width: parent.width
        spacing: 12
        Text {
            visible: (root.info.rows || []).length === 0
            width: parent.width
            wrapMode: Text.WordWrap
            text: p.t("No assistant has asked for anything yet.")
            color: Theme.muted
            font.pixelSize: Theme.px(13)
        }
        ListView {
            id: activityList
            width: parent.width
            height: Math.min(contentHeight, 360)
            clip: true
            interactive: contentHeight > height
            model: root.info.rows || []
            Accessible.role: Accessible.List
            Accessible.name: p.t("Assistant Activity")
            delegate: Item {
                id: activityRow
                required property var modelData
                width: activityList.width
                height: 40
                Accessible.role: Accessible.ListItem
                Accessible.name: modelData.label + " " + modelData.tool + " " + modelData.path
                                 + (modelData.reason ? " (" + modelData.reason + ")" : "")
                Rectangle {
                    width: 8; height: 8; radius: 4
                    anchors.verticalCenter: parent.verticalCenter
                    color: activityRow.modelData.outcome === "refused" || activityRow.modelData.outcome === "declined"
                           ? Theme.danger : Theme.accent
                }
                Column {
                    x: 18
                    anchors.verticalCenter: parent.verticalCenter
                    width: parent.width - 18
                    Text {
                        width: parent.width
                        elide: Text.ElideMiddle
                        text: activityRow.modelData.label + " · " + activityRow.modelData.tool
                              + (activityRow.modelData.path ? " · " + activityRow.modelData.path : "")
                        color: Theme.ink; font.pixelSize: Theme.px(13)
                    }
                    Text {
                        width: parent.width
                        elide: Text.ElideRight
                        text: activityRow.modelData.time + (activityRow.modelData.reason ? " · " + activityRow.modelData.reason : "")
                        color: Theme.muted; font.pixelSize: Theme.px(11)
                    }
                }
            }
        }
        Row {
            anchors.right: parent.right
            PillButton { text: p.t("Close"); primary: true; onClicked: root.close() }
        }
    }
}
