// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick

// A toast that springs up from the bottom edge (DESIGN.md §3.5).
Rectangle {
    id: root
    property string text: ""
    property bool undo: false
    // What Undo runs: the operations journal's Undo, unless the toast is
    // about something else (a hidden sidebar entry passes its own action).
    property string undoAction: "win.undo"
    property string undoParam: ""
    readonly property string undoText: undoAction === "win.cloud-edit-anyway" ? p.t("Edit Anyway") : p.t("Undo")
    function show(message, withUndo, action, param) {
        text = message
        undo = !!withUndo
        undoAction = action || "win.undo"
        undoParam = param || ""
        shown = true
        hide.restart()
    }
    property bool shown: false

    width: row.implicitWidth + 40
    height: Math.max(44, row.implicitHeight + 16)
    radius: height / 2
    color: Theme.toastBg
    anchors.horizontalCenter: parent.horizontalCenter
    y: parent.height - (shown ? height + 28 : -10)
    opacity: shown ? 1 : 0
    visible: opacity > 0.01
    Behavior on y { enabled: Theme.motion; SpringAnimation { spring: 3.5; damping: 0.3 } }
    Behavior on opacity { NumberAnimation { duration: 160 } }
    layer.enabled: Theme.effects
    layer.samplerName: "tex"
    layer.effect: FxShadow { shadowOpacity: 0.3; shadowBlur: 0.8; shadowVerticalOffset: 6 }

    Accessible.role: Accessible.AlertMessage
    Accessible.name: text

    Row {
        id: row
        anchors.centerIn: parent
        spacing: Theme.space4
        Text { id: label; anchors.verticalCenter: parent.verticalCenter; text: root.text; color: Theme.fillInk(1); font.pixelSize: Theme.textBodyLarge }
        Rectangle {
            visible: root.undo
            anchors.verticalCenter: parent.verticalCenter
            id: undoButton
            width: undoLabel.implicitWidth + 22; height: Math.max(28, undoLabel.implicitHeight + 10); radius: height / 2
            color: undoHover.hovered ? Theme.fillInk(0.22) : Theme.fillInk(0.12)
            Accessible.role: Accessible.Button
            // The lasting way to undo, said with the button (T21).
            // The name stays the command; the key is extra detail, read after
            // it (T21).
            Accessible.name: root.undoText
            Accessible.description: root.undoAction === "win.undo" ? p.t("Ctrl+Z") : ""
            activeFocusOnTab: root.shown
            Keys.onReturnPressed: { root.shown = false; p.activate(root.undoAction, root.undoParam) }
            Keys.onSpacePressed: { root.shown = false; p.activate(root.undoAction, root.undoParam) }
            FocusRing {}
            Accessible.onPressAction: { root.shown = false; p.activate(root.undoAction, root.undoParam) }
            Text { id: undoLabel; anchors.centerIn: parent; text: root.undoText; color: Theme.fillInk(1); font.pixelSize: Theme.textBody; font.weight: Font.Bold }
            HoverHandler { id: undoHover }
            TapHandler { onTapped: { root.shown = false; p.activate(root.undoAction, root.undoParam) } }
        }
        // Undo stays one key away after the toast has gone (T21).
        Text {
            visible: root.undo && root.undoAction === "win.undo"
            anchors.verticalCenter: parent.verticalCenter
            text: p.t("Ctrl+Z")
            // The Undo button's description says it already; read once.
            Accessible.ignored: true
            color: Theme.fillInk(0.7)
            font.pixelSize: Theme.textCaption
        }
    }
    // The toast waits while the pointer is on it or its button has focus, so
    // nobody loses Undo while reaching for it (WCAG 2.2.1; UX_GUIDELINES F7).
    HoverHandler { id: toastHover }
    readonly property bool held: toastHover.hovered || undoButton.activeFocus
    onHeldChanged: if (held) hide.stop(); else if (shown) hide.restart()
    Timer { id: hide; interval: root.undo ? 7000 : 4000; onTriggered: if (!root.held) root.shown = false }
}
