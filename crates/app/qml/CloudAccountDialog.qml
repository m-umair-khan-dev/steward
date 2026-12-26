// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import QtQuick.Controls.Basic

// Add a OneDrive account (plan §4.5): sign in in the browser, then choose
// where the files go and how they sync. Nothing syncs until "Start".
Sheet {
    id: root
    property var info: ({ account: "" })
    property var cloud: ({ accounts: [] })
    readonly property var account: (cloud.accounts || []).find(a => a.id === info.account) || null
    readonly property bool waiting: !!cloud.signingIn && !account
    // Asking for the user's own app registration (no built-in one, or chosen).
    readonly property bool own: !!info.own
    readonly property bool idOk: /^[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}$/.test(clientId.text.trim())
    property string mode: "full-sync"
    title: account ? (account.setupPending ? p.t("Set Up OneDrive") : account.name) : p.t("Add OneDrive Account")
    cardWidth: 520
    onVisibleChanged: if (visible) { mode = account ? account.mode : "full-sync"; folder.text = account ? account.root : "" }
    function takeAccount() { if (account && folder.text === "") { folder.text = account.root; mode = account.mode } }
    onAccountChanged: takeAccount()
    // Made on first opening (LazyDialog), with its account already set.
    Component.onCompleted: takeAccount()
    function close() {
        if (root.waiting) p.activate("win.cloud-cancel-signin", "")
        p.shown("")
    }

    Column {
        width: parent.width
        spacing: 12

        // 1. Signing in
        Column {
            visible: root.waiting
            width: parent.width
            spacing: 10
            Text { width: parent.width; wrapMode: Text.WordWrap; color: Theme.ink; font.pixelSize: Theme.px(14)
                   text: p.t("Sign in to Microsoft in the browser window that opened. Steward never sees your password.") }
            Text { width: parent.width; wrapMode: Text.WordWrap; color: Theme.muted; font.pixelSize: Theme.px(12)
                   visible: (root.cloud.signinUrl || "") !== ""
                   text: p.t("No browser window? Open the sign-in page yourself.") }
            Row {
                anchors.right: parent.right
                spacing: 8
                PillButton { visible: (root.cloud.signinUrl || "") !== ""; text: p.t("Open Sign-in Page")
                             onClicked: Qt.openUrlExternally(root.cloud.signinUrl) }
                PillButton { text: p.t("Cancel"); onClicked: root.close() }
            }
            // For people and companies who prefer their own registration.
            Text {
                visible: !root.own
                text: p.t("Use my own app registration…")
                color: Theme.accentText; font.pixelSize: Theme.px(12); font.underline: true
                Accessible.role: Accessible.Link
                Accessible.name: text
                Accessible.onPressAction: p.activate("win.cloud-add-own-ask", "")
                HoverHandler { cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: p.activate("win.cloud-add-own-ask", "") }
            }
        }

        // Your own app registration (Microsoft Entra)
        Column {
            visible: !root.waiting && !root.account && root.own
            width: parent.width
            spacing: 8
            Text { width: parent.width; wrapMode: Text.WordWrap; color: Theme.ink; font.pixelSize: Theme.px(14)
                   text: p.t("Sign in with your own Microsoft Entra app registration. Your files and sign-in go only between this computer and Microsoft.") }
            Text { width: parent.width; wrapMode: Text.WordWrap; color: Theme.muted; font.pixelSize: Theme.px(12)
                   text: p.t("In entra.microsoft.com: App registrations › New registration; redirect URI “Public client/native” http://localhost; delegated permissions Files.ReadWrite.All, User.Read, offline_access, Sites.Read.All; no client secret.") }
            Text {
                text: p.t("How to register an app")
                color: Theme.accentText; font.pixelSize: Theme.px(12); font.underline: true
                Accessible.role: Accessible.Link
                Accessible.name: text
                Accessible.onPressAction: Qt.openUrlExternally("https://github.com/m-umair-khan-dev/steward/blob/main/docs/onedrive-app-registration.md")
                HoverHandler { cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: Qt.openUrlExternally("https://github.com/m-umair-khan-dev/steward/blob/main/docs/onedrive-app-registration.md") }
            }
            Text { text: p.t("Application (client) ID"); color: Theme.muted; font.pixelSize: Theme.px(12); font.weight: Font.DemiBold; topPadding: 4 }
            TextField {
                id: clientId
                width: parent.width
                color: Theme.ink
                placeholderText: "1a2b3c4d-1a2b-1a2b-1a2b-1a2b3c4d5e6f"
                Accessible.name: p.t("Application (client) ID")
                background: Rectangle { radius: 9; color: Theme.pane; border.color: parent.activeFocus ? Theme.accent : Theme.controlEdge }
            }
            Text { text: p.t("Directory (tenant) ID or domain, optional"); color: Theme.muted; font.pixelSize: Theme.px(12); font.weight: Font.DemiBold }
            TextField {
                id: tenant
                width: parent.width
                color: Theme.ink
                placeholderText: p.t("Empty: any account the registration allows")
                Accessible.name: p.t("Directory (tenant) ID or domain")
                background: Rectangle { radius: 9; color: Theme.pane; border.color: parent.activeFocus ? Theme.accent : Theme.controlEdge }
            }
            Text { visible: (root.cloud.signinError || "") !== ""; width: parent.width; wrapMode: Text.WordWrap
                   color: Theme.dangerText; font.pixelSize: Theme.px(13); text: root.cloud.signinError || "" }
            Row {
                anchors.right: parent.right
                spacing: 8
                PillButton { text: p.t("Cancel"); onClicked: root.close() }
                PillButton { text: p.t("Sign In"); primary: true; enabled: root.idOk
                             onClicked: p.activate("win.cloud-add-own", JSON.stringify({ clientId: clientId.text, tenant: tenant.text })) }
            }
        }

        // Sign-in failed
        Column {
            visible: !root.waiting && !root.account && !root.own
            width: parent.width
            spacing: 10
            Text { width: parent.width; wrapMode: Text.WordWrap; color: Theme.dangerText; font.pixelSize: Theme.px(14)
                   text: root.cloud.signinError || "" }
            Row {
                anchors.right: parent.right
                spacing: 8
                PillButton { text: p.t("Cancel"); onClicked: root.close() }
                PillButton { text: p.t("Try Again"); primary: true; onClicked: p.activate("win.cloud-add", "") }
            }
        }

        // 2. Setting up
        Column {
            visible: !!root.account && !!root.account.setupPending
            width: parent.width
            spacing: 10
            Text { text: root.account ? root.account.email : ""; color: Theme.muted; font.pixelSize: Theme.px(13) }
            Text { text: p.t("How should your files sync?"); color: Theme.ink; font.pixelSize: Theme.px(14); font.weight: Font.DemiBold }
            Repeater {
                model: [
                    { id: "full-sync", label: p.t("Full sync"), hint: p.t("Every file is kept on this computer. Works offline.") },
                    { id: "on-demand", label: p.t("Files on demand"), hint: p.t("Files are listed but download when you open them. Saves space.") },
                    { id: "browse", label: p.t("Online only"), hint: p.t("Nothing is kept here; browse OneDrive in Steward.") }
                ]
                delegate: Rectangle {
                    id: option
                    required property var modelData
                    width: parent.width; height: 54; radius: 10
                    color: root.mode === modelData.id ? Theme.alpha(Theme.accent, 0.14) : Theme.pane
                    border.color: root.mode === modelData.id ? Theme.accent : Theme.line
                    Accessible.role: Accessible.RadioButton
                    Accessible.name: modelData.label
                    Accessible.checked: root.mode === modelData.id
                    Accessible.onPressAction: root.mode = modelData.id
                    Column {
                        x: 12; anchors.verticalCenter: parent.verticalCenter
                        width: parent.width - 24
                        Text { text: option.modelData.label; color: Theme.ink; font.pixelSize: Theme.px(14); font.weight: Font.DemiBold }
                        Text { width: parent.width; elide: Text.ElideRight; text: option.modelData.hint; color: Theme.muted; font.pixelSize: Theme.px(12) }
                    }
                    TapHandler { onTapped: root.mode = option.modelData.id }
                }
            }
            Text { visible: root.mode !== "browse"; text: p.t("Folder on this computer"); color: Theme.muted; font.pixelSize: Theme.px(12); font.weight: Font.DemiBold }
            TextField {
                id: folder
                visible: root.mode !== "browse"
                width: parent.width
                color: Theme.ink
                Accessible.name: p.t("Folder on this computer")
                background: Rectangle { radius: 9; color: Theme.pane; border.color: parent.activeFocus ? Theme.accent : Theme.controlEdge }
            }
            Text { visible: root.mode === "on-demand"; width: parent.width; wrapMode: Text.WordWrap; color: Theme.muted; font.pixelSize: Theme.px(12)
                   text: p.t("The folder must be empty. Files on demand need FUSE (the fuse3 package).") }
            Row {
                anchors.right: parent.right
                spacing: 8
                PillButton { text: p.t("Later"); onClicked: root.close() }
                PillButton {
                    text: p.t("Start")
                    primary: true
                    enabled: root.mode === "browse" || folder.text.trim() !== ""
                    onClicked: p.activate("win.cloud-setup", JSON.stringify({ id: root.account.id, root: folder.text.trim(),
                                                                              mode: root.mode, finishSetup: true }))
                }
            }
        }

        // Signed in again
        Column {
            visible: !!root.account && !root.account.setupPending
            width: parent.width
            spacing: 10
            Text { width: parent.width; wrapMode: Text.WordWrap; color: Theme.ink; font.pixelSize: Theme.px(14)
                   text: p.t("You are signed in. Syncing continues.") }
            Row {
                anchors.right: parent.right
                PillButton { text: p.t("Close"); primary: true; onClicked: root.close() }
            }
        }
    }
}
