// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick

// Properties (P11-T37, Ctrl+I): facts, permissions, "Allow running as a
// program" and the app that opens files of this kind. Permission changes
// are operations, so Undo puts them back. With Previous versions turned on
// (P13-T03) a Versions tab lists earlier copies from the system's snapshots.
Sheet {
    id: root
    property var info: ({ name: "", mode: 0, apps: [] })
    title: p.t("Properties")
    cardWidth: 500

    readonly property int mode: root.info.mode || 0
    readonly property bool folder: !!root.info.folder
    readonly property bool canChange: !!root.info.canChange
    readonly property var versions: root.info.versions || null
    property string tab: "general"
    onVersionsChanged: if (!root.versions) root.tab = "general"

    // 0 none, 1 read, 2 read and write, for the class at `shift` (6, 3, 0).
    function access(shift) {
        const bits = (root.mode >> shift) & 7
        return (bits & 2) ? "rw" : ((bits & 4) ? "r" : "none")
    }
    function setAccess(shift, value) {
        let bits = value === "rw" ? 6 : (value === "r" ? 4 : 0)
        // Folders: reading includes going in. Files keep their run bit.
        if (root.folder) bits |= bits ? 1 : 0
        else bits |= (root.mode >> shift) & 1
        const next = (root.mode & ~(7 << shift)) | (bits << shift)
        p.activate("win.set-mode", next.toString(8))
    }
    readonly property bool executable: (root.mode & 64) !== 0
    function setExecutable(on) {
        let next = root.mode & ~73
        if (on) {
            next |= 64
            if (root.mode & 32) next |= 8
            if (root.mode & 4) next |= 1
        }
        p.activate("win.set-mode", next.toString(8))
    }

    Column {
        width: parent.width
        spacing: 14

        Text { width: parent.width; text: root.info.name || ""; color: Theme.ink; font.pixelSize: Theme.px(17)
               font.weight: Font.DemiBold; elide: Text.ElideMiddle
               Accessible.role: Accessible.Heading; Accessible.name: text }

        Segmented {
            visible: !!root.versions
            name: p.t("Properties sections")
            padding: 22
            current: root.tab
            options: [
                { id: "general", label: p.t("General"), a11y: p.t("General") },
                { id: "versions", label: p.t("Versions"), a11y: p.t("Versions") }
            ]
            onPicked: id => root.tab = id
        }

        Column {
            width: parent.width
            spacing: 14
            visible: root.tab === "general"

            Grid {
                columns: 2
                columnSpacing: 16
                rowSpacing: 6
                Repeater {
                    model: [
                        [p.t("Kind"), root.info.kind],
                        [p.t("Size"), root.info.size],
                        [p.t("Where"), root.info.where],
                        [p.t("Points to"), root.info.target],
                        [p.t("Modified"), root.info.modified],
                        [p.t("Opened"), root.info.accessed],
                        [p.t("Created"), root.info.created],
                        [p.t("Owner"), root.info.owner],
                        [p.t("Group"), root.info.group]
                    ].filter(f => f[1]).reduce((all, f) => all.concat(f), [])
                    delegate: Text {
                        required property var modelData
                        required property int index
                        width: index % 2 ? root.cardWidth - 150 : 90
                        text: String(modelData)
                        color: index % 2 ? Theme.ink : Theme.muted
                        font.pixelSize: Theme.px(13)
                        elide: Text.ElideMiddle
                        horizontalAlignment: index % 2 ? Text.AlignLeft : Text.AlignRight
                    }
                }
            }

            Text { visible: !root.info.symlink; text: p.t("Permissions"); color: Theme.ink; font.pixelSize: Theme.px(14)
                   font.weight: Font.DemiBold; topPadding: 4 }
            Text { visible: !root.info.symlink && !root.canChange; width: parent.width; wrapMode: Text.WordWrap
                   text: p.t("Only the owner can change these."); color: Theme.muted; font.pixelSize: Theme.px(13) }
            Repeater {
                model: root.info.symlink ? [] : [
                    { label: p.t("You (owner)"), shift: 6 },
                    { label: p.t("Group"), shift: 3 },
                    { label: p.t("Others"), shift: 0 }
                ]
                delegate: Item {
                    id: permRow
                    required property var modelData
                    width: parent.width
                    height: 38
                    Text { anchors.verticalCenter: parent.verticalCenter; text: permRow.modelData.label
                           color: Theme.ink; font.pixelSize: Theme.px(13) }
                    Segmented {
                        anchors.right: parent.right
                        anchors.verticalCenter: parent.verticalCenter
                        padding: 18
                        enabled: root.canChange
                        opacity: enabled ? 1 : 0.5
                        name: p.t("Access for ") + permRow.modelData.label
                        current: root.access(permRow.modelData.shift)
                        options: [
                            { id: "none", label: p.t("None"), a11y: p.t("None") },
                            { id: "r", label: p.t("Read"), a11y: p.t("Read only") },
                            { id: "rw", label: p.t("Read and Write"), a11y: p.t("Read and write") }
                        ]
                        onPicked: id => { if (id !== root.access(permRow.modelData.shift)) root.setAccess(permRow.modelData.shift, id) }
                    }
                }
            }
            Row {
                visible: !root.folder && !root.info.symlink
                spacing: 10
                TickBox {
                    anchors.verticalCenter: parent.verticalCenter
                    checked: root.executable
                    enabled: root.canChange
                    label: p.t("Allow running as a program")
                    onToggled: root.setExecutable(!root.executable)
                }
                Text { anchors.verticalCenter: parent.verticalCenter; text: p.t("Allow running as a program")
                       color: Theme.ink; font.pixelSize: Theme.px(13) }
            }

            Text { visible: (root.info.apps || []).length > 0; text: p.t("Opens with"); color: Theme.ink
                   font.pixelSize: Theme.px(14); font.weight: Font.DemiBold; topPadding: 4 }
            Text { visible: (root.info.apps || []).length > 0; width: parent.width; wrapMode: Text.WordWrap
                   text: p.t("The app you choose opens every file of this kind."); color: Theme.muted; font.pixelSize: Theme.px(13) }
            Flow {
                width: parent.width
                spacing: 6
                Repeater {
                    model: root.info.apps || []
                    delegate: Rectangle {
                        id: appRow
                        required property string modelData
                        required property int index
                        readonly property bool chosen: index === root.info.defaultApp
                        width: appText.implicitWidth + 28; height: 32; radius: 16
                        color: chosen ? Theme.alpha(Theme.accent, 0.16) : (appHover.hovered ? Theme.hover : Theme.track)
                        border.color: chosen ? Theme.accent : "transparent"
                        Accessible.role: Accessible.RadioButton
                        Accessible.name: modelData
                        Accessible.checkable: true
                        Accessible.checked: chosen
                        Accessible.onPressAction: p.activate("win.set-default-app", String(index))
                        Text { id: appText; anchors.centerIn: parent; text: appRow.modelData; color: Theme.ink; font.pixelSize: Theme.px(13) }
                        HoverHandler { id: appHover }
                        TapHandler { onTapped: p.activate("win.set-default-app", String(appRow.index)) }
                    }
                }
            }
        }

        Column {
            id: versionsPage
            width: parent.width
            spacing: 10
            visible: root.tab === "versions" && !!root.versions
            readonly property var list: root.versions ? (root.versions.list || []) : []
            readonly property bool looking: !!(root.versions && root.versions.looking)
            readonly property bool kept: !!(root.versions && root.versions.kept)
            readonly property string locked: root.versions ? (root.versions.locked || "") : ""

            Text { width: parent.width; wrapMode: Text.WordWrap; color: Theme.muted; font.pixelSize: Theme.px(13)
                   visible: versionsPage.looking && versionsPage.list.length === 0
                   text: p.t("Looking for earlier copies…") }
            Text { width: parent.width; wrapMode: Text.WordWrap; color: Theme.ink; font.pixelSize: Theme.px(14)
                   font.weight: Font.DemiBold
                   visible: !versionsPage.looking && !versionsPage.kept
                   text: p.t("No snapshots on this disk")
                   Accessible.role: Accessible.Heading; Accessible.name: text }
            Text { width: parent.width; wrapMode: Text.WordWrap; color: Theme.muted; font.pixelSize: Theme.px(13)
                   visible: !versionsPage.looking && !versionsPage.kept
                   text: root.versions ? (root.versions.help || "") : "" }
            Text { width: parent.width; wrapMode: Text.WordWrap; color: Theme.muted; font.pixelSize: Theme.px(13)
                   visible: !versionsPage.looking && versionsPage.kept && versionsPage.list.length === 0 && !versionsPage.locked
                   text: p.t("No earlier copies: every snapshot holds this item as it is now.") }
            // Snapper keeps snapshots here, readable by root only (ADR 0021):
            // the one command that lets this user read them.
            Text { width: parent.width; wrapMode: Text.WordWrap; color: Theme.ink; font.pixelSize: Theme.px(14)
                   font.weight: Font.DemiBold
                   visible: !versionsPage.looking && versionsPage.locked !== "" && versionsPage.list.length === 0
                   text: p.t("Only the administrator can read these snapshots")
                   Accessible.role: Accessible.Heading; Accessible.name: text }
            Text { width: parent.width; wrapMode: Text.WordWrap; color: Theme.muted; font.pixelSize: Theme.px(13)
                   visible: !versionsPage.looking && versionsPage.locked !== "" && versionsPage.list.length === 0
                   text: p.t("Snapper keeps snapshots of this disk, but only for the administrator. To see your earlier copies here, run this once in a terminal:") }
            TextEdit { width: parent.width; wrapMode: TextEdit.WrapAnywhere; readOnly: true; selectByMouse: true
                       color: Theme.ink; font.family: "monospace"; font.pixelSize: Theme.px(12)
                       selectionColor: Theme.alpha(Theme.accent, 0.35); selectedTextColor: Theme.ink
                       visible: !versionsPage.looking && versionsPage.locked !== "" && versionsPage.list.length === 0
                       text: versionsPage.locked
                       Accessible.role: Accessible.StaticText; Accessible.name: text }

            ListView {
                id: versionList
                width: parent.width
                height: Math.min(contentHeight, 6 * 60)
                visible: count > 0
                clip: true
                spacing: 6
                interactive: contentHeight > height
                model: versionsPage.list
                Accessible.role: Accessible.List
                Accessible.name: p.t("Earlier copies")
                delegate: Rectangle {
                    id: versionRow
                    required property var modelData
                    required property int index
                    width: versionList.width
                    height: 54
                    radius: 10
                    color: Theme.track
                    Accessible.role: Accessible.ListItem
                    Accessible.name: p.t("Copy from") + " " + modelData.modified
                    Column {
                        anchors.left: parent.left
                        anchors.leftMargin: 12
                        anchors.verticalCenter: parent.verticalCenter
                        width: parent.width - versionButtons.width - 36
                        spacing: 2
                        Text { width: parent.width; text: versionRow.modelData.modified; color: Theme.ink
                               font.pixelSize: Theme.px(13); font.weight: Font.DemiBold; elide: Text.ElideRight }
                        Text {
                            width: parent.width
                            elide: Text.ElideRight
                            color: Theme.muted
                            font.pixelSize: Theme.px(12)
                            text: [versionRow.modelData.taken ? p.t("Snapshot") + " " + versionRow.modelData.taken
                                                              : versionRow.modelData.snapshot,
                                   versionRow.modelData.size].filter(t => t).join(" · ")
                        }
                    }
                    Row {
                        id: versionButtons
                        anchors.right: parent.right
                        anchors.rightMargin: 10
                        anchors.verticalCenter: parent.verticalCenter
                        spacing: 6
                        PillButton {
                            text: p.t("Open")
                            Accessible.name: p.t("Open the copy from") + " " + versionRow.modelData.modified
                            onClicked: p.activate("win.version-open", String(versionRow.index))
                        }
                        PillButton {
                            text: p.t("Restore")
                            Accessible.name: p.t("Restore the copy from") + " " + versionRow.modelData.modified
                            onClicked: p.activate("win.version-restore", String(versionRow.index))
                        }
                    }
                }
            }

            Text { width: parent.width; wrapMode: Text.WordWrap; color: Theme.muted; font.pixelSize: Theme.px(12)
                   visible: versionsPage.list.length > 0
                   text: p.t("Copies open read-only. Restore puts the current item in the Trash; Undo brings it back.") }
        }

        Row {
            anchors.right: parent.right
            PillButton { text: p.t("Close"); primary: true; onClicked: root.close() }
        }
    }
}
