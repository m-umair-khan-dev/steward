// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import QtQuick.Controls.Basic

// Recent and Starred (P11-T40): one row per file or folder. Double-click
// (or Return) opens it; the buttons show it in its folder and star it.
Rectangle {
    id: root
    property var model: ({ title: "", items: [] })
    color: Theme.pane
    Accessible.role: Accessible.Pane
    Accessible.name: root.model.title || ""

    Text {
        id: heading
        x: 40; y: 28
        text: root.model.title || ""
        color: Theme.ink; font.pixelSize: Theme.px(30); font.weight: Font.Bold
        Accessible.role: Accessible.Heading; Accessible.name: text
    }
    Text {
        visible: (root.model.items || []).length === 0
        anchors.centerIn: parent
        width: Math.min(parent.width - 80, 420)
        horizontalAlignment: Text.AlignHCenter
        wrapMode: Text.WordWrap
        text: root.model.empty || ""
        color: Theme.muted; font.pixelSize: Theme.px(15)
    }
    ListView {
        id: list
        x: 24
        anchors.top: heading.bottom; anchors.topMargin: 18
        anchors.bottom: parent.bottom
        width: parent.width - 48
        clip: true
        spacing: 2
        model: root.model.items || []
        Accessible.role: Accessible.List
        Accessible.name: root.model.title || ""
        ScrollBar.vertical: ScrollBar {}
        delegate: Rectangle {
            id: row
            required property var modelData
            width: list.width
            height: 52
            radius: 10
            color: rowHover.hovered ? Theme.hover : "transparent"
            Accessible.role: Accessible.ListItem
            Accessible.name: modelData.name
            Accessible.onPressAction: p.activate("win.files-open", row.modelData.path)
            Icon { x: 12; anchors.verticalCenter: parent.verticalCenter; size: 24; color: Theme.accentText
                   name: row.modelData.folder ? "folder" : "document" }
            Column {
                x: 50
                width: parent.width - 50 - tail.width - 16
                anchors.verticalCenter: parent.verticalCenter
                Text { width: parent.width; text: row.modelData.name; elide: Text.ElideMiddle; color: Theme.ink; font.pixelSize: Theme.px(14) }
                Text { width: parent.width; text: row.modelData.where; elide: Text.ElideMiddle; color: Theme.muted; font.pixelSize: Theme.px(12) }
            }
            Row {
                id: tail
                anchors.right: parent.right; anchors.rightMargin: 8
                anchors.verticalCenter: parent.verticalCenter
                spacing: 10
                Text { anchors.verticalCenter: parent.verticalCenter; text: row.modelData.size; color: Theme.faint; font.pixelSize: Theme.px(12) }
                Text { anchors.verticalCenter: parent.verticalCenter; text: row.modelData.when; color: Theme.faint; font.pixelSize: Theme.px(12) }
                IconButton { width: 30; height: 30; iconSize: 15; flat: true; icon: "open"
                             label: p.t("Show in folder: ") + row.modelData.name
                             onClicked: p.activate("win.files-reveal", row.modelData.path) }
                IconButton { width: 30; height: 30; iconSize: 15; flat: true; icon: "star"
                             visible: !!row.modelData.starred
                             label: p.t("Unstar ") + row.modelData.name
                             onClicked: p.activate("win.unstar", row.modelData.path) }
            }
            HoverHandler { id: rowHover }
            TapHandler { onDoubleTapped: p.activate("win.files-open", row.modelData.path) }
        }
    }
}
