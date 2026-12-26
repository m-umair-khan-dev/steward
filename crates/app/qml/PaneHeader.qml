// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick

// A pane's header in dual pane: folder icon, the last few path segments,
// the selection summary, and an accent line under the active pane. The
// second pane's header also has a close button (P14-T51): F3 alone was not
// enough for someone who opened two panes by accident.
Rectangle {
    id: root
    property var crumbs: []
    property string summary: ""
    property bool active: false
    property bool closable: false
    signal crumb(string path)
    signal close()
    height: 50
    color: Theme.pane
    Accessible.role: Accessible.Grouping
    Accessible.name: active ? p.t("Active pane") : p.t("Pane")

    Icon { x: 18; anchors.verticalCenter: parent.verticalCenter; name: "folder"; size: 20; color: Theme.deep("folders") }
    Row {
        x: 48
        anchors.verticalCenter: parent.verticalCenter
        width: parent.width - x - summaryText.implicitWidth - 34 - (closable ? closeButton.width + 4 : 0)
        clip: true
        spacing: 4
        Repeater {
            model: root.crumbs
            delegate: Row {
                required property var modelData
                required property int index
                spacing: 4
                Text { visible: parent.index > 0; text: "›"; color: Theme.faint; font.pixelSize: Theme.px(15) }
                Text {
                    text: parent.modelData.label
                    color: parent.index === root.crumbs.length - 1 ? Theme.ink : Theme.muted
                    font.pixelSize: Theme.px(15)
                    font.weight: parent.index === root.crumbs.length - 1 ? Font.Bold : Font.Normal
                    MouseArea { anchors.fill: parent; onClicked: root.crumb(parent.parent.modelData.path) }
                }
            }
        }
    }
    Text {
        id: summaryText
        anchors.right: root.closable ? closeButton.left : parent.right
        anchors.rightMargin: root.closable ? 4 : 18
        anchors.verticalCenter: parent.verticalCenter
        text: root.summary
        color: Theme.muted; font.pixelSize: Theme.px(13)
    }
    IconButton {
        id: closeButton
        visible: root.closable
        width: 30; height: 30; flat: true
        anchors.right: parent.right; anchors.rightMargin: 10
        anchors.verticalCenter: parent.verticalCenter
        icon: "close"; label: p.t("Close Second Pane")
        tip: p.t("Close Second Pane (F3)")
        onClicked: root.close()
    }
    Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: root.active ? 3 : 1
                color: root.active ? Theme.accent : Theme.line }
}
