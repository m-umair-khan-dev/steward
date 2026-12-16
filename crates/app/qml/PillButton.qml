// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick

// A text button (rounded rectangle, as in the reference): accent-filled
// (primary), red (destructive) or white with a border.
Rectangle {
    id: root
    property string text: ""
    property bool primary: false
    property bool destructive: false
    signal clicked()

    implicitWidth: label.implicitWidth + 32
    implicitHeight: 36
    radius: 10
    color: destructive ? (hover.hovered ? Theme.dangerHover : Theme.danger)
                       : primary ? (hover.hovered ? Theme.accentFillHover : Theme.accentFill)
                                 : (hover.hovered ? Theme.sunken : Theme.pane)
    border.color: primary || destructive ? "transparent" : Theme.line
    border.width: 1
    Behavior on color { ColorAnimation { duration: 120 } }
    // Faded when this button is off, not when a dialog turned off the
    // window around it.
    opacity: enabled || (parent && !parent.enabled) ? 1 : 0.45
    Accessible.role: Accessible.Button
    Accessible.name: text
    // Off means off for a screen reader too (Qt 6.4 still offers the action).
    Accessible.onPressAction: if (root.enabled) root.clicked()

    Text {
        id: label
        anchors.centerIn: parent
        text: root.text
        color: root.primary || root.destructive ? Theme.accentInk : Theme.ink
        font.pixelSize: 14
        font.weight: Font.DemiBold
    }
    HoverHandler { id: hover }
    TapHandler { onTapped: root.clicked() }
}
