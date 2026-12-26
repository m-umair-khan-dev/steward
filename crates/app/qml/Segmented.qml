// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick

// Pill-shaped segmented control whose selection slides (DESIGN.md §3.4).
// Options: [{ id, label?, icon?, a11y }].
Rectangle {
    id: root
    property var options: []
    property string current: ""
    property string name: ""
    /// Space around each label (both sides together); Preferences, with
    /// seven pages, uses less so they fit in one row.
    property int padding: 26
    signal picked(string id)

    readonly property int index: Math.max(0, options.findIndex(o => o.id === current))
    implicitWidth: row.implicitWidth + 6
    implicitHeight: 36
    radius: height / 2
    // White pill with a thin border; the choice gets a soft grey fill (reference).
    color: Theme.pane
    // The frame is the control's edge (WCAG 1.4.11).
    border.color: Theme.controlEdge
    border.width: 1

    Accessible.role: Accessible.Grouping
    Accessible.name: name

    // Keyboard: one Tab stop; Left and Right choose the next option, as a
    // radio group does (UX_GUIDELINES F2, T11).
    activeFocusOnTab: enabled && visible && options.length > 0
    Accessible.focusable: true
    function step(by) {
        if (!options.length) return
        const next = Math.min(options.length - 1, Math.max(0, index + by))
        if (next !== index) picked(options[next].id)
    }
    Keys.onLeftPressed: step(LayoutMirroring.enabled ? 1 : -1)
    Keys.onRightPressed: step(LayoutMirroring.enabled ? -1 : 1)
    Keys.onUpPressed: step(-1)
    Keys.onDownPressed: step(1)
    FocusRing {}

    Rectangle {
        id: indicator
        y: 3
        height: parent.height - 6
        radius: height / 2
        color: Theme.segment
        property Item target: repeater.count > root.index ? repeater.itemAt(root.index) : null
        x: target ? row.x + target.x : 3
        width: target ? target.width : 0
        Behavior on x { enabled: Theme.motion; SpringAnimation { spring: 5; damping: 0.4 } }
        Behavior on width { enabled: Theme.motion; SpringAnimation { spring: 5; damping: 0.4 } }
    }

    Row {
        id: row
        x: 3
        anchors.verticalCenter: parent.verticalCenter
        Repeater {
            id: repeater
            model: root.options
            delegate: Item {
                required property var modelData
                required property int index
                width: modelData.icon ? 36 : label.implicitWidth + root.padding
                height: 30
                Accessible.role: Accessible.Button
                Accessible.name: modelData.a11y || modelData.label || modelData.id
                Accessible.checked: root.current === modelData.id
                Accessible.onPressAction: root.picked(modelData.id)
                Text {
                    id: label
                    anchors.centerIn: parent
                    visible: !parent.modelData.icon
                    text: parent.modelData.label || ""
                    color: Theme.ink
                    font.pixelSize: Theme.px(13)
                    font.weight: root.current === parent.modelData.id ? Font.DemiBold : Font.Normal
                }
                Icon {
                    anchors.centerIn: parent
                    visible: !!parent.modelData.icon
                    name: parent.modelData.icon || ""
                    size: 17
                }
                TapHandler { onTapped: root.picked(parent.modelData.id) }
            }
        }
    }
}
