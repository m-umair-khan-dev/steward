// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import QtQuick.Controls.Basic

// A file card (DESIGN.md §3.2): preview area (thumbnail or tinted art),
// coloured type badge, name, kind and size.
Item {
    id: root

    property string name: ""
    // A launcher under KDE (P14-T109): its own name and icon file, shown in
    // place of the file name and the art; `name` stays the file's.
    property string label: ""
    property string appIcon: ""
    readonly property string shownName: label || name
    property string meta: ""
    property string badge: ""
    property string kind: "other"
    property string symbol: "document"
    property string thumb: ""
    property bool selected: false
    readonly property bool lifted: hover.hovered
    readonly property color tint: Theme.deep(kind)
    property string uri: ""
    property bool renaming: false
    signal tapped(int modifiers)
    signal doubleTapped()
    signal menuRequested()

    width: 196
    // Room under the picture for two lines of name and one of details, so a
    // long name wraps before it is cut (UX_GUIDELINES F8, T29). Every card
    // keeps the same height, whatever its name, so rows stay even.
    FontMetrics { id: nameMetrics; font.pixelSize: Theme.textBody; font.weight: Font.Medium }
    FontMetrics { id: metaMetrics; font.pixelSize: Theme.textCaption }
    // Off (T48): one line, at least the 58 px it had before.
    readonly property int infoHeight: Theme.wrapNames
        ? Math.ceil(2 * nameMetrics.height + metaMetrics.height) + 22
        : Math.max(58, Math.ceil(nameMetrics.height + metaMetrics.height) + 22)
    height: Math.round(width * 0.8) - 58 + infoHeight

    // A selectable item in the folder's list, not a button: Orca says
    // "selected" and reads the kind and size (WCAG 4.1.2; UX_GUIDELINES F4).
    Accessible.role: Accessible.ListItem
    Accessible.name: shownName
    Accessible.description: meta
    Accessible.selectable: true
    Accessible.selected: selected
    Accessible.onPressAction: root.doubleTapped()

    HoverHandler { id: hover; cursorShape: Qt.PointingHandCursor }
    // A MouseArea (not a TapHandler) so the click stops here and never also
    // reaches the background behind the card.
    // Dragging the card carries it (and the rest of the selection).
    DragSource {
        uri: root.uri
        onClicked: mouse => {
            if (mouse.button === Qt.RightButton) root.menuRequested()
            else root.tapped(mouse.modifiers)
        }
        onDoubleClicked: mouse => { if (mouse.button === Qt.LeftButton) root.doubleTapped() }
    }

    Rectangle {
        id: card
        width: parent.width
        height: parent.height
        y: root.lifted ? -4 : 0
        Behavior on y { enabled: Theme.motion; SpringAnimation { spring: 4; damping: 0.3 } }
        radius: Theme.radiusCard
        color: Theme.card
        border.color: root.selected ? Theme.accent
                                    : (root.lifted ? Theme.alpha(Theme.accent, 0.55) : Theme.line)
        border.width: root.selected ? 2 : 1
        Behavior on border.color { ColorAnimation { duration: 160 } }

        layer.enabled: Theme.effects
        layer.samplerName: "tex"
        layer.effect: FxShadow {
            shadowColor: Theme.shadow
            shadowOpacity: root.lifted ? 0.22 : 0.06
            shadowBlur: root.lifted ? 0.8 : 0.3
            shadowVerticalOffset: root.lifted ? 8 : 1
            Behavior on shadowOpacity { NumberAnimation { duration: 180 } }
        }

        Rectangle {
            id: preview
            x: 1; y: 1
            width: parent.width - 2
            height: parent.height - root.infoHeight
            radius: 13
            color: Theme.sunken
            clip: true
            Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: 14; color: parent.color }

            Rectangle {
                visible: image.status !== Image.Ready && appImage.status !== Image.Ready
                anchors.centerIn: parent
                width: parent.width * 0.6; height: parent.height * 0.62; radius: Theme.radiusMedium
                gradient: Gradient {
                    orientation: Gradient.Horizontal
                    GradientStop { position: 0.0; color: Theme.light(root.kind) }
                    GradientStop { position: 1.0; color: root.tint }
                }
                opacity: 0.85
                Icon { anchors.centerIn: parent; name: root.symbol; size: Math.round(parent.height * 0.42); color: Theme.accentInk }
            }
            Image {
                id: appImage
                anchors.centerIn: parent
                width: Math.round(Math.min(parent.height * 0.62, 96)); height: width
                source: root.appIcon && !root.thumb ? "file://" + root.appIcon : ""
                fillMode: Image.PreserveAspectFit
                asynchronous: true
                // Square, set whole: one side bound to the other is a loop.
                readonly property int side: Math.ceil(width * Math.max(2, Screen.devicePixelRatio))
                sourceSize: Qt.size(side, side)
            }
            Image {
                id: image
                anchors.fill: parent
                source: root.thumb ? "file://" + root.thumb : ""
                fillMode: Image.PreserveAspectCrop
                asynchronous: true
                sourceSize.width: Math.ceil(width * Math.max(2, Screen.devicePixelRatio))
                opacity: status === Image.Ready ? 1 : 0
                Behavior on opacity { NumberAnimation { duration: 180 } }
            }
        }
        // A small page with the type on a coloured label (reference: design.png).
        Item {
            id: badgeBox
            anchors.left: parent.left; anchors.leftMargin: 12; anchors.verticalCenter: info.verticalCenter
            width: 26; height: 30
            Rectangle {
                x: 3; width: 20; height: 26; radius: 3
                color: Theme.card; border.color: Theme.line; border.width: 1
                Rectangle { x: 13; width: 7; height: 7; color: Theme.sunken; border.color: Theme.line; border.width: 1 }
            }
            Rectangle {
                y: 15; width: parent.width; height: 11; radius: 3
                color: Theme.badge(root.kind)
                Text { anchors.centerIn: parent; text: root.badge.slice(0, 4); color: Theme.accentInk; font.pixelSize: 7; font.weight: Font.Black }
            }
        }
        IconButton {
            id: more
            anchors.right: parent.right; anchors.rightMargin: 6
            anchors.verticalCenter: info.verticalCenter
            width: 26; height: 26; iconSize: 15
            flat: true
            icon: "more"
            rotation: 90
            label: p.t("More for ") + root.shownName
            // One Tab stop for the whole folder: the Menu key opens this.
            activeFocusOnTab: false
            opacity: root.lifted || root.selected ? 1 : 0.55
            onClicked: { root.tapped(0); root.menuRequested() }
        }
        Column {
            id: info
            anchors.left: badgeBox.right; anchors.leftMargin: 9
            anchors.right: more.left; anchors.rightMargin: Theme.space1
            y: preview.height + 12
            Text {
                id: nameText
                width: parent.width; text: root.shownName; color: Theme.ink
                // Two lines, cut at the end; off (T48), one line cut in the middle.
                wrapMode: Theme.wrapNames ? Text.Wrap : Text.NoWrap
                maximumLineCount: Theme.wrapNames ? 2 : 1
                elide: Theme.wrapNames ? Text.ElideRight : Text.ElideMiddle
                font.pixelSize: Theme.textBody; font.weight: Font.Medium; visible: !root.renaming
                // The whole name when it doesn't fit.
                HoverHandler { id: nameHover; enabled: nameText.truncated }
                ToolTip.visible: nameHover.hovered && nameText.truncated
                ToolTip.text: root.shownName
                ToolTip.delay: 600
            }
            Loader {
                active: root.renaming
                visible: active
                width: parent.width
                sourceComponent: RenameField { uri: root.uri; original: root.name; horizontalAlignment: TextInput.AlignLeft }
            }
            Text { width: parent.width; text: root.meta; elide: Text.ElideRight; color: Theme.muted; font.pixelSize: Theme.textCaption }
        }
    }
}
