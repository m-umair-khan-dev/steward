// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import QtQuick.Controls.Basic

// The Tidy plan (P4-T03; redrawn in P14-T54): the kind folders as cards,
// each ticked to move its files (untick to leave them); the files of the
// card picked; the safety check in one line; what stays and why, grouped by
// reason. A folder Tidy does not sort says why, and offers Group by Kind.
Sheet {
    id: root
    property var info: ({ groups: [], staying: [] })
    readonly property var groups: info.groups || []
    readonly property var staying: info.staying || []
    readonly property bool refused: info.state === "refused"
    // Kind folders unticked, by name; the card whose files are listed.
    property var off: []
    property string picked: ""
    property bool showStaying: false
    readonly property int moving: {
        let n = 0
        for (let i = 0; i < groups.length; i++)
            if (off.indexOf(groups[i].folder) < 0) n += groups[i].count
        return n
    }
    function reset() { off = []; picked = groups.length > 0 ? groups[0].folder : ""; showStaying = false }
    onInfoChanged: reset()
    // Made on first opening (LazyDialog), with its info already set.
    Component.onCompleted: reset()

    title: p.t("Tidy “") + (info.folder || "") + "”"
    cardWidth: 660
    cardHeight: refused ? 0 : 660
    function close() { p.activate("win.tidy-cancel", "") }
    function run() { if (moving > 0) p.activate("win.tidy-run", off.join("\n")) }
    onAccept: if (!refused && info.state === "plan") run()
    function toggle(folder) {
        const next = off.slice()
        const at = next.indexOf(folder)
        if (at < 0) next.push(folder); else next.splice(at, 1)
        off = next
    }

    // --- a folder Tidy does not sort ----------------------------------------------
    Column {
        visible: root.refused
        width: parent.width
        spacing: 14
        Row {
            spacing: 14
            Rectangle {
                width: 44; height: 44; radius: 12
                color: Theme.tint(Theme.warning, 0.14)
                Icon { anchors.centerIn: parent; name: "shield"; size: 22; color: Theme.warning }
            }
            Text {
                width: root.cardWidth - 120
                anchors.verticalCenter: parent.verticalCenter
                text: (root.info.refusal || {}).title || ""
                wrapMode: Text.WordWrap
                color: Theme.ink; font.pixelSize: Theme.px(17); font.weight: Font.DemiBold
            }
        }
        Text {
            width: parent.width
            text: (root.info.refusal || {}).body || ""
            wrapMode: Text.WordWrap
            color: Theme.muted; font.pixelSize: Theme.px(14); lineHeight: 1.15
        }
        Text {
            width: parent.width
            text: p.t("To see these files sorted without moving anything, use Group by Kind.")
            wrapMode: Text.WordWrap
            color: Theme.muted; font.pixelSize: Theme.px(14)
        }
        Item { width: 1; height: 4 }
        Row {
            anchors.right: parent.right
            spacing: 8
            PillButton { text: p.t("Close"); onClicked: root.close() }
            PillButton {
                text: p.t("Group by Kind"); primary: true
                onClicked: { p.activate("win.group-by", "kind"); root.close() }
            }
        }
    }

    // --- the plan ------------------------------------------------------------------
    Item {
        visible: !root.refused
        width: parent.width
        height: root.refused ? 0 : (root.height > 0 ? Math.min(root.height - 140, 580) : 560)

        Row {
            id: head
            width: parent.width
            spacing: 14
            MiniFolder { kind: "folders"; size: 40; anchors.verticalCenter: parent.verticalCenter }
            Text {
                width: parent.width - 54
                anchors.verticalCenter: parent.verticalCenter
                text: root.info.summary || ""
                wrapMode: Text.WordWrap
                color: Theme.ink; font.pixelSize: Theme.px(14); lineHeight: 1.1
            }
        }

        Rectangle {
            id: project
            anchors.top: head.bottom; anchors.topMargin: 12
            width: parent.width
            visible: !!root.info.project
            height: visible ? projectText.implicitHeight + 20 : 0
            radius: 10
            color: Theme.tint(Theme.warning, 0.12)
            border.color: Theme.alpha(Theme.warning, 0.45)
            Accessible.role: Accessible.StaticText
            Accessible.name: projectText.text
            Icon { x: 12; y: 10; name: "warning"; size: 16; color: Theme.warning }
            Text {
                id: projectText
                x: 36; y: 10; width: parent.width - 48
                text: p.t("This looks like a software project. Moving its files can stop it from building or running.")
                wrapMode: Text.WordWrap
                color: Theme.ink; font.pixelSize: Theme.px(13)
            }
        }

        Flickable {
            anchors.top: project.bottom; anchors.topMargin: 14
            anchors.bottom: buttons.top; anchors.bottomMargin: 14
            width: parent.width
            contentHeight: body.implicitHeight
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }

            Column {
                id: body
                width: parent.width
                spacing: 14

                Text {
                    visible: root.groups.length > 0
                    text: p.t("WILL MOVE INTO")
                    color: Theme.faint; font.pixelSize: Theme.px(12); font.weight: Font.DemiBold; font.letterSpacing: 0.6
                }
                // The kind folders as cards: tick to move, click to list the files.
                Flow {
                    width: parent.width
                    spacing: 10
                    Repeater {
                        model: root.groups
                        delegate: Rectangle {
                            id: card
                            required property var modelData
                            readonly property bool on: root.off.indexOf(modelData.folder) < 0
                            readonly property bool picked: root.picked === modelData.folder
                            width: 142; height: 118; radius: 14
                            color: picked ? Theme.tint(Theme.deep(modelData.kind), Theme.dark ? 0.22 : 0.10)
                                          : (hover.hovered ? Theme.hover : Theme.sunken)
                            border.color: picked ? Theme.deep(modelData.kind) : Theme.line
                            border.width: picked ? 2 : 1
                            opacity: on ? 1 : 0.55
                            Accessible.role: Accessible.Button
                            Accessible.name: modelData.folder + ", " + modelData.countText
                            Accessible.onPressAction: root.picked = modelData.folder
                            HoverHandler { id: hover }
                            TapHandler { onTapped: root.picked = card.modelData.folder }
                            MiniFolder { x: 14; y: 14; kind: card.modelData.kind; size: 34 }
                            TickBox {
                                x: parent.width - width - 12; y: 12
                                checked: card.on
                                label: p.t("Move files into ") + card.modelData.folder
                                onToggled: root.toggle(card.modelData.folder)
                            }
                            Rectangle {
                                visible: !!card.modelData["new"]
                                x: 14; y: 56; height: 18; width: newText.implicitWidth + 12; radius: 9
                                color: Theme.tint(Theme.accent, 0.16)
                                Text { id: newText; anchors.centerIn: parent; text: p.t("New")
                                       color: Theme.accentText; font.pixelSize: Theme.px(11); font.weight: Font.DemiBold }
                            }
                            Text {
                                x: 14; y: 78; width: parent.width - 28
                                text: card.modelData.folder
                                elide: Text.ElideRight
                                color: Theme.ink; font.pixelSize: Theme.px(14); font.weight: Font.DemiBold
                            }
                            Text {
                                x: 14; y: 97; width: parent.width - 28
                                text: card.on ? card.modelData.countText : p.t("Stay where they are")
                                elide: Text.ElideRight
                                color: Theme.muted; font.pixelSize: Theme.px(12)
                            }
                        }
                    }
                }

                // The files of the card picked.
                Rectangle {
                    readonly property var group: {
                        for (let i = 0; i < root.groups.length; i++)
                            if (root.groups[i].folder === root.picked) return root.groups[i]
                        return null
                    }
                    visible: !!group
                    width: parent.width
                    height: visible ? files.implicitHeight + 24 : 0
                    radius: 12
                    color: Theme.sunken
                    Accessible.role: Accessible.List
                    Accessible.name: group ? p.t("Will move to ") + group.folder : ""
                    Column {
                        id: files
                        x: 14; y: 12; width: parent.width - 28
                        spacing: 6
                        Text {
                            text: parent.parent.group ? parent.parent.group.folder + " — " + parent.parent.group.countText : ""
                            color: Theme.ink; font.pixelSize: Theme.px(13); font.weight: Font.DemiBold
                        }
                        Flow {
                            width: parent.width
                            spacing: 6
                            Repeater {
                                model: files.parent.group ? files.parent.group.files : []
                                delegate: Rectangle {
                                    required property string modelData
                                    width: Math.min(fileName.implicitWidth + 16, files.width)
                                    height: 24; radius: 12
                                    color: Theme.card
                                    border.color: Theme.line
                                    Accessible.role: Accessible.ListItem
                                    Accessible.name: modelData
                                    Text { id: fileName; x: 8; width: parent.width - 16
                                           anchors.verticalCenter: parent.verticalCenter
                                           text: parent.modelData; elide: Text.ElideMiddle
                                           color: Theme.muted; font.pixelSize: Theme.px(12) }
                                }
                            }
                        }
                    }
                }

                // The safety check, in one line.
                Rectangle {
                    width: parent.width
                    height: checkedText.implicitHeight + 20
                    radius: 10
                    color: Theme.successFill
                    border.color: Theme.successLine
                    Accessible.role: Accessible.StaticText
                    Accessible.name: checkedText.text
                    Icon { x: 12; y: 10; name: "shield"; size: 16; color: Theme.successText }
                    Text {
                        id: checkedText
                        x: 36; y: 10; width: parent.width - 48
                        text: root.info.checked || ""
                        wrapMode: Text.WordWrap
                        color: Theme.ink; font.pixelSize: Theme.px(13)
                    }
                }

                // What stays, and why.
                Rectangle {
                    visible: root.staying.length > 0
                    width: parent.width
                    height: 36; radius: 10
                    color: stayHover.hovered ? Theme.hover : "transparent"
                    Accessible.role: Accessible.Button
                    Accessible.name: stayingLabel.text
                    Accessible.onPressAction: root.showStaying = !root.showStaying
                    HoverHandler { id: stayHover }
                    TapHandler { onTapped: root.showStaying = !root.showStaying }
                    Icon { x: 6; anchors.verticalCenter: parent.verticalCenter; name: "chevron"; size: 14
                           color: Theme.muted; rotation: root.showStaying ? 90 : 0 }
                    Text {
                        id: stayingLabel
                        x: 28; anchors.verticalCenter: parent.verticalCenter
                        text: p.t("Staying where they are") + " (" + (root.info.stayingCount || 0) + ")"
                        color: Theme.ink; font.pixelSize: Theme.px(14); font.weight: Font.DemiBold
                    }
                }
                Column {
                    visible: root.showStaying
                    width: parent.width
                    spacing: 12
                    Repeater {
                        model: root.staying
                        delegate: Column {
                            id: reason
                            required property var modelData
                            x: 28; width: body.width - 28
                            spacing: 3
                            Accessible.role: Accessible.Grouping
                            Accessible.name: modelData.title
                            Text { text: reason.modelData.title + " · " + reason.modelData.files.length
                                   color: Theme.ink; font.pixelSize: Theme.px(13); font.weight: Font.DemiBold }
                            Text { width: parent.width; text: reason.modelData.why; wrapMode: Text.WordWrap
                                   color: Theme.muted; font.pixelSize: Theme.px(12) }
                            Text { width: parent.width; text: reason.modelData.files.join(", "); wrapMode: Text.WordWrap
                                   color: Theme.faint; font.pixelSize: Theme.px(12)
                                   Accessible.role: Accessible.StaticText; Accessible.name: text }
                        }
                    }
                }
            }
        }

        Row {
            id: buttons
            anchors.bottom: parent.bottom
            anchors.right: parent.right
            spacing: 8
            PillButton { text: root.info.state === "plan" ? p.t("Cancel") : p.t("Close"); onClicked: root.close() }
            PillButton {
                visible: root.info.state === "plan"
                enabled: root.moving > 0
                text: (root.info.buttons || [])[root.moving] || p.t("Tidy")
                primary: true
                onClicked: root.run()
            }
        }
    }
}
