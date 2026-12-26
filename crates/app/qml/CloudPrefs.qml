// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import QtQuick.Controls.Basic

// Preferences › Cloud (ADR 0017, plan §4.7): accounts, sync, files,
// conflicts and exclusions. Settings live in the OneDrive client; every
// change goes through win.cloud-settings.
Column {
    id: root
    property var cloud: ({ accounts: [] })
    readonly property var settings: cloud.settings || {}
    readonly property var accounts: cloud.accounts || []
    spacing: 4
    onVisibleChanged: if (visible) p.activate("win.cloud-settings-load", "")

    function set(key, value) {
        const next = Object.assign({}, root.settings)
        next[key] = value
        p.activate("win.cloud-settings", JSON.stringify(next))
    }

    component Heading_: Text { topPadding: 12; bottomPadding: 4; color: Theme.muted; font.pixelSize: Theme.px(13); font.weight: Font.DemiBold }
    component Toggle: Item {
        id: toggle
        property string label: ""
        property string hint: ""
        property string key: ""
        width: root.width; height: hint ? 56 : 44
        Column {
            anchors.verticalCenter: parent.verticalCenter
            width: parent.width - 70
            Text { text: toggle.label; color: Theme.ink; font.pixelSize: Theme.px(14) }
            Text { visible: toggle.hint !== ""; width: parent.width; wrapMode: Text.WordWrap; text: toggle.hint; color: Theme.muted; font.pixelSize: Theme.px(12) }
        }
        Switch {
            anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter
            checked: !!root.settings[toggle.key]
            Accessible.name: toggle.label
            onCheckedChanged: if (root.settings[toggle.key] !== undefined && checked !== !!root.settings[toggle.key]) root.set(toggle.key, checked)
        }
    }
    component Pick: Item {
        id: pick
        property string label: ""
        property string key: ""
        property var options: []
        width: root.width; height: 48
        Text { anchors.verticalCenter: parent.verticalCenter; text: pick.label; color: Theme.ink; font.pixelSize: Theme.px(14) }
        Segmented {
            anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter
            name: pick.label
            options: pick.options
            current: String(root.settings[pick.key])
            onPicked: id => root.set(pick.key, isNaN(Number(id)) ? id : Number(id))
        }
    }

    Text {
        visible: root.cloud.builtIn === false
        width: root.width; wrapMode: Text.WordWrap
        text: p.t("This build has no app registration of its own: sign in with yours (Add Account).")
        color: Theme.muted; font.pixelSize: Theme.px(13)
        Accessible.role: Accessible.StaticText; Accessible.name: text
    }

    Heading_ { text: p.t("Accounts") }
    Text {
        width: root.width; wrapMode: Text.WordWrap; color: Theme.muted; font.pixelSize: Theme.px(12)
        text: p.t("Steward talks to Microsoft only after you add an account: sign-in at login.microsoftonline.com and your files at graph.microsoft.com. Your sign-in is kept in the keyring, never in a file.")
    }
    Repeater {
        model: root.accounts
        delegate: Rectangle {
            id: acc
            required property var modelData
            width: root.width
            height: accCol.implicitHeight + 20
            radius: 12
            color: Theme.sunken
            Column {
                id: accCol
                x: 12; y: 10
                width: parent.width - 24
                spacing: 6
                Row {
                    spacing: 8
                    Icon { name: acc.modelData.kind === "library" ? "building" : "cloud"; size: 20; color: Theme.accentText }
                    Column {
                        Text { text: acc.modelData.name; color: Theme.ink; font.pixelSize: Theme.px(14); font.weight: Font.DemiBold }
                        Text { text: acc.modelData.email + " · " + (acc.modelData.mode === "on-demand" ? p.t("Files on demand")
                                       : acc.modelData.mode === "browse" ? p.t("Online only") : p.t("Full sync"))
                               color: Theme.muted; font.pixelSize: Theme.px(12) }
                        Text { visible: acc.modelData.mode !== "browse"; text: acc.modelData.root; color: Theme.muted; font.pixelSize: Theme.px(12) }
                        Text { visible: !!acc.modelData.ownApp; text: p.t("Signed in with your own app registration")
                               color: Theme.muted; font.pixelSize: Theme.px(12) }
                    }
                }
                Item {
                    width: parent.width; height: 44
                    visible: acc.modelData.mode !== "browse" && acc.modelData.kind !== "library"
                    Column {
                        anchors.verticalCenter: parent.verticalCenter
                        width: parent.width - 70
                        Text { text: p.t("Back up Desktop, Documents and Pictures"); color: Theme.ink; font.pixelSize: Theme.px(13) }
                        Text { width: parent.width; wrapMode: Text.WordWrap; color: Theme.muted; font.pixelSize: Theme.px(11)
                               text: p.t("They move into OneDrive; a link keeps them where apps expect them. When you turn this off they move back, and the copies in OneDrive stay there.") }
                    }
                    Switch {
                        anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter
                        checked: !!acc.modelData.backupFolders
                        Accessible.name: p.t("Back up Desktop, Documents and Pictures")
                        onCheckedChanged: if (checked !== !!acc.modelData.backupFolders)
                                              p.activate("win.cloud-setup", JSON.stringify({ id: acc.modelData.id, backupFolders: checked }))
                    }
                }
                Flow {
                    width: parent.width
                    spacing: 6
                    PillButton { visible: !!acc.modelData.setupPending; primary: true; text: p.t("Finish Setting Up…")
                                 onClicked: p.activate("win.cloud-setup-ask", acc.modelData.id) }
                    PillButton { visible: acc.modelData.mode !== "browse" && !acc.modelData.setupPending; text: p.t("Choose Folders…")
                                 onClicked: p.activate("win.cloud-folders-ask", acc.modelData.id) }
                    PillButton { visible: acc.modelData.kind === "business"; text: p.t("SharePoint Libraries…")
                                 onClicked: p.activate("win.cloud-libraries-ask", acc.modelData.id) }
                    PillButton { text: p.t("Sign Out…"); onClicked: p.activate("win.cloud-signout-ask", acc.modelData.id) }
                }
            }
        }
    }
    Row {
        spacing: 8
        PillButton {
            text: p.t("Add Account…")
            primary: root.accounts.length === 0
            onClicked: p.activate("win.cloud-add", "")
        }
        // For people and companies who prefer their own Entra registration.
        PillButton {
            visible: root.cloud.builtIn !== false
            text: p.t("Use My Own App Registration…")
            onClicked: p.activate("win.cloud-add-own-ask", "")
        }
    }

    Heading_ { text: p.t("Sync") }
    Toggle { label: p.t("Pause on metered connections"); key: "pauseOnMetered" }
    Toggle { label: p.t("Pause on battery"); key: "pauseOnBattery" }
    Pick { label: p.t("Upload limit"); key: "uploadLimit"
           options: [{ id: "0", label: p.t("Unlimited") }, { id: "256", label: "256 KB/s" }, { id: "1024", label: "1 MB/s" }, { id: "5120", label: "5 MB/s" }] }
    Pick { label: p.t("Download limit"); key: "downloadLimit"
           options: [{ id: "0", label: p.t("Unlimited") }, { id: "256", label: "256 KB/s" }, { id: "1024", label: "1 MB/s" }, { id: "5120", label: "5 MB/s" }] }

    Heading_ { text: p.t("Files on demand") }
    Pick { label: p.t("Free up space for files not opened in"); key: "freeAfterDays"
           options: [{ id: "0", label: p.t("Never") }, { id: "14", label: p.t("14 days") }, { id: "30", label: p.t("30 days") }, { id: "60", label: p.t("60 days") }] }

    Heading_ { text: p.t("Conflicts") }
    Pick { label: p.t("When a file changed in both places"); key: "conflicts"
           options: [{ id: "one-file", label: p.t("One file") }, { id: "both-files", label: p.t("Keep both") }, { id: "prefer-newer", label: p.t("Newer") }, { id: "prefer-cloud", label: p.t("OneDrive’s") }] }
    Text { width: root.width; wrapMode: Text.WordWrap; color: Theme.muted; font.pixelSize: Theme.px(12)
           visible: (root.settings.conflicts || "one-file") === "one-file"
           text: p.t("OneDrive’s version stays, and yours goes into the file’s Version History.") }
    Toggle { label: p.t("Lock documents while they are open"); key: "lockOpen"
             hint: p.t("Others can open them, but not change them, until you close them.") }
    Pick { label: p.t("Ask before deleting more than"); key: "largeDeletion"
           options: [{ id: "25", label: "25" }, { id: "100", label: "100" }, { id: "500", label: "500" }] }

    Heading_ { text: p.t("Not synced") }
    Text { width: root.width; wrapMode: Text.WordWrap; color: Theme.muted; font.pixelSize: Theme.px(12)
           text: p.t("Names and patterns, separated by commas; * matches anything.") }
    TextField {
        id: exclude
        width: root.width
        color: Theme.ink
        text: (root.settings.exclude || []).join(", ")
        Accessible.name: p.t("Names and patterns not to sync")
        background: Rectangle { radius: 9; color: Theme.pane; border.color: parent.activeFocus ? Theme.accent : Theme.controlEdge }
        onEditingFinished: root.set("exclude", text.split(",").map(s => s.trim()).filter(s => s.length > 0))
    }
    Pick { label: p.t("Files larger than"); key: "maxFileMb"
           options: [{ id: "0", label: p.t("Any size") }, { id: "1024", label: "1 GB" }, { id: "4096", label: "4 GB" }, { id: "10240", label: "10 GB" }] }
}
