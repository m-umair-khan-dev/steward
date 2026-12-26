// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import QtQuick.Controls.Basic

// The cloud status flyout (ADR 0017, plan §4.4): the account, storage, state,
// recent activity and the main actions. Opened from the header's cloud
// button when the folder is in OneDrive.
Popup {
    id: root
    property var account: null
    property var activity: []
    readonly property var status: account ? (account.status || {}) : {}
    width: 360
    padding: 16
    onOpened: if (account) p.activate("win.cloud-activity", account.id)
    background: Rectangle {
        radius: 14
        color: Theme.card
        border.color: Theme.line
        layer.enabled: Theme.effects
        layer.samplerName: "tex"
        layer.effect: FxShadow { shadowOpacity: 0.22; shadowBlur: 0.8; shadowVerticalOffset: 6 }
    }
    function gb(bytes) { return (bytes / 1073741824).toFixed(bytes < 10737418240 ? 1 : 0) + " GB" }
    function stateText() {
        const s = root.status
        switch (s.state) {
        case "syncing": return p.t("Syncing") + (s.total ? " · " + (s.total - s.done) + p.t(" left") : "")
        case "paused": return p.t("Paused") + (s.message ? ": " + p.t(s.message) : "")
        case "offline": return p.t("Offline; changes will sync later")
        case "signin": return p.t("Signed out: sign in again")
        case "confirm": return p.t("Many deletions are waiting for your answer")
        case "error": return s.message || p.t("Needs attention")
        }
        return (s.problems || []).length ? (s.problems.length + p.t(" items need attention")) : p.t("Up to date")
    }
    function when(at) {
        const d = new Date(at * 1000)
        return d.toLocaleTimeString(Qt.locale(), Locale.ShortFormat)
    }

    contentItem: Column {
        spacing: 12
        Accessible.role: Accessible.Pane
        Accessible.name: p.t("OneDrive")
        Row {
            spacing: 10
            Icon { name: root.account && root.account.kind === "library" ? "building" : "cloud"; size: 28; color: Theme.accentText }
            Column {
                Text { text: root.account ? root.account.name : ""; color: Theme.ink; font.pixelSize: Theme.px(15); font.weight: Font.Bold }
                Text { text: root.account ? root.account.email : ""; color: Theme.muted; font.pixelSize: Theme.px(12) }
            }
        }
        // Storage
        Column {
            width: parent.width
            spacing: 4
            visible: (root.status.quotaTotal || 0) > 0
            Rectangle {
                width: parent.width; height: 6; radius: 3; color: Theme.track
                Accessible.role: Accessible.ProgressBar
                Accessible.name: p.t("Storage used")
                Rectangle { height: 6; radius: 3; color: Theme.accentFill
                            width: parent.width * Math.min(1, (root.status.quotaUsed || 0) / Math.max(1, root.status.quotaTotal || 1)) }
            }
            Text { text: root.gb(root.status.quotaUsed || 0) + p.t(" of ") + root.gb(root.status.quotaTotal || 0) + p.t(" used")
                   color: Theme.muted; font.pixelSize: Theme.px(12) }
        }
        // State
        Row {
            spacing: 8
            CloudBadge { anchors.verticalCenter: parent.verticalCenter
                         state: root.status.state === "syncing" ? "syncing" : (root.status.state === "error" || root.status.state === "signin" ? "error" : "available") }
            Text { width: 300; wrapMode: Text.WordWrap; text: root.stateText(); color: Theme.ink; font.pixelSize: Theme.px(13) }
        }
        PillButton {
            visible: root.status.state === "confirm"
            text: p.t("Review deletions…")
            primary: true
            onClicked: { root.close(); p.activate("win.cloud-deletions-ask", root.account.id) }
        }
        PillButton {
            visible: root.status.state === "signin"
            text: p.t("Sign in again")
            primary: true
            onClicked: { root.close(); p.activate("win.cloud-add", "") }
        }
        // Open documents whose newer version waits until they are closed
        Repeater {
            model: (root.status.waiting || []).slice(0, 5)
            delegate: Text {
                required property string modelData
                width: 328; wrapMode: Text.WordWrap
                text: modelData + " — " + p.t("Open on this computer. OneDrive has a newer version; close it to get that one too.")
                textFormat: Text.PlainText
                color: Theme.ink
                font.pixelSize: Theme.px(12)
            }
        }
        // Documents locked for others while they are open here
        Repeater {
            model: (root.status.locked || []).slice(0, 5)
            delegate: Text {
                required property string modelData
                width: 328; wrapMode: Text.WordWrap
                text: modelData + " — " + p.t("Locked for others while you have it open.")
                textFormat: Text.PlainText
                color: Theme.muted
                font.pixelSize: Theme.px(12)
            }
        }
        // Documents someone else is using
        Repeater {
            model: (root.status.inUse || []).slice(0, 3)
            delegate: Column {
                id: busy
                required property string modelData
                width: 328
                spacing: 6
                Text {
                    width: parent.width; wrapMode: Text.WordWrap
                    text: busy.modelData + " — " + p.t("Waiting: in use by someone else. Your changes are sent once it is free. To work on it together, view it online.")
                    textFormat: Text.PlainText
                    color: Theme.ink
                    font.pixelSize: Theme.px(12)
                }
                PillButton { text: p.t("View Online"); Accessible.name: p.t("View Online") + " " + busy.modelData
                             onClicked: { root.close(); p.activate("win.cloud-view-online", root.account.root + "/" + busy.modelData) } }
            }
        }
        // Files both sides changed: this computer's version is in the history
        Repeater {
            model: (root.status.clashes || []).slice(0, 3)
            delegate: Column {
                id: clash
                required property string modelData
                width: 328
                spacing: 6
                Text {
                    width: parent.width; wrapMode: Text.WordWrap
                    text: clash.modelData + " — " + p.t("Someone else changed this too. Your version is in its Version History.")
                    textFormat: Text.PlainText
                    color: Theme.ink
                    font.pixelSize: Theme.px(12)
                }
                Row {
                    spacing: 6
                    PillButton { text: p.t("Use Mine"); Accessible.name: p.t("Use Mine") + " " + clash.modelData
                                 onClicked: p.activate("win.cloud-clash", root.account.root + "/" + clash.modelData + "|mine") }
                    PillButton { text: p.t("Keep Theirs"); Accessible.name: p.t("Keep Theirs") + " " + clash.modelData
                                 onClicked: p.activate("win.cloud-clash", root.account.root + "/" + clash.modelData + "|theirs") }
                }
            }
        }
        // Problems (names OneDrive refuses, files that failed)
        Repeater {
            model: (root.status.problems || []).slice(0, 5)
            delegate: Text {
                required property var modelData
                width: 328; elide: Text.ElideMiddle
                text: "⚠ " + modelData[0] + " — " + modelData[1]
                color: Theme.dangerText
                font.pixelSize: Theme.px(12)
                Accessible.name: modelData[0] + ": " + modelData[1]
            }
        }
        // Recent activity
        Text { text: p.t("Recent activity"); color: Theme.muted; font.pixelSize: Theme.px(12); font.weight: Font.DemiBold
               visible: root.activity.length > 0 }
        Column {
            width: parent.width
            spacing: 4
            Accessible.role: Accessible.List
            Accessible.name: p.t("Recent activity")
            Repeater {
                model: root.activity.slice(0, 8)
                delegate: Row {
                    required property var modelData
                    spacing: 8
                    Icon { name: modelData.kind === "upload" ? "up" : modelData.kind === "download" ? "download"
                                 : modelData.kind === "error" ? "warning" : modelData.kind === "delete" ? "trash" : "sync"
                           size: 14; color: modelData.kind === "error" ? Theme.danger : Theme.muted }
                    Text { width: 250; elide: Text.ElideMiddle; text: modelData.path; color: Theme.ink; font.pixelSize: Theme.px(12) }
                    Text { text: root.when(modelData.at); color: Theme.faint; font.pixelSize: Theme.px(11) }
                }
            }
        }
        Flow {
            width: parent.width
            spacing: 6
            PillButton { text: p.t("Open Folder"); onClicked: { root.close(); p.activate("win.go-to", root.account.root) } }
            PillButton { text: p.t("Activity"); onClicked: { root.close(); p.activate("win.cloud-page", "activity|" + root.account.id) } }
            PillButton {
                text: root.status.state === "paused" ? p.t("Resume") : p.t("Pause…")
                onClicked: root.status.state === "paused" ? p.activate("win.cloud-resume", root.account.id) : pauseMenu.popup()
                MenuPopup {
                    id: pauseMenu
                    model: [
                        { text: p.t("Pause for 2 hours"), action: "win.cloud-pause", param: root.account ? root.account.id + "|7200" : "" },
                        { text: p.t("Pause for 8 hours"), action: "win.cloud-pause", param: root.account ? root.account.id + "|28800" : "" },
                        { text: p.t("Pause for 24 hours"), action: "win.cloud-pause", param: root.account ? root.account.id + "|86400" : "" }
                    ]
                }
            }
            PillButton { text: p.t("Settings"); onClicked: { root.close(); p.activate("win.cloud-preferences", "") } }
        }
    }
}
