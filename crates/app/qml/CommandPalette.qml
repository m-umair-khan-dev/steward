// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import QtQuick.Controls.Basic

// The command palette (P11-T46, Ctrl+P): every command by name, with its
// keys. Typing narrows the list (every word must appear); Up and Down move,
// Enter runs the command and closes the palette. Commands that cannot run
// now (Paste with nothing copied) are shown faded and do not run.
Sheet {
    id: root
    property var info: ({ commands: [] })
    title: p.t("Commands")
    cardWidth: 620
    cardHeight: 520
    property string query: ""
    readonly property var matches: {
        const words = query.toLowerCase().split(/\s+/).filter(w => w !== "")
        const all = (info.commands || [])
        const hits = all.filter(c => {
            const title = c.title.toLowerCase()
            return words.every(w => title.indexOf(w) >= 0)
        })
        // Titles that start with what was typed come first.
        const first = words.length ? words[0] : ""
        return hits.filter(c => c.title.toLowerCase().startsWith(first))
                   .concat(hits.filter(c => !c.title.toLowerCase().startsWith(first)))
    }
    initialFocus: field
    onVisibleChanged: if (visible) { field.text = ""; list.currentIndex = 0 }
    onMatchesChanged: list.currentIndex = 0

    function run(command) {
        if (!command || !command.enabled)
            return
        root.close()
        p.activate(command.action, command.param)
    }

    Item {
        width: parent.width
        height: root.cardHeight - 76

        TextField {
            id: field
            width: parent.width
            placeholderText: p.t("Type a command, e.g. tidy, new tab, hidden")
            Accessible.name: p.t("Command")
            color: Theme.ink
            leftPadding: 34
            background: Rectangle { radius: 10; color: Theme.sunken; border.color: field.activeFocus ? Theme.accent : Theme.controlEdge }
            Icon { x: 11; anchors.verticalCenter: parent.verticalCenter; name: "search"; size: 15; color: Theme.faint }
            onTextChanged: root.query = text
            onAccepted: root.run(root.matches[list.currentIndex])
            Keys.onDownPressed: list.currentIndex = Math.min(list.currentIndex + 1, list.count - 1)
            Keys.onUpPressed: list.currentIndex = Math.max(list.currentIndex - 1, 0)
            Keys.onEscapePressed: root.close()
        }

        ListView {
            id: list
            anchors.top: field.bottom; anchors.topMargin: 10
            anchors.bottom: parent.bottom
            width: parent.width
            clip: true
            model: root.matches
            boundsBehavior: Flickable.StopAtBounds
            highlightMoveDuration: Theme.motion ? 120 : 0
            highlight: Rectangle { radius: 9; color: Theme.alpha(Theme.accent, 0.16) }
            Accessible.role: Accessible.List
            Accessible.name: p.t("Commands")
            ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }
            delegate: Item {
                id: row
                required property var modelData
                required property int index
                width: list.width
                height: 38
                opacity: modelData.enabled ? 1 : 0.45
                Accessible.role: Accessible.ListItem
                Accessible.name: modelData.title
                Accessible.selected: ListView.isCurrentItem
                Accessible.onPressAction: root.run(modelData)
                Text {
                    x: 12
                    width: parent.width - keys.width - 30
                    anchors.verticalCenter: parent.verticalCenter
                    text: row.modelData.title
                    elide: Text.ElideRight
                    color: Theme.ink
                    font.pixelSize: Theme.px(14)
                }
                Row {
                    id: keys
                    anchors.right: parent.right; anchors.rightMargin: 10
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 3
                    Repeater {
                        model: (row.modelData.keys[0] || "").split(/\+(?!$)/).filter(k => k !== "")
                        delegate: Rectangle {
                            required property string modelData
                            width: Math.max(24, cap.implicitWidth + 12); height: 22; radius: 6
                            color: Theme.track; border.color: Theme.line
                            Text { id: cap; anchors.centerIn: parent; text: parent.modelData; color: Theme.muted; font.pixelSize: Theme.px(11) }
                        }
                    }
                }
                HoverHandler { onHoveredChanged: if (hovered) list.currentIndex = row.index }
                TapHandler { onTapped: root.run(row.modelData) }
            }
            Text {
                anchors.centerIn: parent
                visible: list.count === 0
                text: p.t("No command matches.")
                color: Theme.faint
                font.pixelSize: Theme.px(14)
                Accessible.role: Accessible.StaticText
                Accessible.name: text
            }
        }
    }
}
