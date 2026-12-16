// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import QtQuick.Controls.Basic

// A OneDrive state on a card or row (ADR 0017): shape and tooltip, never
// colour alone. state: online | available | pinned | syncing | error |
// pending | excluded, optionally ",shared".
Item {
    id: root
    property string state: ""
    readonly property string base: state.split(",")[0]
    readonly property bool shared: state.indexOf("shared") >= 0
    readonly property var look: ({
        online: ["cloud-online", Theme.muted, p.t("Online only: downloaded when opened")],
        available: ["available", Theme.success, p.t("Available on this device")],
        pinned: ["pinned", Theme.success, p.t("Always kept on this device")],
        syncing: ["sync", Theme.accentText, p.t("Syncing")],
        error: ["warning", Theme.danger, p.t("Could not sync; see the cloud menu")],
        pending: ["sync", Theme.muted, p.t("Waiting to sync")],
        excluded: ["close", Theme.muted, p.t("Not synced (excluded)")]
    })
    readonly property var entry: look[base] || null
    visible: entry !== null
    width: visible ? (shared ? 34 : 16) : 0
    height: 16
    Accessible.role: Accessible.StaticText
    Accessible.name: entry ? entry[2] + (shared ? p.t(", shared") : "") : ""
    Row {
        spacing: 2
        Icon { name: root.entry ? root.entry[0] : "cloud"; size: 16; color: root.entry ? root.entry[1] : Theme.muted
               RotationAnimation on rotation { running: root.base === "syncing" && Theme.motion; from: 0; to: 360; duration: 1600; loops: Animation.Infinite }
        }
        Icon { visible: root.shared; name: "people"; size: 16; color: Theme.muted }
    }
    HoverHandler { id: hover }
    ToolTip.visible: hover.hovered && !!entry
    ToolTip.delay: 400
    ToolTip.text: entry ? entry[2] + (shared ? p.t(", shared") : "") : ""
}
