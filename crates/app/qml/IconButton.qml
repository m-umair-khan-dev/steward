// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import QtQuick.Controls.Basic

// A round button with one of our icons. `checked` fills it with the accent.
Rectangle {
    id: root
    property string icon: ""
    property string label: ""
    property bool checked: false
    property bool flat: false
    property int iconSize: 18
    // The tooltip. Empty means the label: an icon alone is rarely clear, so
    // every icon button says what it does (GNOME HIG; UX_GUIDELINES F3).
    property string tip: ""
    // The action this button runs, if any: its shortcut joins the tooltip
    // ("Back (Alt+Left)"), read from the same table as the menus, so keys
    // the person changed show as they are now.
    property string action: ""
    property string actionParam: ""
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

    implicitWidth: 34
    implicitHeight: 34
    radius: height / 2
    color: checked ? Theme.accentFill
                   : (hover.hovered ? (flat ? Theme.hover : Theme.sunken) : (flat ? "transparent" : Theme.pane))
    // A non-flat button's edge is what shows it is there (WCAG 1.4.11).
    border.color: checked || flat ? "transparent" : Theme.controlEdge
    border.width: 1
    Behavior on color { ColorAnimation { duration: 120 } }
    // Faded when this button is off, not when a dialog turned off the
    // window around it.
    opacity: enabled || (parent && !parent.enabled) ? 1 : 0.4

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
    Accessible.name: label
    Accessible.focusable: true
    // Off means off for a screen reader too (Qt 6.4 still offers the action).
    Accessible.onPressAction: if (root.enabled) root.press()

    Icon {
        anchors.centerIn: parent
        name: root.icon
        size: root.iconSize
        color: root.checked ? Theme.accentInk : Theme.ink
    }
    FocusRing {}
    HoverHandler { id: hover }
    TapHandler { onTapped: root.press() }

    function keys() {
        if (root.action === "") return ""
        let table = []
        try { table = JSON.parse(p.accels) } catch (error) { return "" }
        const found = table.find(a => a.action === root.action && (a.param || "") === root.actionParam)
        return found && found.keys.length ? found.keys[0] : ""
    }
    function tipText() {
        const text = root.tip !== "" ? root.tip : root.label
        const k = keys()
        return k !== "" ? text + " (" + k + ")" : text
    }
    // Shown on hover and on keyboard focus (T14); worked out only then.
    readonly property bool tipShown: (hover.hovered || root.activeFocus) && (root.tip !== "" || root.label !== "")
    ToolTip.visible: tipShown
    ToolTip.delay: root.activeFocus ? 0 : 500
    ToolTip.text: tipShown ? tipText() : ""
}
