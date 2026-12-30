// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import QtQuick.Controls.Basic

// The choices under Plain-language search (P14-T39, ADR 0025 amended
// 2026-12-18): filters only or one of three models, each with how it fits
// this computer. Tiles in two columns when there is room, a list when the
// window is narrow. The person decides; a model that needs more than the
// computer has is marked, not refused, unless it cannot run at all.
Column {
    id: root
    property var smart: ({})
    property bool indexPaused: false
    // Folders search by meaning leaves out (smart-search-exclude, P14-T90).
    property var leaveOut: []
    spacing: 10

    readonly property var options: smart.options || []
    readonly property bool wide: width >= 560

    function badgeColor(fit) {
        return fit === "recommended" ? Theme.success
             : fit === "heavy" ? Theme.warning
             : fit === "unsupported" ? Theme.dangerText
             : Theme.faint
    }

    // Next to the status line they act on: the slow note, and Pause,
    // Resume and Remove Download, so they are never scrolled out of sight
    // below the choices.
    // The model is slow here: say so, and offer the lighter one.
    Rectangle {
        visible: !!root.smart.slowNote
        width: parent.width
        height: slowRow.implicitHeight + 16
        radius: 10
        color: Theme.alpha(Theme.warning, 0.10)
        Row {
            id: slowRow
            x: 12; y: 8
            width: parent.width - 24
            spacing: 10
            Text {
                width: parent.width - (lighter.visible ? lighter.width + 10 : 0)
                anchors.verticalCenter: parent.verticalCenter
                wrapMode: Text.WordWrap
                text: root.smart.slowNote || ""
                color: Theme.ink; font.pixelSize: Theme.px(12)
                Accessible.name: text
            }
            PillButton {
                id: lighter
                visible: !!root.smart.switchLight
                text: p.t("Switch to Lightweight")
                onClicked: p.setpref("smart-search-model", "light")
            }
        }
    }

    Flow {
        width: parent.width
        spacing: 8
        // From the same facts as the buttons: a child of a hidden item reads
        // as hidden itself, so "any button visible" would never turn true.
        visible: !!root.smart.canPause || !!root.smart.canResume || !!root.smart.removeSize
                 || root.indexPaused
        PillButton {
            id: pause
            visible: !!root.smart.canPause
            text: p.t("Pause Reading")
            onClicked: p.setpref("smart-search-paused", "true")
        }
        PillButton {
            id: resume
            visible: !!root.smart.canResume
            text: p.t("Resume Reading")
            onClicked: p.setpref("smart-search-paused", "false")
        }
        PillButton {
            id: resumeIndex
            visible: root.indexPaused
            text: p.t("Resume Indexing")
            onClicked: p.activate("win.index-paused", "false")
        }
        PillButton {
            id: remove
            visible: !!root.smart.removeSize
            text: p.t("Remove Download (%1)").arg(root.smart.removeSize || "")
            onClicked: p.activate("win.smart-remove-model", "")
        }
    }

    Text {
        text: p.t("Search model")
        color: Theme.ink; font.pixelSize: Theme.px(13); font.weight: Font.DemiBold
        Accessible.role: Accessible.Heading; Accessible.name: text
    }

    Grid {
        id: grid
        width: parent.width
        columns: root.wide ? 2 : 1
        columnSpacing: 8; rowSpacing: 8
        Accessible.role: Accessible.List
        Accessible.name: p.t("Search model")

        Repeater {
            model: root.options
            delegate: Rectangle {
                id: tile
                required property var modelData
                readonly property bool chosen: !!modelData.selected
                readonly property bool usable: modelData.enabled !== false
                width: (grid.width - (grid.columns - 1) * grid.columnSpacing) / grid.columns
                // Tiles in a row share a height; a list row fits its text.
                height: root.wide ? Math.max(84, tileBody.implicitHeight + 24) : tileBody.implicitHeight + 20
                radius: 12
                color: chosen ? Theme.alpha(Theme.accent, 0.10) : hover.hovered && usable ? Theme.hover : Theme.pane
                border.width: chosen ? 2 : 1
                border.color: chosen ? Theme.accent : Theme.line
                opacity: usable ? 1 : 0.55
                Behavior on color { ColorAnimation { duration: 120 } }

                Accessible.role: Accessible.RadioButton
                Accessible.name: modelData.title
                Accessible.description: modelData.fitLabel + ". " + modelData.text
                Accessible.checkable: true
                Accessible.checked: chosen
                Accessible.onPressAction: tile.choose()
                Accessible.onToggleAction: tile.choose()

                function choose() {
                    if (usable && !chosen)
                        p.setpref("smart-search-model", modelData.key)
                }

                HoverHandler { id: hover; cursorShape: tile.usable ? Qt.PointingHandCursor : Qt.ArrowCursor }
                TapHandler { onTapped: tile.choose() }

                Row {
                    id: tileBody
                    x: 12; y: root.wide ? 12 : 10
                    width: parent.width - 24
                    spacing: 10
                    // The radio dot.
                    Rectangle {
                        width: 18; height: 18; radius: 9; y: 1
                        color: "transparent"
                        border.width: 2
                        border.color: tile.chosen ? Theme.accent : Theme.faint
                        Rectangle {
                            anchors.centerIn: parent
                            width: 8; height: 8; radius: 4
                            color: Theme.accent
                            visible: tile.chosen
                        }
                    }
                    Column {
                        width: parent.width - 28
                        spacing: 4
                        Flow {
                            width: parent.width
                            spacing: 6
                            Text { text: tile.modelData.title; color: Theme.ink; font.pixelSize: Theme.px(13); font.weight: Font.DemiBold }
                            Text {
                                visible: !!tile.modelData.size
                                text: tile.modelData.size
                                color: Theme.faint; font.pixelSize: Theme.px(12)
                            }
                            Rectangle {
                                visible: !!tile.modelData.fitLabel
                                width: badge.implicitWidth + 12; height: 18; radius: 9
                                color: Theme.alpha(root.badgeColor(tile.modelData.fit), 0.14)
                                Text {
                                    id: badge
                                    anchors.centerIn: parent
                                    text: tile.modelData.fitLabel
                                    color: root.badgeColor(tile.modelData.fit)
                                    font.pixelSize: Theme.px(11); font.weight: Font.DemiBold
                                }
                            }
                        }
                        Text {
                            width: parent.width
                            wrapMode: Text.WordWrap
                            text: tile.modelData.text
                            color: Theme.muted; font.pixelSize: Theme.px(12)
                        }
                    }
                }
            }
        }
    }

    // What the model reads (P14-T90): software and caches are left out on
    // their own; the person can leave out more.
    Text {
        width: parent.width
        topPadding: 8
        text: p.t("Leave out of search by meaning")
        color: Theme.ink; font.pixelSize: Theme.px(14); font.weight: Font.DemiBold
    }
    Text {
        width: parent.width
        wrapMode: Text.WordWrap
        text: p.t("Installed software, code, caches and the system's folders are left out on their own. Search by name still finds everything.")
        color: Theme.muted; font.pixelSize: Theme.px(12)
    }
    Repeater {
        model: root.leaveOut
        delegate: Item {
            required property string modelData
            width: root.width; height: 34
            Text { anchors.verticalCenter: parent.verticalCenter; text: parent.modelData; color: Theme.ink
                   font.pixelSize: Theme.px(13); elide: Text.ElideMiddle; width: parent.width - 40 }
            IconButton { anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter
                         width: 26; height: 26; iconSize: 12; flat: true; icon: "close"
                         label: p.t("Stop leaving out ") + parent.modelData
                         onClicked: p.activate("win.smart-search-exclude", "-" + parent.modelData) }
        }
    }
    Row {
        width: parent.width
        spacing: 8
        TextField {
            id: meaningExclude
            width: parent.width - meaningAdd.width - 8
            placeholderText: p.t("A folder to leave out, e.g. ~/Videos/Raw")
            Accessible.name: p.t("Folder to leave out of search by meaning")
            color: Theme.ink
            background: Rectangle { radius: 9; color: Theme.pane; border.color: Theme.line }
            onAccepted: meaningAdd.clicked()
        }
        PillButton {
            id: meaningAdd
            text: p.t("Leave Out")
            onClicked: {
                if (meaningExclude.text.trim() !== "")
                    p.activate("win.smart-search-exclude", "+" + meaningExclude.text)
                meaningExclude.text = ""
            }
        }
    }
}
