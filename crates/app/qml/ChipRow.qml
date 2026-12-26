// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick

// Kind chips with counts and the folder summary (DESIGN.md §3.3).
Item {
    id: root
    property var chips: []
    property string summary: ""
    height: chips.length ? 50 : 14

    // Chips scroll sideways when they do not fit next to the summary; a
    // fade marks each edge with more chips past it, and the mouse wheel
    // scrolls the row.
    Flickable {
        id: flick
        readonly property bool overflows: contentWidth > width + 1
        anchors.left: parent.left; anchors.leftMargin: 22
        width: Math.max(0, parent.width - 22 - summaryText.implicitWidth - 44)
        // Right to left the first chips are on the right: start scrolled there.
        readonly property bool rtl: LayoutMirroring.enabled
        function startAtFirst() { if (rtl) contentX = Math.max(0, contentWidth - width) }
        onContentWidthChanged: startAtFirst()
        onWidthChanged: startAtFirst()
        onRtlChanged: contentX = rtl ? Math.max(0, contentWidth - width) : 0
        height: 32
        anchors.verticalCenter: parent.verticalCenter
        contentWidth: chipRow.implicitWidth
        clip: true
        flickableDirection: Flickable.HorizontalFlick
        boundsBehavior: Flickable.StopAtBounds
        WheelHandler {
            enabled: flick.overflows
            acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
            onWheel: event => {
                const delta = Math.abs(event.angleDelta.x) > Math.abs(event.angleDelta.y) ? event.angleDelta.x : event.angleDelta.y
                flick.contentX = Math.max(0, Math.min(flick.contentWidth - flick.width, flick.contentX - delta / 2))
            }
        }
        Row {
            id: chipRow
            y: 1
            spacing: 6
            Accessible.role: Accessible.Grouping
            Accessible.name: p.t("Filter by kind")
            Repeater {
                model: root.chips
                // White with a border and a kind dot; the active chip is
                // lavender with an accent edge (reference: search, Installed).
                delegate: Rectangle {
                    id: chip
                    required property var modelData
                    readonly property bool dotted: modelData.id !== "all"
                    width: label.implicitWidth + (dotted ? 40 : 26)
                    height: 30
                    radius: 15
                    color: modelData.active ? Theme.alpha(Theme.accent, 0.12) : (hover.hovered ? Theme.sunken : Theme.pane)
                    border.color: modelData.active ? Theme.accent : Theme.line
                    border.width: 1
                    Behavior on color { ColorAnimation { duration: 120 } }
                    Accessible.role: Accessible.Button
                    Accessible.name: modelData.label + " " + modelData.count
                    Accessible.checked: modelData.active
                    Accessible.onPressAction: p.activate("win.filter-kind", modelData.id)
                    Rectangle {
                        visible: chip.dotted
                        x: 13; anchors.verticalCenter: parent.verticalCenter
                        width: 9; height: 9; radius: 2.5
                        color: Theme.deep(chip.modelData.id)
                    }
                    Text {
                        id: label
                        x: chip.dotted ? 28 : 13
                        anchors.verticalCenter: parent.verticalCenter
                        textFormat: Text.StyledText
                        text: chip.modelData.label + "&nbsp;&nbsp;<font color='" + Theme.faint + "'>" + chip.modelData.count + "</font>"
                        color: chip.modelData.active ? Theme.accentText : Theme.ink
                        font.pixelSize: Theme.px(13)
                        font.weight: chip.modelData.active ? Font.Bold : Font.Medium
                    }
                    HoverHandler { id: hover }
                    TapHandler { onTapped: p.activate("win.filter-kind", chip.modelData.id) }
            }
        }
    }
    }
    Rectangle {
        x: flick.x; width: 24; height: flick.height
        anchors.verticalCenter: parent.verticalCenter
        visible: flick.overflows && flick.contentX > 1
        gradient: Gradient {
            orientation: Gradient.Horizontal
            GradientStop { position: 0; color: Theme.pane }
            GradientStop { position: 1; color: Theme.alpha(Theme.pane, 0) }
        }
    }
    Rectangle {
        x: flick.x + flick.width - width; width: 32; height: flick.height
        anchors.verticalCenter: parent.verticalCenter
        visible: flick.overflows && flick.contentX + flick.width < flick.contentWidth - 1
        gradient: Gradient {
            orientation: Gradient.Horizontal
            GradientStop { position: 0; color: Theme.alpha(Theme.pane, 0) }
            GradientStop { position: 1; color: Theme.pane }
        }
    }
    Text {
        id: summaryText
        anchors.right: parent.right; anchors.rightMargin: 22
        anchors.verticalCenter: parent.verticalCenter
        text: root.summary
        color: Theme.muted
        font.pixelSize: Theme.px(13)
    }
}
