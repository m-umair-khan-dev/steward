// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import QtQuick.Controls.Basic

// Check for Updates (P14-T05, ADR 0023): the newest Steward made for this
// edition, what is new in it, and one button to download, check and install
// it. Every state of the check has its own picture and words, so the dialog
// never looks stuck.
Sheet {
    id: root
    property var prefs: ({})
    readonly property var u: prefs.update || ({})
    readonly property string phase: u.phase || "idle"
    readonly property bool busy: phase === "checking" || phase === "downloading" || phase === "installing"
    title: p.t("Software Update")
    cardWidth: 540

    // Title and subtitle for each state.
    function heading() {
        switch (phase) {
        case "checking": return p.t("Looking for updates…")
        case "current": return p.t("Steward is up to date")
        case "available": return p.t("Steward %1 is available").arg(u.latest)
        case "downloading": return p.t("Downloading Steward %1").arg(u.latest)
        case "installing": return p.t("Installing Steward %1").arg(u.latest)
        case "installed": return p.t("Steward %1 is installed").arg(u.latest)
        case "opened": return p.t("Finish in your software installer")
        case "ready": return p.t("Steward %1 is ready to install").arg(u.latest)
        case "failed": return p.t("The update check did not work")
        default: return p.t("Software Update")
        }
    }
    function subtitle() {
        switch (phase) {
        case "checking": return p.t("Asking GitHub for the newest release for your edition.")
        case "current": return p.t("Version %1 is the newest for your edition.").arg(u.current)
        case "available":
            return u.edition === "snap"
                ? p.t("The Snap Store installs it for you, usually within a day of its release.")
                : p.t("You have version %1. The update is checked against its published checksum before it is installed.").arg(u.current)
        case "downloading": return u.progress || ""
        case "installing": return u.edition === "arch"
            ? p.t("Enter your password when you are asked for it.")
            : u.auto
            ? p.t("Installing in the background. Keep working; Steward tells you when it is done.")
            : p.t("Enter your password when Ubuntu asks for it.")
        case "installed": return p.t("Restart Steward to start using the new version.")
        case "opened": return p.t("The update opened in your software installer. Install it there, then restart Steward.")
        case "ready": return u.edition === "arch"
            ? p.t("It was downloaded and checked against its published checksum. One click installs it, after your password.")
            : p.t("It was downloaded and checked against its published checksum. Your software installer finishes it with one click.")
        case "failed": return u.error || ""
        default: return ""
        }
    }
    readonly property string badgeIcon: phase === "current" || phase === "installed" ? "check"
        : phase === "failed" ? "warning"
        : phase === "available" || phase === "downloading" || phase === "ready" ? "download" : "sync"
    readonly property color badgeColor: phase === "current" || phase === "installed" ? Theme.success
        : phase === "failed" ? Theme.warning : Theme.accentFill

    Column {
        width: parent.width
        spacing: 18

        // --- the app, its state, and the facts -------------------------------
        Row {
            width: parent.width
            spacing: 18
            Item {
                width: 72; height: 72
                Image {
                    anchors.fill: parent
                    source: "qrc:/brand/app.svg"
                    sourceSize: Qt.size(144, 144)
                    smooth: true
                    Accessible.ignored: true
                }
                // The state's badge on the icon's corner.
                Rectangle {
                    width: 28; height: 28; radius: 14
                    anchors.right: parent.right; anchors.bottom: parent.bottom
                    anchors.rightMargin: -4; anchors.bottomMargin: -4
                    color: root.badgeColor
                    border.color: Theme.pane; border.width: 3
                    Icon {
                        anchors.centerIn: parent
                        name: root.badgeIcon; size: 13; color: Theme.accentInk
                        RotationAnimation on rotation {
                            running: root.badgeIcon === "sync" && root.busy && Theme.motion && root.visible
                            from: 0; to: 360; duration: 1400; loops: Animation.Infinite
                        }
                    }
                }
            }
            Column {
                width: parent.width - 90
                spacing: 6
                anchors.verticalCenter: parent.verticalCenter
                Text {
                    width: parent.width
                    wrapMode: Text.WordWrap
                    text: root.heading()
                    color: Theme.ink; font.pixelSize: Theme.px(20); font.weight: Font.Bold
                    Accessible.role: Accessible.Heading; Accessible.name: text
                }
                Text {
                    width: parent.width
                    visible: text !== ""
                    wrapMode: Text.WordWrap
                    text: root.subtitle()
                    color: root.phase === "failed" ? Theme.dangerText : Theme.muted
                    font.pixelSize: Theme.px(13); lineHeight: 1.2
                    Accessible.role: Accessible.StaticText; Accessible.name: text
                }
                // Facts as small chips: this edition, this version, the release date.
                Flow {
                    width: parent.width
                    spacing: 6
                    topPadding: 2
                    Repeater {
                        model: [root.u.editionLabel || "",
                                root.u.current ? p.t("Installed %1").arg(root.u.current) : "",
                                root.u.published && root.u.latest && root.phase !== "current"
                                    ? p.t("Released %1").arg(root.u.published) : ""].filter(t => t !== "")
                        delegate: Rectangle {
                            required property string modelData
                            height: 24; radius: 12
                            width: chip.implicitWidth + 20
                            color: Theme.sunken
                            border.color: Theme.line
                            Text { id: chip; anchors.centerIn: parent; text: parent.modelData
                                   color: Theme.muted; font.pixelSize: Theme.px(12) }
                            Accessible.role: Accessible.StaticText; Accessible.name: modelData
                        }
                    }
                }
            }
        }

        // --- progress: an indeterminate sweep, or the download's share -------
        Rectangle {
            id: track
            visible: root.busy
            width: parent.width; height: 6; radius: 3
            color: Theme.track
            clip: true
            Rectangle {
                visible: root.phase === "downloading"
                height: parent.height; radius: 3
                width: parent.width * Math.max(0.02, root.u.fraction || 0)
                color: Theme.accentFill
                Behavior on width { enabled: Theme.motion; NumberAnimation { duration: 180 } }
            }
            Rectangle {
                id: sweep
                visible: root.phase !== "downloading"
                height: parent.height; radius: 3
                width: parent.width * 0.3
                color: Theme.accentFill
                x: Theme.motion ? 0 : parent.width * 0.35
                NumberAnimation on x {
                    running: sweep.visible && root.visible && Theme.motion
                    from: -track.width * 0.3; to: track.width; duration: 1300; loops: Animation.Infinite
                    easing.type: Easing.InOutQuad
                }
            }
            Accessible.role: Accessible.ProgressBar
            Accessible.name: p.t("Progress")
        }

        // --- what is new ----------------------------------------------------------
        Rectangle {
            visible: (root.u.highlights || []).length > 0
                     && (root.phase === "available" || root.phase === "downloading" || root.phase === "installing"
                         || root.phase === "ready")
            id: notesBox
            width: parent.width
            // A long list scrolls inside its box, so the buttons below stay
            // on screen; a short one is shown whole.
            readonly property real cap: Math.max(140, Math.min(300, root.height - 520))
            readonly property bool scrolls: notes.implicitHeight + 28 > cap
            height: Math.min(notes.implicitHeight + 28, cap)
            radius: 12
            color: Theme.sunken
            border.color: Theme.line
            clip: true
            Flickable {
                id: notesView
                anchors.fill: parent
                anchors.topMargin: 14; anchors.bottomMargin: 14
                contentHeight: notes.implicitHeight
                interactive: notesBox.scrolls
                boundsBehavior: Flickable.StopAtBounds
                clip: true
                ScrollBar.vertical: ScrollBar { policy: notesBox.scrolls ? ScrollBar.AsNeeded : ScrollBar.AlwaysOff }
            Column {
                id: notes
                x: 16
                width: notesBox.width - 32 - (notesBox.scrolls ? 8 : 0)
                spacing: 8
                Text { text: p.t("What’s new"); color: Theme.ink; font.pixelSize: Theme.px(14); font.weight: Font.DemiBold
                       Accessible.role: Accessible.Heading; Accessible.name: text }
                Repeater {
                    model: root.u.highlights || []
                    delegate: Row {
                        required property string modelData
                        width: notes.width
                        spacing: 10
                        Rectangle { width: 6; height: 6; radius: 3; color: Theme.accent; y: 7 }
                        Text {
                            width: parent.width - 16
                            wrapMode: Text.WordWrap
                            text: parent.modelData
                            color: Theme.ink; font.pixelSize: Theme.px(13); lineHeight: 1.15
                            Accessible.role: Accessible.StaticText; Accessible.name: text
                        }
                    }
                }
            }
            }
        }

        // --- how often, and the buttons ---------------------------------------
        Rectangle { width: parent.width; height: 1; color: Theme.line }
        // Install updates automatically (ADR 0024), the same setting as in
        // Preferences › General › Updates.
        Item {
            id: autoRow
            visible: !!root.u.canInstall
            width: parent.width; height: visible ? 30 : 0
            Text {
                anchors.left: parent.left; anchors.right: autoSwitch.left; anchors.rightMargin: 12
                anchors.verticalCenter: parent.verticalCenter
                elide: Text.ElideRight
                text: p.t("Install updates automatically")
                color: Theme.ink; font.pixelSize: Theme.px(13)
            }
            Switch {
                id: autoSwitch
                anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter
                checked: !!root.u.auto || !!root.u.autoPending
                enabled: !root.u.autoPending
                Accessible.name: p.t("Install updates automatically")
                onCheckedChanged: if (checked !== (!!root.u.auto || !!root.u.autoPending)) {
                    p.activate("win.update-auto", checked ? "true" : "false")
                    checked = Qt.binding(() => !!root.u.auto || !!root.u.autoPending)
                }
            }
        }
        Text {
                width: parent.width
                elide: Text.ElideRight
                color: Theme.faint; font.pixelSize: Theme.px(12)
                text: {
                    const every = { daily: p.t("Checks every day"), weekly: p.t("Checks every week"),
                                    monthly: p.t("Checks every month"), never: p.t("Automatic checks are off") }
                    return (every[root.u.frequency] || every.daily) + " · " + p.t("Last checked: %1").arg(root.u.lastChecked || "")
                }
                Accessible.role: Accessible.StaticText; Accessible.name: text
        }
        Item {
            width: parent.width
            height: 36
            Row {
                id: buttons
                anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter
                spacing: 8
                PillButton { visible: root.phase === "available"; text: p.t("Skip This Version")
                             onClicked: p.activate("win.update-skip", "") }
                PillButton { visible: !!root.u.latest && root.phase !== "current" && root.phase !== "checking"
                             text: p.t("Release Notes"); onClicked: p.activate("win.update-notes", "") }
                PillButton {
                    // Later while something is on offer or under way, Close otherwise; the
                    // main button when there is nothing else to do.
                    readonly property bool alone: root.phase === "current" || root.phase === "opened"
                        || root.phase === "idle" || (root.phase === "available" && !root.u.canInstall)
                    primary: alone
                    text: root.phase === "available" || root.busy || root.phase === "installed" || root.phase === "ready"
                          ? p.t("Later") : p.t("Close")
                    onClicked: root.close()
                }
                PillButton { visible: root.phase === "failed"; primary: true; text: p.t("Try Again")
                             onClicked: p.activate("win.update-check", "") }
                PillButton { visible: root.phase === "installed"; primary: true; text: p.t("Restart Steward")
                             onClicked: p.activate("win.update-restart", "") }
                PillButton { visible: root.phase === "available" && !!root.u.canInstall; primary: true
                             text: root.u.auto && String(root.u.edition).startsWith("ubuntu") ? p.t("Install Now") : p.t("Download and Install")
                             onClicked: p.activate("win.update-install", "") }
                PillButton { visible: root.phase === "ready"; primary: true; text: p.t("Install Update")
                             onClicked: p.activate("win.update-install", "") }
            }
        }
    }
}
