// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import QtQuick.Controls.Basic

// Look Inside (P11-T48): an archive's folders and files, without
// unpacking it. The path inside goes across the top; double-click (or
// Return) a folder to go in, a file to open a copy. Extract All unpacks
// everything beside the archive.
Rectangle {
    id: root
    property var model: ({ name: "", crumbs: [], items: [] })
    color: Theme.pane
    Accessible.role: Accessible.Pane
    Accessible.name: root.model.name || ""

    Row {
        id: heading
        x: 40; y: 28
        spacing: 12
        Icon { anchors.verticalCenter: parent.verticalCenter; name: "box"; size: 28; color: Theme.accentText }
        Text {
            anchors.verticalCenter: parent.verticalCenter
            width: Math.min(implicitWidth, root.width - 80 - 40 - extractAll.width - 24)
            text: root.model.name || ""
            elide: Text.ElideMiddle
            color: Theme.ink; font.pixelSize: Theme.px(30); font.weight: Font.Bold
            Accessible.role: Accessible.Heading; Accessible.name: text
        }
    }
    PillButton {
        id: extractAll
        anchors.right: parent.right; anchors.rightMargin: 40
        anchors.verticalCenter: heading.verticalCenter
        text: p.t("Extract All")
        onClicked: p.activate("win.archive-extract-all", "")
    }

    // Where inside the archive: the archive's name, then each folder.
    Row {
        id: crumbs
        x: 40
        anchors.top: heading.bottom; anchors.topMargin: 14
        spacing: 2
        Accessible.role: Accessible.Grouping
        Accessible.name: p.t("Inside the archive")
        Repeater {
            model: root.model.crumbs || []
            delegate: Row {
                id: crumb
                required property var modelData
                required property int index
                readonly property bool last: index === (root.model.crumbs || []).length - 1
                spacing: 2
                Text {
                    visible: crumb.index > 0
                    text: "›"
                    color: Theme.faint
                    font.pixelSize: Theme.px(14)
                    anchors.verticalCenter: parent.verticalCenter
                }
                Text {
                    text: crumb.modelData.name
                    color: crumb.last ? Theme.ink : Theme.muted
                    font.pixelSize: Theme.px(14)
                    font.weight: crumb.last ? Font.Bold : Font.Normal
                    leftPadding: 4; rightPadding: 4
                    anchors.verticalCenter: parent.verticalCenter
                    Accessible.role: Accessible.Button
                    Accessible.name: text
                    Accessible.onPressAction: p.activate("win.archive-go", crumb.modelData.path)
                    TapHandler { onTapped: p.activate("win.archive-go", crumb.modelData.path) }
                }
            }
        }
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
        anchors.top: crumbs.bottom; anchors.topMargin: 14
        anchors.bottom: parent.bottom
        width: parent.width - 48
        clip: true
        spacing: 2
        focus: root.visible
        keyNavigationEnabled: true
        model: root.model.items || []
        Accessible.role: Accessible.List
        Accessible.name: p.t("Inside ") + (root.model.name || "")
        ScrollBar.vertical: ScrollBar {}
        Keys.onReturnPressed: if (currentItem) p.activate("win.archive-open-entry", currentItem.modelData.path)
        Keys.onPressed: event => {
            if (event.key === Qt.Key_Backspace) { up(); event.accepted = true }
        }
        function up() {
            const c = root.model.crumbs || []
            if (c.length > 1)
                p.activate("win.archive-go", c[c.length - 2].path)
        }
        highlight: Rectangle { radius: 10; color: Theme.alpha(Theme.accent, 0.12) }
        highlightMoveDuration: 0
        delegate: Rectangle {
            id: row
            required property var modelData
            required property int index
            width: list.width
            height: 44
            radius: 10
            color: rowHover.hovered ? Theme.hover : "transparent"
            Accessible.role: Accessible.ListItem
            Accessible.name: modelData.name
            Accessible.onPressAction: p.activate("win.archive-open-entry", row.modelData.path)
            Icon { x: 12; anchors.verticalCenter: parent.verticalCenter; size: 22; color: Theme.accentText
                   name: row.modelData.dir ? "folder" : "document" }
            Text {
                x: 48
                width: parent.width - 48 - tail.width - 16
                anchors.verticalCenter: parent.verticalCenter
                text: row.modelData.name
                elide: Text.ElideMiddle
                color: Theme.ink; font.pixelSize: Theme.px(14)
            }
            Row {
                id: tail
                anchors.right: parent.right; anchors.rightMargin: 12
                anchors.verticalCenter: parent.verticalCenter
                spacing: 18
                Text { anchors.verticalCenter: parent.verticalCenter; text: row.modelData.size; color: Theme.faint; font.pixelSize: Theme.px(12) }
                Text { anchors.verticalCenter: parent.verticalCenter; text: row.modelData.when; color: Theme.faint; font.pixelSize: Theme.px(12) }
            }
            HoverHandler { id: rowHover }
            TapHandler {
                onTapped: list.currentIndex = row.index
                onDoubleTapped: p.activate("win.archive-open-entry", row.modelData.path)
            }
        }
        // Each folder starts at its first row.
        onModelChanged: currentIndex = 0
    }
}
