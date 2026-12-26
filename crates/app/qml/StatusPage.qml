// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import QtQuick.Controls.Basic

// Empty, no-match, denied, gone and loading states (DESIGN.md §3.3).
Item {
    id: root
    property string icon: "folder"
    property string title: ""
    property string text: ""
    property bool loading: false
    // {label, action, param} for the button under the text, or null (T28).
    property var action: null
    signal clearFilter()
    // The spinner waits a moment (P11-T21): most folders list in a few
    // milliseconds, and a spinner flashing up for them reads as slowness.
    // Only a folder that is still loading after this long shows one.
    readonly property int spinnerDelay: 400
    property bool slow: false
    onLoadingChanged: {
        slow = false
        if (loading) slowTimer.restart()
        else slowTimer.stop()
    }
    Timer { id: slowTimer; interval: root.spinnerDelay; onTriggered: root.slow = root.loading }
    Component.onCompleted: if (loading) slowTimer.restart()

    Accessible.role: Accessible.StaticText
    Accessible.name: title

    Column {
        anchors.centerIn: parent
        spacing: Theme.space3
        width: Math.min(parent.width - 48, 420)
        BusyIndicator {
            visible: root.loading && root.slow
            running: visible
            anchors.horizontalCenter: parent.horizontalCenter
        }
        Rectangle {
            visible: !root.loading
            anchors.horizontalCenter: parent.horizontalCenter
            width: 76; height: 76; radius: 22
            color: Theme.alpha(Theme.accent, 0.12)
            Icon { anchors.centerIn: parent; name: root.icon; size: 36; color: Theme.accentText }
        }
        Text {
            width: parent.width
            horizontalAlignment: Text.AlignHCenter
            text: root.title
            color: Theme.ink
            font.pixelSize: Theme.textHeadline; font.weight: Font.Bold
            wrapMode: Text.WordWrap
        }
        Text {
            width: parent.width
            horizontalAlignment: Text.AlignHCenter
            text: root.text
            color: Theme.muted
            font.pixelSize: Theme.textBodyLarge
            wrapMode: Text.WordWrap
        }
        PillButton {
            visible: !root.loading && !!root.action
            anchors.horizontalCenter: parent.horizontalCenter
            text: root.action ? root.action.label : ""
            onClicked: {
                if (root.action.action === "clear-filter") root.clearFilter()
                else p.activate(root.action.action, root.action.param)
            }
        }
    }
}
