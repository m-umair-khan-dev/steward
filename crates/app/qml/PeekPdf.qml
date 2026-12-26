// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import QtQuick.Pdf

// Peek's PDF view (P3-T11): scroll, "Page n of m". Loaded by PeekOverlay
// only when a PDF is peeked, so a missing Qt PDF module costs PDF previews
// alone (rule 13).
Item {
    id: root
    property string uri: ""
    PdfDocument {
        id: doc
        source: root.uri
        onStatusChanged: if (status === PdfDocument.Ready) p.peekpages(pageCount)
    }
    PdfMultiPageView {
        id: pages
        anchors.fill: parent
        document: doc
    }
    Rectangle {
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.bottom: parent.bottom; anchors.bottomMargin: 12
        width: pageLabel.implicitWidth + 24; height: 26; radius: 13
        color: Theme.caption
        visible: doc.pageCount > 0
        Text {
            id: pageLabel
            anchors.centerIn: parent
            text: p.t("Page ") + (pages.currentPage + 1) + p.t(" of ") + doc.pageCount
            color: Theme.accentInk; font.pixelSize: Theme.px(12)
            Accessible.role: Accessible.StaticText
            Accessible.name: text
        }
    }
}
    
