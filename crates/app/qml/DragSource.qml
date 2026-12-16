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
            proxy.parent.grabToImage(result => proxy.grab = result)
        }
        onReleased: { proxy.x = 0; proxy.y = 0 }
        onClicked: mouse => proxy.clicked(mouse)
        onDoubleClicked: mouse => proxy.doubleClicked(mouse)
    }
}
