// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick

// Report a Bug (P6-T13, issue #11): says where reports go before the
// browser opens, with the details Steward fills in, so the menu item never
// seems to do nothing.
Sheet {
    id: root
    property var info: ({ details: "" })
    title: p.t("Report a Bug")
    cardWidth: 480
    Column {
        width: parent.width
        spacing: 16
        Text {
            width: parent.width
            wrapMode: Text.WordWrap
            color: Theme.ink
            font.pixelSize: Theme.px(14)
            lineHeight: 1.2
            text: p.t("Reports are written on GitHub, where you can follow the fix. Open GitHub fills in the details below; describe what you did and what happened, then submit. You need a free GitHub account.")
        }
        Text {
            width: parent.width
            wrapMode: Text.WordWrap
            color: Theme.muted
            font.pixelSize: Theme.px(13)
            lineHeight: 1.2
            text: p.t("Steward keeps a log of what went wrong. Show Log opens its folder; attach steward.log to the report.")
        }
        Rectangle {
            width: parent.width
            height: details.implicitHeight + 24
            radius: 10
            color: Theme.sunken
            border.color: Theme.line
            TextEdit {
                id: details
                x: 12; y: 12
                width: parent.width - 24
                readOnly: true
                selectByMouse: true
                selectionColor: Theme.alpha(Theme.accent, 0.35)
                selectedTextColor: Theme.ink
                wrapMode: TextEdit.Wrap
                text: root.info.details || ""
                color: Theme.muted
                font.family: "Ubuntu Sans Mono"
                font.pixelSize: Theme.px(13)
                Accessible.name: p.t("Details for the report")
            }
        }
        Row {
            anchors.right: parent.right
            spacing: 8
            PillButton { text: p.t("Show Log"); onClicked: p.activate("app.report-log", "") }
            PillButton { text: p.t("Copy Details"); onClicked: p.activate("app.report-copy", "") }
            PillButton { text: p.t("Cancel"); onClicked: root.close() }
            PillButton { text: p.t("Open GitHub"); primary: true; onClicked: p.activate("app.report-open", "") }
        }
    }
}
