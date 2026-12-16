// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import QtQuick.Controls.Basic

// The icon rail shown while the sidebar is collapsed (DESIGN.md §3.3).
// Pointing at it slides the full sidebar over the content (Main.qml).
Rectangle {
    id: root
    property var model: ({ entries: [], selected: "" })
    signal expand()
    signal hoveredChanged_(bool hovered)

    width: 58
    radius: 16
    color: Theme.sidebar
    border.color: Theme.line
    Accessible.role: Accessible.Grouping
    Accessible.name: p.t("Sidebar rail")

    HoverHandler { onHoveredChanged: root.hoveredChanged_(hovered) }

    Column {
        anchors.horizontalCenter: parent.horizontalCenter
        y: 14
        spacing: 6
        Image {
            width: 34; height: 34
            anchors.horizontalCenter: parent.horizontalCenter
            source: "qrc:/brand/app.svg"
            sourceSize: Qt.size(Math.ceil(width * Math.max(2, Screen.devicePixelRatio)), Math.ceil(height * Math.max(2, Screen.devicePixelRatio)))
            smooth: true
            Accessible.role: Accessible.Button
            Accessible.name: p.t("Expand sidebar")
            Accessible.onPressAction: root.expand()
            TapHandler { onTapped: root.expand() }
            // The logo opens the sidebar again; say so (issue #4).
            HoverHandler { id: logoHover; cursorShape: Qt.PointingHandCursor }
            ToolTip.visible: logoHover.hovered
            ToolTip.delay: 500
            ToolTip.text: p.t("Expand sidebar")
        }
        Item { width: 1; height: 10 }
        Repeater {
            model: root.model.entries || []
            delegate: IconButton {
                required property var modelData
                anchors.horizontalCenter: parent.horizontalCenter
                width: 40; height: 40; radius: 10
                flat: true
                icon: modelData.icon
                label: modelData.label
                color: root.model.selected === modelData.key ? Theme.alpha(Theme.accent, 0.16)
                                                               : (hovered ? Theme.hover : "transparent")
                property bool hovered: false
                onClicked: p.activate("win.go-to", modelData.path)
            }
        }
    }
    IconButton {
        anchors.bottom: parent.bottom; anchors.bottomMargin: 12
        anchors.horizontalCenter: parent.horizontalCenter
        flat: true; icon: "computer"; label: p.t("Computer")
        onClicked: p.activate("win.go-to", "/")
    }
}
