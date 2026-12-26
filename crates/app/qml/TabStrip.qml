// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import QtQuick.Controls.Basic

// Tabs (P11-T35): shown from two tabs on. Click a tab to switch, its ×
// (or a middle click) to close it, + for a new tab on this folder.
//
// It moves (P11-T43): the bar slides open and shut, a new tab grows into
// its place, a closed one shrinks away and the others close the gap, and
// the highlight glides to the chosen tab. Tabs are kept in a ListModel by
// their id, so only what changed moves; with reduced motion all of it is
// instant.
//
// Pinned tabs (P11-T47) come first as small folder chips without a close
// button. A right click on a tab: Pin or Unpin, Move Tab to New Window,
// Close Tab.
Rectangle {
    id: root
    property var tabs: []
    readonly property bool shown: tabs.length > 1
    readonly property int activeIndex: tabs.findIndex(t => t.active)
    height: shown ? 40 : 0
    visible: height > 0
    clip: true
    color: Theme.pane
    Accessible.role: Accessible.PageTabList
    Accessible.name: p.t("Tabs")
    Behavior on height { enabled: Theme.motion; NumberAnimation { duration: 220; easing.type: Easing.OutCubic } }
    // Shut: forget the tabs, so the next bar starts afresh.
    onHeightChanged: if (height === 0 && !shown) tabModel.clear()

    ListModel { id: tabModel }

    // Brings the model in line with `tabs`: removes what went, moves what
    // moved, adds what is new, and updates titles in place.
    // `tabs.length`, not `shown`: this runs as `tabs` changes, before the
    // `shown` binding has caught up, and the first change (one tab to two)
    // would otherwise add nothing.
    function sync() {
        if (tabs.length < 2)
            return
        const first = tabModel.count === 0
        const ids = tabs.map(t => t.id)
        for (let i = tabModel.count - 1; i >= 0; i--) {
            if (ids.indexOf(tabModel.get(i).tid) < 0)
                tabModel.remove(i)
        }
        for (let i = 0; i < tabs.length; i++) {
            const t = tabs[i]
            const row = { tid: t.id, title: t.title, active: !!t.active, pinned: !!t.pinned,
                          // The tab that opened the bar is already there; the
                          // new one (and any later one) grows in.
                          grow: !first || !!t.active }
            let at = -1
            for (let j = i; j < tabModel.count; j++) {
                if (tabModel.get(j).tid === t.id) { at = j; break }
            }
            if (at < 0) {
                tabModel.insert(i, row)
            } else {
                if (at !== i)
                    tabModel.move(at, i, 1)
                tabModel.setProperty(i, "title", t.title)
                tabModel.setProperty(i, "active", !!t.active)
                tabModel.setProperty(i, "pinned", !!t.pinned)
            }
        }
    }
    onTabsChanged: sync()

    ListView {
        id: strip
        x: 16
        y: 4
        height: 32
        width: root.width - 32 - addButton.width - 8
        orientation: ListView.Horizontal
        // Tabs keep a readable width; past what fits, the strip scrolls
        // (wheel or drag) and keeps the current tab in view.
        interactive: contentWidth > width + 1
        boundsBehavior: Flickable.StopAtBounds
        clip: true
        spacing: 4
        model: tabModel
        currentIndex: root.activeIndex
        readonly property int pinnedCount: root.tabs.filter(t => t.pinned).length
        readonly property real each: Math.max(72, Math.min(220, (root.width - 32 - addButton.width - 8 - pinnedCount * 48)
                                                   / Math.max(1, root.tabs.length - pinnedCount) - 4))
        // Narrow tabs show their close button only when current or pointed
        // at, so the title keeps the room.
        readonly property bool narrow: each < 110
        // Keep the current tab in view, also when a new one is added at the
        // end or the tabs narrow (the strip's width settles a moment later).
        function reveal() { Qt.callLater(() => { if (currentIndex >= 0) positionViewAtIndex(currentIndex, ListView.Contain) }) }
        onCurrentIndexChanged: reveal()
        onCountChanged: reveal()
        onContentWidthChanged: reveal()
        WheelHandler {
            enabled: strip.interactive
            acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
            onWheel: event => {
                const delta = Math.abs(event.angleDelta.x) > Math.abs(event.angleDelta.y) ? event.angleDelta.x : event.angleDelta.y
                strip.contentX = Math.max(0, Math.min(strip.contentWidth - strip.width, strip.contentX - delta / 2))
            }
        }

        // The highlight glides from tab to tab.
        highlightFollowsCurrentItem: true
        highlightMoveDuration: Theme.motion ? 240 : 0
        highlightResizeDuration: Theme.motion ? 240 : 0
        highlightMoveVelocity: -1
        highlightResizeVelocity: -1
        highlight: Rectangle { radius: 9; color: Theme.alpha(Theme.accent, 0.16) }

        // A closed tab shrinks and fades; the others close the gap.
        remove: Transition {
            enabled: Theme.motion
            NumberAnimation { property: "opacity"; to: 0; duration: 160 }
            NumberAnimation { property: "scale"; to: 0.85; duration: 160; easing.type: Easing.InCubic }
        }
        displaced: Transition {
            enabled: Theme.motion
            NumberAnimation { property: "x"; duration: 220; easing.type: Easing.OutCubic }
        }

        delegate: Rectangle {
            id: tab
            required property int index
            required property string title
            required property bool active
            required property bool grow
            required property bool pinned
            // 0 to 1 as a new tab opens into its place.
            property real open: grow && Theme.motion ? 0 : 1
            width: (pinned ? 44 : strip.each) * open
            Behavior on width { enabled: Theme.motion && tab.open === 1; NumberAnimation { duration: 200; easing.type: Easing.OutCubic } }
            height: 32
            radius: 9
            clip: true
            color: active ? "transparent" : (tabHover.hovered ? Theme.hover : Theme.track)
            Behavior on color { ColorAnimation { duration: 160 } }
            Component.onCompleted: if (open < 1) opening.start()
            NumberAnimation {
                id: opening
                target: tab; property: "open"; to: 1
                duration: 260; easing.type: Easing.OutCubic
            }
            Accessible.role: Accessible.PageTab
            Accessible.name: title
            Accessible.selected: active
            Accessible.onPressAction: p.activate("win.tab-select", String(index))
            // A pinned tab: its folder, with the name on hover.
            Icon {
                visible: tab.pinned
                anchors.centerIn: parent
                name: "folder"; size: 16
                color: tab.active ? Theme.accentText : Theme.muted
                opacity: tab.open
            }
            ToolTip.visible: (tab.pinned || titleText.truncated) && tabHover.hovered
            ToolTip.text: tab.title
            ToolTip.delay: 400
            Text {
                id: titleText
                visible: !tab.pinned
                x: 12
                width: parent.width - 12 - (closeButton.visible ? closeButton.width + 6 : 10)
                anchors.verticalCenter: parent.verticalCenter
                text: tab.title
                elide: Text.ElideRight
                color: Theme.ink
                opacity: tab.open
                font.pixelSize: Theme.px(13)
                font.weight: tab.active ? Font.DemiBold : Font.Normal
            }
            HoverHandler { id: tabHover }
            TapHandler { onTapped: p.activate("win.tab-select", String(tab.index)) }
            TapHandler { acceptedButtons: Qt.MiddleButton; onTapped: p.activate("win.tab-close", String(tab.index)) }
            TapHandler { acceptedButtons: Qt.RightButton; onTapped: root.menuFor(tab.index, tab.pinned) }
            IconButton {
                id: closeButton
                visible: !tab.pinned && (!strip.narrow || tab.active || tabHover.hovered)
                anchors.right: parent.right; anchors.rightMargin: 4
                anchors.verticalCenter: parent.verticalCenter
                width: 24; height: 24; iconSize: 12; flat: true; icon: "close"
                opacity: tab.open
                label: p.t("Close tab ") + tab.title
                onClicked: p.activate("win.tab-close", String(tab.index))
            }
        }
    }
    IconButton {
        id: addButton
        // Right after the last tab, following it as tabs open and close.
        x: strip.x + Math.min(strip.contentWidth, strip.width) + 4
        Behavior on x { enabled: Theme.motion; NumberAnimation { duration: 220; easing.type: Easing.OutCubic } }
        anchors.verticalCenter: strip.verticalCenter
        width: 32; height: 32; iconSize: 14; flat: true; icon: "plus"; label: p.t("New tab")
        onClicked: p.activate("win.new-tab", "")
    }
    Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: 1; color: Theme.line }

    function menuFor(index, pinned) {
        tabMenu.at = index
        tabMenu.pinned = pinned
        tabMenu.popup()
    }
    MenuPopup {
        id: tabMenu
        property int at: 0
        property bool pinned: false
        model: [
            { text: tabMenu.pinned ? p.t("Unpin Tab") : p.t("Pin Tab"), icon: "pin", action: "win.tab-pin", param: String(tabMenu.at) },
            { text: p.t("Move Tab to New Window"), icon: "open", action: "win.tab-new-window", param: String(tabMenu.at) },
            { separator: true },
            { text: p.t("Close Tab"), icon: "close", action: "win.tab-close", param: String(tabMenu.at), enabled: !tabMenu.pinned }
        ]
    }
}
