// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick

// About Steward.
Sheet {
    id: root
    property string version: ""
    title: p.t("About")
    cardWidth: 380
    Column {
        width: parent.width
        spacing: 8
        Image {
            anchors.horizontalCenter: parent.horizontalCenter
            width: 72; height: 72
            source: "qrc:/brand/app.svg"
            sourceSize: Qt.size(Math.ceil(width * Math.max(2, Screen.devicePixelRatio)), Math.ceil(height * Math.max(2, Screen.devicePixelRatio)))
            smooth: true
        }
        Text { anchors.horizontalCenter: parent.horizontalCenter; text: p.t("Steward"); color: Theme.ink
               font.pixelSize: Theme.px(22); font.weight: Font.Bold }
        Text { anchors.horizontalCenter: parent.horizontalCenter; text: p.t("Version ") + root.version; color: Theme.muted
               font.pixelSize: Theme.px(13) }
        Text { width: parent.width; horizontalAlignment: Text.AlignHCenter; wrapMode: Text.WordWrap
               text: p.t("A file manager for Ubuntu that keeps folders tidy."); color: Theme.ink; font.pixelSize: Theme.px(14)
               topPadding: 6 }
        Text { anchors.horizontalCenter: parent.horizontalCenter; text: p.t("GPL-3.0-or-later"); color: Theme.faint
               font.pixelSize: Theme.px(12); bottomPadding: 6 }
    }
}
