// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick

// An item's colour tags (P11-T49): overlapping dots, as in Finder, each
// ringed in the colour behind it so they stay apart.
Row {
    id: root
    property var tags: []
    property int size: 10
    property color ring: Theme.pane
    spacing: -Math.round(size * 0.3)
    visible: tags.length > 0
    Accessible.ignored: true
    Repeater {
        model: root.tags
        delegate: Rectangle {
            required property string modelData
            width: root.size; height: root.size; radius: root.size / 2
            color: Theme.tag(modelData)
            border.width: 1.5
            border.color: root.ring
        }
    }
}
