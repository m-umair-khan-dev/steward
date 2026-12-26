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
    // Pressed by any means. A dialog it opens appears beside it as a
    // popover (UX_GUIDELINES T37), so it says where it is first.
    function press() {
        const w = root.Window.window
        if (w && w.notePopoverAnchor) {
            const at = root.mapToItem(null, root.width / 2, root.height)
            w.notePopoverAnchor(at.x, at.y)
        }
        root.clicked()
    }

    implicitWidth: label.implicitWidth + 2 * Theme.space4
    implicitHeight: Math.max(36, label.implicitHeight + 2 * Theme.space2)
    radius: 10
    color: destructive ? (hover.hovered ? Theme.dangerHover : Theme.danger)
                       : primary ? (hover.hovered ? Theme.accentFillHover : Theme.accentFill)
                                 : (hover.hovered ? Theme.sunken : Theme.pane)
    // A secondary button's edge is what shows it is a button (WCAG 1.4.11).
    border.color: primary || destructive ? "transparent" : Theme.controlEdge
    border.width: 1
    Behavior on color { ColorAnimation { duration: 120 } }
    // Faded when this button is off, not when a dialog turned off the
    // window around it.
    opacity: enabled || (parent && !parent.enabled) ? 1 : 0.45

    // Reachable and pressable from the keyboard (WCAG 2.1.1; F2).
    activeFocusOnTab: enabled && visible
    Keys.onSpacePressed: event => { root.press(); event.accepted = true }
    // Space and Enter press this control, before the window's own
    // shortcuts (Space is Peek) can take them (WCAG 2.1.1).
    Keys.onShortcutOverride: event => event.accepted = event.key === Qt.Key_Space
        || event.key === Qt.Key_Return || event.key === Qt.Key_Enter
    Keys.onReturnPressed: event => { root.press(); event.accepted = true }
    Keys.onEnterPressed: event => { root.press(); event.accepted = true }

    Accessible.role: Accessible.Button
    Accessible.name: text
    Accessible.focusable: true
    // Off means off for a screen reader too (Qt 6.4 still offers the action).
    Accessible.onPressAction: if (root.enabled) root.press()

    Text {
        id: label
        anchors.centerIn: parent
        text: root.text
        color: root.primary || root.destructive ? Theme.accentInk : Theme.ink
        font.pixelSize: Theme.textBodyLarge
        font.weight: Font.DemiBold
    }
    FocusRing {}
    HoverHandler { id: hover }
    TapHandler { onTapped: root.press() }
}
