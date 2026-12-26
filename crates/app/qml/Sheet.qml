// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import QtQuick.Controls.Basic

// A dialog drawn inside the window (scrim plus a rounded card). It closes
// through the presenter so the state the tests read stays true.
FocusScope {
    id: root
    property string title: ""
    property int cardWidth: 460
    property int cardHeight: 0
    default property alias content: body.data
    readonly property bool open: visible
    // A small, quick dialog opens beside the control that opened it, as a
    // popover (UX_GUIDELINES T37; GNOME HIG, Popovers). Without a fresh
    // anchor (a shortcut, the command palette) or room beside it, it is the
    // centred dialog as before.
    property bool popover: false
    property point anchor: Qt.point(-1, -1)
    readonly property int gap: 10
    readonly property bool below: anchor.y + gap + card.height + 12 <= root.height
    readonly property bool asPopover: popover && Theme.popovers && anchor.x >= 0
        && (below || anchor.y - 44 - gap - card.height >= 12)
        && card.width + 24 <= root.width
    function takeAnchor() {
        const w = root.Window.window
        anchor = popover && w && w.popoverAnchorTime && Date.now() - w.popoverAnchorTime < 1500
            ? root.mapFromItem(null, w.popoverAnchor.x, w.popoverAnchor.y) : Qt.point(-1, -1)
    }

    anchors.fill: parent
    z: 100
    visible: false
    // What takes the keyboard when the dialog opens: the card, or a field
    // the dialog names, at once, so nothing typed straight away is lost.
    property Item initialFocus: null
    onVisibleChanged: if (visible) { takeAnchor(); (initialFocus || card).forceActiveFocus() }
    function close() { p.shown("") }
    // Enter on the card: the dialog's main button, where a dialog has one
    // (Tidy, P14-T54).
    signal accept()
    // Gives the keyboard back to the card (Escape closes from there).
    function refocus() { card.forceActiveFocus() }

    Rectangle {
        anchors.fill: parent
        // A popover leaves the window as it is; a dialog dims it.
        color: root.asPopover ? "transparent" : Theme.scrim(Theme.dark ? 0.55 : 0.32)
        opacity: root.visible ? 1 : 0
        Behavior on opacity { NumberAnimation { duration: 150 } }
        // Takes the presses and wheel turns the dialog's own controls leave
        // (the window under it is disabled meanwhile, Main.qml). Only a
        // click outside the card closes the dialog.
        MouseArea {
            anchors.fill: parent
            acceptedButtons: Qt.AllButtons
            onClicked: mouse => {
                const at = card.mapFromItem(parent, mouse.x, mouse.y)
                if (!card.contains(at)) root.close()
            }
            onWheel: wheel => wheel.accepted = true
        }
    }

    // The popover's point, toward the control it belongs to. Outside the
    // card, whose shadow layer would cut it off; drawn first, so the card
    // covers its inner half.
    Rectangle {
        visible: root.asPopover && root.visible
        width: 16; height: 16; rotation: 45
        color: Theme.card
        border.color: Theme.line
        x: card.x + Math.max(Theme.space4, Math.min(root.anchor.x - card.x - 8, card.width - Theme.space4 - 16))
        y: root.below ? card.y - 8 : card.y + card.height - 8
    }

    Rectangle {
        id: card
        anchors.centerIn: root.asPopover ? undefined : parent
        x: root.asPopover ? Math.max(12, Math.min(root.anchor.x - width / 2, root.width - width - 12)) : 0
        // Under the control, or above it (44: about a button's height) where
        // there is no room under it.
        y: !root.asPopover ? 0 : root.below ? root.anchor.y + root.gap : root.anchor.y - 44 - root.gap - height
        width: Math.min(root.cardWidth, root.width - 48)
        height: root.cardHeight > 0 ? Math.min(root.cardHeight, root.height - 48) : Math.min(body.implicitHeight + 76, root.height - 48)
        radius: Theme.radiusDialog
        color: Theme.card
        border.color: Theme.line
        focus: true
        scale: root.visible ? 1 : 0.94
        Behavior on scale { enabled: Theme.motion; SpringAnimation { spring: 4; damping: 0.35 } }
        layer.enabled: Theme.effects
        layer.samplerName: "tex"
        layer.effect: FxShadow { shadowOpacity: 0.3; shadowBlur: 1.0; shadowVerticalOffset: 10 }
        Keys.onEscapePressed: root.close()
        Keys.onReturnPressed: root.accept()
        Keys.onEnterPressed: root.accept()

        Accessible.role: Accessible.Dialog
        Accessible.name: root.title

        Text {
            x: Theme.space5; y: 20
            text: root.title
            color: Theme.ink
            font.pixelSize: Theme.textTitle; font.weight: Font.Bold
        }
        IconButton {
            anchors.right: parent.right; anchors.rightMargin: Theme.space3
            y: Theme.space3
            width: 30; height: 30; iconSize: 14
            // A popover closes with Escape or a click outside, as GNOME's do.
            visible: !root.asPopover
            icon: "close"; label: p.t("Close")
            onClicked: root.close()
        }
        Item {
            id: body
            x: Theme.space5; y: 58
            width: parent.width - 2 * Theme.space5
            height: parent.height - 76
            implicitHeight: childrenRect.height
            clip: true
        }
    }
}
