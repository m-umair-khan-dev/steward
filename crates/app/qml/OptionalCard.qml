// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import QtQuick.Controls.Basic

// One optional feature in Preferences › Optional (P14-T27): a coloured
// tile, the name and one short line, the switch, and, when it is working,
// what it is doing with a bar. Anything placed inside shows under the line
// while the feature is on.
Rectangle {
    id: card
    property string title
    property string text
    property string icon: "star"
    property color tint: Theme.accent
    property bool checked: false
    // The status line, and how far along (0–1), or -1 for no bar.
    property string status: ""
    property real progress: -1
    property bool busy: false
    // False for something that cannot be turned on here (not installed).
    property bool switchable: true
    // Whether the settings under the card show: while it is on, unless the
    // card says otherwise (an extension installed on its own, P14-T112).
    property bool showExtra: checked
    default property alias extra: more.data
    signal toggled(bool on)

    width: parent ? parent.width : 400
    height: body.implicitHeight + 32
    radius: 16
    color: Theme.card
    border.width: 1
    border.color: checked ? Theme.alpha(tint, 0.45) : Theme.line
    Behavior on border.color { ColorAnimation { duration: 180 } }

    // A soft wash of the feature's colour while it is on.
    Rectangle {
        anchors.fill: parent
        radius: parent.radius
        opacity: card.checked ? 1 : 0
        Behavior on opacity { NumberAnimation { duration: 220 } }
        gradient: Gradient {
            orientation: Gradient.Horizontal
            GradientStop { position: 0; color: Theme.alpha(card.tint, 0.10) }
            GradientStop { position: 0.6; color: Theme.alpha(card.tint, 0.0) }
        }
    }

    Column {
        id: body
        x: 16; y: 16
        width: parent.width - 32
        spacing: 12

        Item {
            width: parent.width
            height: Math.max(tile.height, words.implicitHeight)
            Rectangle {
                id: tile
                width: 46; height: 46; radius: 13
                gradient: Gradient {
                    GradientStop { position: 0; color: Qt.lighter(card.tint, 1.25) }
                    GradientStop { position: 1; color: card.tint }
                }
                Icon { anchors.centerIn: parent; name: card.icon; size: 22; color: Theme.accentInk }
            }
            Column {
                id: words
                anchors.left: tile.right; anchors.leftMargin: 14
                anchors.right: card.switchable ? toggle.left : parent.right
                anchors.rightMargin: card.switchable ? 12 : 0
                anchors.verticalCenter: parent.verticalCenter
                spacing: 3
                Row {
                    spacing: 8
                    Text { text: card.title; color: Theme.ink; font.pixelSize: Theme.px(15); font.weight: Font.DemiBold }
                    Rectangle {
                        visible: card.checked
                        anchors.verticalCenter: parent.verticalCenter
                        width: onWord.implicitWidth + 14; height: 18; radius: 9
                        color: Theme.alpha(card.tint, 0.16)
                        Text { id: onWord; anchors.centerIn: parent; text: p.t("On")
                               color: Theme.ink; font.pixelSize: Theme.px(11); font.weight: Font.DemiBold }
                    }
                }
                Text { width: parent.width; wrapMode: Text.WordWrap; color: Theme.muted; font.pixelSize: Theme.px(12)
                       lineHeight: 1.1; text: card.text }
            }
            Switch {
                id: toggle
                visible: card.switchable
                anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter
                checked: card.checked
                Accessible.name: card.title
                // Any change (a click, or an accessibility Toggle, which on
                // Qt 6.4 does not emit toggled()).
                onCheckedChanged: if (checked !== card.checked) card.toggled(checked)
            }
        }

        // What it is doing now.
        Rectangle {
            visible: !!card.status
            width: parent.width
            height: statusCol.implicitHeight + 20
            radius: 12
            color: Theme.sunken
            Column {
                id: statusCol
                x: 12; y: 10
                width: parent.width - 24
                spacing: 8
                Row {
                    width: parent.width
                    spacing: 8
                    Rectangle {
                        id: dot
                        width: 8; height: 8; radius: 4; y: 5
                        color: !card.checked ? Theme.faint : card.busy || card.progress >= 0 ? card.tint : Theme.success
                        SequentialAnimation on opacity {
                            running: card.busy || (card.progress >= 0 && card.progress < 1)
                            loops: Animation.Infinite
                            NumberAnimation { to: 0.3; duration: 700 }
                            NumberAnimation { to: 1; duration: 700 }
                            onRunningChanged: if (!running) dot.opacity = 1
                        }
                    }
                    Text { width: parent.width - 16; wrapMode: Text.WordWrap; color: Theme.ink; font.pixelSize: Theme.px(12)
                           text: card.status; Accessible.name: text }
                }
                Rectangle {
                    visible: card.progress >= 0 || card.busy
                    width: parent.width; height: 6; radius: 3
                    color: Theme.track
                    clip: true
                    Rectangle {
                        id: fill
                        height: parent.height; radius: 3
                        color: card.tint
                        width: card.progress >= 0 ? parent.width * Math.min(1, card.progress) : parent.width * 0.3
                        Behavior on width { enabled: card.progress >= 0; NumberAnimation { duration: 300 } }
                        // No number yet (checking, testing): a sliding band.
                        NumberAnimation on x {
                            running: card.busy && card.progress < 0
                            from: -fill.width; to: fill.parent.width
                            duration: 1400; loops: Animation.Infinite
                            onRunningChanged: if (!running) fill.x = 0
                        }
                    }
                }
            }
        }

        Column {
            id: more
            visible: card.showExtra && children.length > 0
            width: parent.width
            spacing: 8
        }
    }
}
