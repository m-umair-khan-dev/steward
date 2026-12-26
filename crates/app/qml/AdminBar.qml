// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick

// Open as Administrator (P11-T51): shown above a folder opened with
// administrator rights. Changes here affect the whole computer; Steward's
// own file actions are off, and files open in their apps as administrator.
Rectangle {
    id: root
    property string folderUri: ""
    height: 54
    color: Theme.alpha(Theme.warning, 0.14)
    Accessible.role: Accessible.ToolBar
    Accessible.name: p.t("Administrator mode")

    Icon {
        id: mark
        x: 22
        anchors.verticalCenter: parent.verticalCenter
        name: "shield"; size: 20
        color: Theme.warning
    }
    Column {
        anchors.left: mark.right; anchors.leftMargin: 12
        anchors.right: leave.left; anchors.rightMargin: 12
        anchors.verticalCenter: parent.verticalCenter
        spacing: 2
        Text {
            width: parent.width
            text: p.t("Administrator")
            color: Theme.ink
            font.pixelSize: Theme.px(13); font.weight: Font.DemiBold
        }
        Text {
            width: parent.width
            elide: Text.ElideRight
            text: p.t("Changes here affect the whole computer. Open files to edit them with administrator rights.")
            color: Theme.muted
            font.pixelSize: Theme.px(12)
        }
    }
    PillButton {
        id: leave
        anchors.right: parent.right; anchors.rightMargin: 22
        anchors.verticalCenter: parent.verticalCenter
        text: p.t("Leave")
        // The same folder, as yourself.
        onClicked: p.activate("win.go-to", root.folderUri.replace(/^admin:\/\//, "file://"))
    }
}
