// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import QtQuick.Controls.Basic

// Choose folders (selective sync, plan §4.5): the account's folders with
// tick boxes; open a folder to choose inside it. Nothing ticked means
// everything syncs.
Sheet {
    id: root
    property var info: ({ account: null })
    property var cloud: ({ folders: {} })
    readonly property var account: info.account || null
    property var chosen: []
    property var trail: []          // [{id, name, path}]
    readonly property string here: trail.length ? trail[trail.length - 1].id : ""
    readonly property string herePath: trail.length ? trail[trail.length - 1].path : ""
    readonly property var list: account ? (cloud.folders[account.id + "|" + here] || null) : null
    title: p.t("Choose Folders")
    cardWidth: 520
    cardHeight: 560
    onVisibleChanged: if (visible && account) { chosen = (account.selected || []).slice(); trail = [] }

    function pathOf(name) { return herePath ? herePath + "/" + name : name }
    function isChosen(path) { return root.chosen.some(c => c === path || path.startsWith(c + "/")) }
    function toggle(path) {
        let next = root.chosen.filter(c => c !== path && !c.startsWith(path + "/"))
        if (!root.isChosen(path)) next.push(path)
        root.chosen = next
    }
    function open(item) {
        root.trail = root.trail.concat([{ id: item.id, name: item.name, path: root.pathOf(item.name) }])
        p.activate("win.cloud-folders", root.account.id + "|" + item.id)
    }

    Column {
        width: parent.width
        spacing: 10
        Text { width: parent.width; wrapMode: Text.WordWrap; color: Theme.muted; font.pixelSize: Theme.px(12)
               text: p.t("Tick the folders to keep on this computer. With none ticked, everything syncs. Unticked folders stay in OneDrive.") }
        Row {
            spacing: 6
            PillButton { visible: root.trail.length > 0; text: p.t("Up")
                         onClicked: root.trail = root.trail.slice(0, root.trail.length - 1) }
            Text { anchors.verticalCenter: parent.verticalCenter; text: "/" + root.herePath; color: Theme.ink; font.pixelSize: Theme.px(13) }
        }
        Rectangle {
            width: parent.width; height: 330; radius: 10
            color: Theme.pane; border.color: Theme.line
            Text { anchors.centerIn: parent; visible: root.list === null; text: p.t("Loading…"); color: Theme.muted }
            Text { anchors.centerIn: parent; visible: root.list !== null && root.list.length === 0; text: p.t("No folders here"); color: Theme.muted }
            ListView {
                anchors.fill: parent; anchors.margins: 6
                clip: true
                model: root.list || []
                Accessible.role: Accessible.List
                Accessible.name: p.t("Folders in OneDrive")
                delegate: Item {
                    id: row
                    required property var modelData
                    width: ListView.view.width; height: 38
                    readonly property string path: root.pathOf(modelData.name)
                    TickBox { x: 6; anchors.verticalCenter: parent.verticalCenter; label: row.modelData.name
                              checked: root.isChosen(row.path); onToggled: root.toggle(row.path) }
                    Icon { x: 38; anchors.verticalCenter: parent.verticalCenter; name: "folder"; size: 18; color: Theme.accentText }
                    Text { x: 64; anchors.verticalCenter: parent.verticalCenter; width: parent.width - 150; elide: Text.ElideRight
                           text: row.modelData.name; color: Theme.ink; font.pixelSize: Theme.px(14) }
                    IconButton { anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter
                                 width: 28; height: 28; flat: true; icon: "chevron"; iconSize: 13
                                 label: p.t("Open ") + row.modelData.name; onClicked: root.open(row.modelData) }
                }
            }
        }
        Row {
            anchors.right: parent.right
            spacing: 8
            PillButton { text: p.t("Cancel"); onClicked: root.close() }
            PillButton { text: p.t("Save"); primary: true
                         onClicked: { p.activate("win.cloud-setup", JSON.stringify({ id: root.account.id, selected: root.chosen })); root.close() } }
        }
    }
}
