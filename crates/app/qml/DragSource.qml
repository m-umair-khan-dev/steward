// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick

// Makes its parent card draggable to other folders, the sidebar and other
// apps (P2-T05). Carries text/uri-list; the drop decides move or copy.
Item {
    id: proxy
    property string uri: ""
    property string uris: ""
    property alias area: mouse
    signal clicked(var mouse)
    signal doubleClicked(var mouse)

    // A picture of the card follows the pointer (P11-T29). An automatic
    // drag is the compositor's: without an image nothing moves on screen,
    // and the drag looks as if it never started. The picture is taken when
    // the button goes down; it is ready long before the pointer passes the
    // drag threshold. The grab result is kept, or its URL stops working.
    property var grab: null
    Drag.imageSource: grab ? grab.url : ""
    Drag.active: mouse.drag.active
    Drag.dragType: Drag.Automatic
    Drag.supportedActions: Qt.MoveAction | Qt.CopyAction
    Drag.proposedAction: Qt.MoveAction
    Drag.mimeData: ({ "text/uri-list": proxy.uris })
    // The window knows a drag runs, and what it carries (the Pivot wheel).
    Drag.onActiveChanged: {
        const window = proxy.Window.window
        if (window && window.pivotDrag !== undefined)
            window.pivotDrag = proxy.Drag.active ? proxy.uris : ""
    }

    // How many items the drag carries. With more than one, the picture
    // carries a count, so a drag of the selection says it is one (Apple HIG,
    // Drag and drop; UX_GUIDELINES F13, T23). The badge is on the card only
    // for the moment its picture is taken.
    readonly property int count: uris.split("\n").filter(l => l.trim() !== "" && !l.startsWith("#")).length
    property bool picturing: false
    // Above the card's own picture and text, or the badge is drawn under the
    // thumbnail and never shows (found by E14-48). The proxy draws nothing
    // else, and its mouse area lives on the card, so this changes no clicks.
    z: 100
    Rectangle {
        visible: proxy.picturing && proxy.count > 1
        x: proxy.parent ? proxy.parent.width - width - 6 : 0
        y: 6
        width: Math.max(height, countText.implicitWidth + 12)
        height: countText.implicitHeight + 6
        radius: height / 2
        color: Theme.accentFill
        Text {
            id: countText
            anchors.centerIn: parent
            text: proxy.count
            color: Theme.accentInk
            font.pixelSize: Theme.textCaption
            font.weight: Font.Bold
        }
    }

    MouseArea {
        id: mouse
        parent: proxy.parent
        anchors.fill: parent
        acceptedButtons: Qt.LeftButton | Qt.RightButton
        drag.target: proxy
        drag.threshold: 8
        // The cards sit in a scrolling list, which takes over a vertical
        // mouse drag (to scroll) unless the card keeps it (Qt's advice for a
        // draggable MouseArea inside a Flickable). The wheel and the
        // scrollbar still scroll; a drag on the background still scrolls.
        preventStealing: true
        onPressed: mouse => {
            proxy.uris = p.dragged(proxy.uri)
            if (mouse.button !== Qt.LeftButton) return
            proxy.Drag.hotSpot = Qt.point(mouse.x, mouse.y)
            proxy.picturing = true
            proxy.parent.grabToImage(result => {
                proxy.grab = result
                proxy.picturing = false
                const window = proxy.Window.window
                if (window && window.dragPicture !== undefined) window.dragPicture = result
            })
        }
        onReleased: { proxy.x = 0; proxy.y = 0 }
        onClicked: mouse => proxy.clicked(mouse)
        onDoubleClicked: mouse => proxy.doubleClicked(mouse)
    }
}
