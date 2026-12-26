// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import QtQuick.Controls.Basic

// OneDrive pages (plan §4.6): Shared with me, Activity, and browsing an
// account kept online only. Files open as a downloaded copy.
Rectangle {
    id: root
    property var cloud: ({ page: "" })
    readonly property string page: cloud.page || ""
    readonly property var browse: cloud.browse || ({ trail: [], items: [] })
    readonly property var shared: cloud.shared || []
    readonly property var activity: cloud.activity || []
    property string filter: "all"
    color: Theme.pane
    Accessible.role: Accessible.Pane
    Accessible.name: page === "shared" ? p.t("Shared with me") : page === "activity" ? p.t("OneDrive activity") : p.t("OneDrive")

    function size(n) { return !n ? "" : n > 1073741824 ? (n / 1073741824).toFixed(1) + " GB" : n > 1048576 ? (n / 1048576).toFixed(1) + " MB" : Math.max(1, Math.round(n / 1024)) + " KB" }
    function date(s) { return s ? new Date(s).toLocaleDateString(Qt.locale(), Locale.ShortFormat) : "" }
    function when(at) { return new Date(at * 1000).toLocaleString(Qt.locale(), Locale.ShortFormat) }
    function account() { return root.browse.account || ((root.cloud.accounts || [])[0] || {}).id || "" }

    Column {
        x: 28; y: 18
        width: parent.width - 56
        spacing: 12
        Text {
            text: root.page === "shared" ? p.t("Shared with me") : root.page === "activity" ? p.t("Activity") : p.t("OneDrive")
            color: Theme.ink; font.pixelSize: Theme.px(22); font.weight: Font.Bold
        }

        // Browse: where we are
        Row {
            visible: root.page === "browse"
            spacing: 6
            PillButton { visible: root.browse.trail.length > 0; text: p.t("Up"); onClicked: p.activate("win.cloud-browse", "..") }
            Text { anchors.verticalCenter: parent.verticalCenter; color: Theme.muted; font.pixelSize: Theme.px(13)
                   text: "/" + root.browse.trail.map(t => t.name).join("/") }
        }

        // Activity: filters
        Segmented {
            visible: root.page === "activity"
            name: p.t("Show")
            options: [{ id: "all", label: p.t("All") }, { id: "upload", label: p.t("Uploads") },
                      { id: "download", label: p.t("Downloads") }, { id: "error", label: p.t("Problems") }]
            current: root.filter
            onPicked: id => root.filter = id
        }
    }

    ListView {
        id: list
        x: 20; y: 120
        width: parent.width - 40
        height: parent.height - 130
        clip: true
        spacing: 2
        Accessible.role: Accessible.List
        Accessible.name: root.Accessible.name
        model: root.page === "activity" ? root.activity.filter(a => root.filter === "all" || a.kind === root.filter)
             : root.page === "shared" ? root.shared : (root.browse.items || [])
        ScrollBar.vertical: ScrollBar {}
        delegate: Rectangle {
            id: row
            required property var modelData
            width: ListView.view.width; height: 48; radius: 10
            color: rowHover.hovered ? Theme.hover : "transparent"
            readonly property bool isActivity: root.page === "activity"
            readonly property bool folder: !!modelData.folder
            Accessible.role: Accessible.Button
            Accessible.name: isActivity ? modelData.kind + " " + modelData.path : modelData.name
            Accessible.onPressAction: row.go()
            function go() {
                if (row.isActivity) return
                if (row.folder && root.page === "browse") p.activate("win.cloud-browse", row.modelData.id + "|" + row.modelData.name)
                else if (!row.folder) {
                    // Shared items live in their owner's drive: "drive/item".
                    const remote = row.modelData.remote || null
                    const target = remote && remote.parentReference ? remote.parentReference.driveId + "/" + remote.id : row.modelData.id
                    p.activate("win.cloud-open-online", root.account() + "|" + target)
                }
            }
            Icon {
                x: 10; anchors.verticalCenter: parent.verticalCenter; size: 20
                name: row.isActivity ? (row.modelData.kind === "upload" ? "up" : row.modelData.kind === "download" ? "download"
                                        : row.modelData.kind === "error" ? "warning" : row.modelData.kind === "delete" ? "trash" : "sync")
                                     : (row.folder ? "folder" : "document")
                color: row.isActivity && row.modelData.kind === "error" ? Theme.danger : Theme.accentText
            }
            Column {
                x: 42; anchors.verticalCenter: parent.verticalCenter
                width: parent.width - 260
                Text { width: parent.width; elide: Text.ElideMiddle; color: Theme.ink; font.pixelSize: Theme.px(14)
                       text: row.isActivity ? row.modelData.path : row.modelData.name }
                Text { width: parent.width; elide: Text.ElideRight; color: Theme.muted; font.pixelSize: Theme.px(11)
                       text: row.isActivity ? (row.modelData.detail || "") : (root.size(row.modelData.size) + "  " + root.date(row.modelData.modified)) }
            }
            Text { visible: row.isActivity; anchors.right: parent.right; anchors.rightMargin: 12; anchors.verticalCenter: parent.verticalCenter
                   text: row.isActivity ? root.when(row.modelData.at) : ""; color: Theme.faint; font.pixelSize: Theme.px(12) }
            Row {
                visible: !row.isActivity
                anchors.right: parent.right; anchors.rightMargin: 8; anchors.verticalCenter: parent.verticalCenter
                spacing: 6
                PillButton { visible: root.page === "shared" && row.folder; text: p.t("Add to My OneDrive")
                             onClicked: p.activate("win.cloud-shortcut-add", JSON.stringify({ account: root.account(),
                                 drive: ((row.modelData.remote || {}).parentReference || {}).driveId || "",
                                 item: (row.modelData.remote || {}).id || row.modelData.id, name: row.modelData.name })) }
                PillButton { visible: String(row.modelData.webUrl || "").startsWith("https://"); text: p.t("View Online")
                             onClicked: Qt.openUrlExternally(row.modelData.webUrl) }
            }
            HoverHandler { id: rowHover }
            TapHandler { onDoubleTapped: row.go() }
        }
        Text { anchors.centerIn: parent; visible: list.count === 0; color: Theme.muted; font.pixelSize: Theme.px(14)
               text: root.page === "activity" ? p.t("Nothing yet.") : p.t("Nothing here.") }
    }
}
