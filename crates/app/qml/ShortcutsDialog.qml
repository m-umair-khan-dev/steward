// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import QtQuick.Controls.Basic

// Keyboard shortcuts, from the same table that creates them (actions.rs).
Sheet {
    id: root
    property var accels: []
    title: p.t("Keyboard Shortcuts")
    cardWidth: 520
    cardHeight: 560
    ListView {
        anchors.fill: parent
        clip: true
        model: root.accels
        // Every row is made, not only those in view, so a screen reader can
        // reach every shortcut without scrolling first (E6-04). About a
        // hundred rows of 34 px, made when the dialog first opens (P14-T64).
        cacheBuffer: Math.max(0, count * 34)
        boundsBehavior: Flickable.StopAtBounds
        ScrollBar.vertical: ScrollBar {}
        delegate: Item {
            required property var modelData
            width: ListView.view.width
            height: 34
            // Every key bound to the action, alternatives joined with "or".
            Accessible.role: Accessible.StaticText
            Accessible.name: modelData.description + ": "
                             + (modelData.keys.length ? modelData.keys.join(p.t(" or ")) : p.t("no shortcut"))
            Text { anchors.verticalCenter: parent.verticalCenter; text: parent.modelData.description
                   color: Theme.ink; font.pixelSize: Theme.px(13); width: parent.width - keys.width - 12; elide: Text.ElideRight }
            Row {
                id: keys
                anchors.right: parent.right; anchors.rightMargin: 8
                anchors.verticalCenter: parent.verticalCenter
                spacing: 4
                Repeater {
                    // A cleared shortcut (P7-T11) has no keys.
                    model: (parent.parent.modelData.keys[0] || "").split(/\+(?!$)/).filter(k => k !== "")
                    delegate: Rectangle {
                        required property string modelData
                        width: Math.max(26, key.implicitWidth + 14); height: 24; radius: 6
                        color: Theme.track; border.color: Theme.line
                        Text { id: key; anchors.centerIn: parent; text: parent.modelData; color: Theme.ink; font.pixelSize: Theme.px(12) }
                    }
                }
            }
        }
    }
}
