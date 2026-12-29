// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

// A plain button in Pivot's look: at least 44 px tall, a visible focus
// ring, Space and Enter press it, and it has an accessible name. Disabled,
// it is dimmed and does nothing. With `icon` set and no text it is a
// square icon button; its accessible name must then be given.
import QtQuick

Rectangle {
    id: button

    required property QtObject theme
    property string text: ""
    property string icon: ""
    property string accessibleName: text
    property bool primary: false
    signal clicked()

    implicitWidth: text === "" && icon !== "" ? 44 : Math.max(44, label.implicitWidth + 32)
    implicitHeight: Math.max(44, label.implicitHeight + 20)
    width: implicitWidth
    height: implicitHeight
    radius: theme.radiusSmall
    color: primary ? theme.accent : (area.containsMouse ? theme.surface : theme.surfaceRaised)
    border.color: activeFocus ? theme.focus : theme.outline
    border.width: activeFocus ? 2 : 1
    activeFocusOnTab: true
    opacity: enabled ? 1 : 0.5

    Accessible.role: Accessible.Button
    Accessible.name: accessibleName
    Accessible.onPressAction: if (enabled) clicked()
    // Space is this button's, not a host's shortcut (Steward's Peek).
    Keys.onShortcutOverride: event => event.accepted = event.key === Qt.Key_Space
    Keys.onSpacePressed: clicked()
    Keys.onReturnPressed: clicked()
    Keys.onEnterPressed: clicked()

    Text {
        id: label
        anchors.centerIn: parent
        text: button.text
        color: button.primary ? button.theme.accentInk : button.theme.ink
        font.pixelSize: button.theme.bodyPx
        font.weight: Font.Medium
        font.family: button.theme.family
    }
    PivotIcon {
        anchors.centerIn: parent
        visible: button.icon !== "" && button.text === ""
        name: button.icon
        size: 20 * button.theme.textScale
        color: button.primary ? button.theme.accentInk : button.theme.ink
    }
    MouseArea {
        id: area
        anchors.fill: parent
        hoverEnabled: true
        onClicked: button.clicked()
    }
}
