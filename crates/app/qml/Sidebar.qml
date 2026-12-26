// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import QtQuick.Controls.Basic

// The sidebar: inset rounded panel with the app row, Favorites, Locations and
// the computer row (DESIGN.md §3.3; reference smart-downloads.png).
Rectangle {
    id: root
    property var model: ({ entries: [], selected: "", free: "", usage: 0 })
    property bool overlay: false
    signal collapse()
    // The slide-out sidebar's button: keep the sidebar open (issue #4).
    signal keepOpen()

    radius: 16
    color: Theme.sidebar
    border.color: Theme.line

    // Features turned off in Preferences (P11-T53) leave the sidebar.
    function featureOn(id) { return (model.features || {})[id] !== false }
    readonly property var favorites: (model.entries || []).filter(e => e.section === "favorites")
    readonly property var locations: (model.entries || []).filter(e => e.section === "locations")

    // App row; also a handle to move the window.
    property bool locationsOpen: false

    Item {
        id: appRow
        anchors.left: parent.left; anchors.leftMargin: 18; y: 18
        width: parent.width - 30
        height: 42
        DragHandler { target: null; onActiveChanged: if (active) root.Window.window.startSystemMove() }
        Image {
            id: badge
            width: 34; height: 34
            anchors.verticalCenter: parent.verticalCenter
            source: "qrc:/brand/app.svg"
            sourceSize: Qt.size(Math.ceil(width * Math.max(2, Screen.devicePixelRatio)), Math.ceil(height * Math.max(2, Screen.devicePixelRatio)))
            smooth: true
        }
        Text {
            anchors.left: badge.right; anchors.leftMargin: 12
            anchors.verticalCenter: parent.verticalCenter
            text: p.t("Steward")
            color: Theme.ink
            font.pixelSize: Theme.px(24); font.weight: Font.Bold
        }
        IconButton {
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            width: 30; height: 30
            flat: true
            icon: root.overlay ? "lock" : "sidebar"
            iconSize: 17
            label: root.overlay ? p.t("Keep sidebar open") : p.t("Collapse sidebar")
            tip: root.overlay ? p.t("Keep sidebar open") : p.t("Hide the sidebar until you point at the left edge")
            onClicked: root.overlay ? root.keepOpen() : root.collapse()
        }
    }

    /// Scrolls the list so a row is fully in view (the current place, when
    /// the sidebar is taller than the window).
    function reveal(item) {
        if (!item || !item.visible || scroller.contentHeight <= scroller.height)
            return
        const top = item.mapToItem(column, 0, 0).y
        if (top < scroller.contentY)
            scroller.contentY = Math.max(0, top - 8)
        else if (top + item.height > scroller.contentY + scroller.height)
            scroller.contentY = Math.min(scroller.contentHeight - scroller.height, top + item.height - scroller.height + 8)
    }

    Flickable {
        id: scroller
        anchors.top: appRow.bottom; anchors.topMargin: 10
        anchors.left: parent.left; anchors.right: parent.right
        anchors.bottom: computer.top
        contentHeight: column.implicitHeight
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        Behavior on contentY { enabled: Theme.motion && !scroller.moving; NumberAnimation { duration: 200; easing.type: Easing.OutCubic } }

        Column {
            id: column
            width: parent.width
            spacing: 2

            // Workspaces (P4-T08), with "+" to make one.
            Item {
                visible: root.featureOn("workspaces")
                width: parent.width; height: wsHeading.implicitHeight
                Heading { id: wsHeading; text: p.t("Workspaces") }
                IconButton {
                    anchors.right: parent.right; anchors.rightMargin: 14
                    y: wsHeading.topPadding - 4
                    width: 24; height: 24; iconSize: 13; flat: true; icon: "plus"; label: p.t("New workspace")
                    onClicked: p.activate("win.workspace-new", "")
                }
            }
            Item {
                visible: root.featureOn("workspaces")
                width: parent.width
                height: wsList.implicitHeight
                Accessible.role: Accessible.List
                Accessible.name: p.t("Workspaces")
                Column {
                    id: wsList
                    width: parent.width
                    spacing: 2
                    Repeater { model: root.model.workspaces || []; delegate: WorkspaceRow {} }
                }
            }
            // Bookmarks (P7-T08): all, favourites, then collections; "+" makes one.
            Item {
                visible: root.featureOn("bookmarks")
                width: parent.width; height: bmHeading.implicitHeight
                Heading { id: bmHeading; text: p.t("Bookmarks") }
                IconButton {
                    anchors.right: parent.right; anchors.rightMargin: 14
                    y: bmHeading.topPadding - 4
                    width: 24; height: 24; iconSize: 13; flat: true; icon: "plus"; label: p.t("New collection")
                    onClicked: p.activate("win.collection-new", "")
                }
            }
            Item {
                visible: root.featureOn("bookmarks")
                width: parent.width
                height: bmList.implicitHeight
                Accessible.role: Accessible.List
                Accessible.name: p.t("Bookmarks")
                Column {
                    id: bmList
                    width: parent.width
                    spacing: 2
                    Repeater { model: root.model.bookmarks || []; delegate: ToolRow {} }
                }
            }
            // Recent and Starred (P11-T40): buttons on the heading, so the
            // sidebar is no taller and the tools stay in view.
            Item {
                width: parent.width; height: favHeading.implicitHeight
                Heading { id: favHeading; text: p.t("Favourites") }
                Row {
                    anchors.right: parent.right; anchors.rightMargin: 14
                    y: favHeading.topPadding - 4
                    spacing: 2
                    Repeater {
                        model: root.model.quick || []
                        delegate: IconButton {
                            required property var modelData
                            width: 24; height: 24; iconSize: 13; flat: true
                            icon: modelData.icon; label: modelData.label; tip: modelData.label
                            checked: !!modelData.selected
                            onClicked: p.activate("win.tool-open", modelData.id)
                        }
                    }
                }
            }
            Item {
                width: parent.width
                height: favoritesList.implicitHeight
                Accessible.role: Accessible.List
                Accessible.name: p.t("Sidebar")
                Column {
                    id: favoritesList
                    width: parent.width
                    spacing: 2
                    Repeater { model: root.favorites; delegate: Row_ {} }
                }
            }
            // Colour tags (P11-T49): a dot per colour opens everything
            // tagged with it; a colour in use is filled, one not used yet
            // is a ring.
            Item {
                visible: root.featureOn("tags")
                width: parent.width; height: tagsHeading.implicitHeight
                Heading { id: tagsHeading; text: p.t("Tags") }
            }
            Row {
                visible: root.featureOn("tags")
                anchors.left: parent.left; anchors.leftMargin: 22
                height: 30
                spacing: 6
                Accessible.role: Accessible.List
                Accessible.name: p.t("Colour tags")
                Repeater {
                    model: root.model.tags || []
                    delegate: Rectangle {
                        id: tagDot
                        required property var modelData
                        readonly property color tint: Theme.tag(modelData.id)
                        anchors.verticalCenter: parent.verticalCenter
                        width: 22; height: 22; radius: 11
                        color: modelData.count > 0 ? tint : "transparent"
                        border.width: modelData.selected ? 0 : 2
                        border.color: tint
                        scale: tagHover.hovered ? 1.12 : 1
                        Behavior on scale { enabled: Theme.motion; NumberAnimation { duration: 120 } }
                        Accessible.role: Accessible.Button
                        Accessible.name: modelData.a11y
                        Accessible.onPressAction: p.activate("win.tag-page", modelData.id)
                        // Keyboard: a Tab stop, Up and Down between rows, Enter or Space
                        // opens (UX_GUIDELINES F2, T11).
                        activeFocusOnTab: true
                        Accessible.focusable: true
                        Keys.onReturnPressed: p.activate("win.tag-page", tagDot.modelData.id)
                        Keys.onEnterPressed: p.activate("win.tag-page", tagDot.modelData.id)
                        Keys.onSpacePressed: p.activate("win.tag-page", tagDot.modelData.id)
                        // Space and Enter press this control, before the window's own
                        // shortcuts (Space is Peek) can take them (WCAG 2.1.1).
                        Keys.onShortcutOverride: event => event.accepted = event.key === Qt.Key_Space
                            || event.key === Qt.Key_Return || event.key === Qt.Key_Enter
                        Keys.onDownPressed: { const next = nextItemInFocusChain(true); if (next) next.forceActiveFocus(Qt.TabFocusReason) }
                        Keys.onUpPressed: { const before = nextItemInFocusChain(false); if (before) before.forceActiveFocus(Qt.BacktabFocusReason) }
                        FocusRing { gap: 0 }
                        // The page on screen: a ring around the dot.
                        Rectangle {
                            visible: tagDot.modelData.selected
                            anchors.centerIn: parent
                            width: parent.width + 6; height: width; radius: width / 2
                            color: "transparent"
                            border.width: 2
                            border.color: tagDot.tint
                        }
                        HoverHandler { id: tagHover }
                        TapHandler { onTapped: p.activate("win.tag-page", tagDot.modelData.id) }
                        ToolTip.visible: tagHover.hovered
                        ToolTip.delay: 500
                        ToolTip.text: tagDot.modelData.label + (tagDot.modelData.count ? " · " + tagDot.modelData.count : "")
                    }
                }
            }
            // Cloud (ADR 0017): one row per OneDrive account or library; "+"
            // adds one (nothing contacts Microsoft before that).
            Item {
                visible: root.model.cloudSupported !== false && root.featureOn("cloud")
                width: parent.width; height: visible ? cloudHeading.implicitHeight : 0
                Heading { id: cloudHeading; text: p.t("Cloud") }
                IconButton {
                    anchors.right: parent.right; anchors.rightMargin: 14
                    y: cloudHeading.topPadding - 4
                    width: 24; height: 24; iconSize: 13; flat: true; icon: "plus"; label: p.t("Add a OneDrive account")
                    onClicked: p.activate("win.cloud-add", "")
                }
            }
            Item {
                visible: root.model.cloudSupported !== false && root.featureOn("cloud")
                width: parent.width
                height: visible ? cloudList.implicitHeight : 0
                Accessible.role: Accessible.List
                Accessible.name: p.t("Cloud")
                Column {
                    id: cloudList
                    width: parent.width
                    spacing: 2
                    Repeater { model: root.model.cloud || []; delegate: CloudRow {} }
                    ToolRow {
                        visible: (root.model.cloud || []).some(a => a.kind !== "library")
                        modelData: ({ label: p.t("Shared with me"), icon: "people", action: "win.cloud-page", param: "shared",
                                      selected: root.model.page === "cloud-shared" })
                    }
                }
            }
            // Tools (Phase 5): Free Up Space and Installed.
            Heading { text: p.t("Tools"); visible: (root.model.tools || []).length > 0 }
            Item {
                visible: (root.model.tools || []).length > 0
                width: parent.width
                height: toolsList.implicitHeight
                Accessible.role: Accessible.List
                Accessible.name: p.t("Tools")
                Column {
                    id: toolsList
                    width: parent.width
                    spacing: 2
                    Repeater { model: root.model.tools || []; delegate: ToolRow {} }
                }
            }
            // "Locations ›" opens and closes, as in the reference.
            Heading {
                id: locationsHeading
                text: p.t("Locations")
                visible: root.locations.length > 0
                Accessible.role: Accessible.Button
                Accessible.name: p.t("Locations")
                Accessible.onPressAction: root.locationsOpen = !root.locationsOpen
                // Keyboard: a Tab stop, Up and Down between rows, Enter or Space
                // opens (UX_GUIDELINES F2, T11).
                activeFocusOnTab: true
                Accessible.focusable: true
                Keys.onReturnPressed: root.locationsOpen = !root.locationsOpen
                Keys.onEnterPressed: root.locationsOpen = !root.locationsOpen
                Keys.onSpacePressed: root.locationsOpen = !root.locationsOpen
                // Space and Enter press this control, before the window's own
                // shortcuts (Space is Peek) can take them (WCAG 2.1.1).
                Keys.onShortcutOverride: event => event.accepted = event.key === Qt.Key_Space
                    || event.key === Qt.Key_Return || event.key === Qt.Key_Enter
                Keys.onDownPressed: { const next = nextItemInFocusChain(true); if (next) next.forceActiveFocus(Qt.TabFocusReason) }
                Keys.onUpPressed: { const before = nextItemInFocusChain(false); if (before) before.forceActiveFocus(Qt.BacktabFocusReason) }
                FocusRing { gap: 0 }
                Icon {
                    x: parent.implicitWidth + 4
                    y: parent.topPadding + 2
                    name: "chevron"; size: 14; color: Theme.muted
                    rotation: root.locationsOpen ? 90 : 0
                    Behavior on rotation { enabled: Theme.motion; NumberAnimation { duration: 160 } }
                }
                TapHandler { onTapped: root.locationsOpen = !root.locationsOpen }
            }
            Item {
                width: parent.width
                height: root.locationsOpen ? locationsList.implicitHeight : 0
                clip: true
                visible: root.locations.length > 0 && height > 0
                Behavior on height { enabled: Theme.motion; NumberAnimation { duration: 200; easing.type: Easing.OutCubic } }
                Accessible.role: Accessible.List
                Accessible.name: p.t("Locations")
                Column {
                    id: locationsList
                    width: parent.width
                    spacing: 2
                    Repeater { model: root.locations; delegate: Row_ {} }
                }
            }
        }
    }

    // More rows below: a soft fade above the computer row says the list
    // goes on, instead of a heading cut off from its rows.
    Rectangle {
        anchors.left: parent.left; anchors.leftMargin: 1
        anchors.right: parent.right; anchors.rightMargin: 1
        anchors.bottom: computer.top
        height: 28
        visible: scroller.contentY + scroller.height < scroller.contentHeight - 1
        gradient: Gradient {
            GradientStop { position: 0; color: Theme.alpha(Theme.sidebar, 0) }
            GradientStop { position: 1; color: Theme.sidebar }
        }
    }

    // The computer row: free space on the home drive.
    Rectangle {
        id: computer
        anchors.bottom: parent.bottom; anchors.bottomMargin: 10
        anchors.left: parent.left; anchors.leftMargin: 12
        anchors.right: parent.right; anchors.rightMargin: 12
        height: 58
        radius: 10
        color: root.model.page === "about" ? Theme.alpha(Theme.accent, 0.16) : (computerHover.hovered ? Theme.hover : "transparent")
        Accessible.role: Accessible.Button
        Accessible.name: p.t("Computer")
        Accessible.description: p.t("About This Computer")
        Accessible.onPressAction: p.activate("win.tool-open", "about")
        // Keyboard: a Tab stop, Up and Down between rows, Enter or Space
        // opens (UX_GUIDELINES F2, T11).
        activeFocusOnTab: true
        Accessible.focusable: true
        Keys.onReturnPressed: p.activate("win.tool-open", "about")
        Keys.onEnterPressed: p.activate("win.tool-open", "about")
        Keys.onSpacePressed: p.activate("win.tool-open", "about")
        // Space and Enter press this control, before the window's own
        // shortcuts (Space is Peek) can take them (WCAG 2.1.1).
        Keys.onShortcutOverride: event => event.accepted = event.key === Qt.Key_Space
            || event.key === Qt.Key_Return || event.key === Qt.Key_Enter
        Keys.onDownPressed: { const next = nextItemInFocusChain(true); if (next) next.forceActiveFocus(Qt.TabFocusReason) }
        Keys.onUpPressed: { const before = nextItemInFocusChain(false); if (before) before.forceActiveFocus(Qt.BacktabFocusReason) }
        FocusRing { gap: 0 }
        Rectangle { width: parent.width; height: 1; color: Theme.line }
        Icon { anchors.left: parent.left; anchors.leftMargin: 6; anchors.verticalCenter: parent.verticalCenter; name: "computer"; size: 30; color: Theme.ink }
        Column {
            anchors.left: parent.left; anchors.leftMargin: 46; anchors.verticalCenter: parent.verticalCenter
            width: parent.width - 52
            spacing: 5
            Text { text: p.t("Computer"); color: Theme.ink; font.pixelSize: Theme.px(16); font.weight: Font.Bold }
            Row {
                spacing: 8
                Rectangle {
                    width: 84; height: 5; radius: 2.5; color: Theme.track
                    anchors.verticalCenter: parent.verticalCenter
                    Rectangle { width: parent.width * (root.model.usage || 0); height: 5; radius: 2.5; color: Theme.accentFill }
                }
                Text { text: root.model.free || ""; color: Theme.muted; font.pixelSize: Theme.px(11) }
            }
        }
        HoverHandler { id: computerHover }
        TapHandler { onTapped: p.activate("win.tool-open", "about") }
    }

    component Heading: Text {
        anchors.left: parent.left; anchors.leftMargin: 22
        topPadding: 16
        bottomPadding: 6
        color: Theme.muted
        font.pixelSize: Theme.px(14)
        font.weight: Font.DemiBold
    }

    component Row_: Rectangle {
        id: row
        required property var modelData
        readonly property bool selected: !root.model.page && root.model.selected === modelData.key
        onSelectedChanged: if (selected) Qt.callLater(root.reveal, row)
        Component.onCompleted: if (selected) Qt.callLater(root.reveal, row)
        x: 12
        width: root.width - 24
        height: 38
        radius: 10
        color: selected ? Theme.alpha(Theme.accent, 0.16) : (rowHover.hovered ? Theme.hover : "transparent")
        Behavior on color { ColorAnimation { duration: 120 } }
        Accessible.role: Accessible.Button
        Accessible.name: modelData.label
        Accessible.onPressAction: p.activate("win.go-to", modelData.path)
        // Keyboard: a Tab stop, Up and Down between rows, Enter or Space
        // opens (UX_GUIDELINES F2, T11).
        activeFocusOnTab: true
        Accessible.focusable: true
        Keys.onReturnPressed: p.activate("win.go-to", row.modelData.path)
        Keys.onEnterPressed: p.activate("win.go-to", row.modelData.path)
        Keys.onSpacePressed: p.activate("win.go-to", row.modelData.path)
        // Space and Enter press this control, before the window's own
        // shortcuts (Space is Peek) can take them (WCAG 2.1.1).
        Keys.onShortcutOverride: event => event.accepted = event.key === Qt.Key_Space
            || event.key === Qt.Key_Return || event.key === Qt.Key_Enter
        Keys.onDownPressed: { const next = nextItemInFocusChain(true); if (next) next.forceActiveFocus(Qt.TabFocusReason) }
        Keys.onUpPressed: { const before = nextItemInFocusChain(false); if (before) before.forceActiveFocus(Qt.BacktabFocusReason) }
        Keys.onMenuPressed: { menu.key = row.modelData.key; menu.popup() }
        FocusRing { gap: 0 }

        // One area for both buttons, told apart by the button pressed. Two
        // TapHandlers (left, right) let a left click or touchpad tap open
        // the menu on Qt 6.4 (Ubuntu 24.04). First, so the eject button
        // stays above it.
        MouseArea {
            anchors.fill: parent
            acceptedButtons: Qt.LeftButton | Qt.RightButton
            onClicked: mouse => {
                if (mouse.button === Qt.RightButton) {
                    menu.key = row.modelData.key
                    menu.popup()
                } else {
                    p.activate("win.go-to", row.modelData.path)
                }
            }
        }

        Icon { anchors.left: parent.left; anchors.leftMargin: 10; anchors.verticalCenter: parent.verticalCenter; name: row.modelData.icon; size: 20; color: Theme.accentText }
        Text {
            anchors.left: parent.left; anchors.leftMargin: 42; anchors.verticalCenter: parent.verticalCenter
            width: parent.width - 52 - (eject.visible ? 26 : 0) - (count.visible ? count.implicitWidth + 8 : 0)
            elide: Text.ElideRight
            text: row.modelData.label
            color: Theme.ink
            font.pixelSize: Theme.px(15)
            font.weight: row.selected ? Font.Bold : Font.Normal
        }
        Text {
            id: count
            visible: !!row.modelData.count && !eject.visible
            anchors.right: parent.right; anchors.rightMargin: 12
            anchors.verticalCenter: parent.verticalCenter
            text: row.modelData.count || ""
            color: Theme.faint
            font.pixelSize: Theme.px(14)
        }
        IconButton {
            id: eject
            visible: !!row.modelData.eject
            anchors.right: parent.right; anchors.rightMargin: 4
            anchors.verticalCenter: parent.verticalCenter
            width: 26; height: 26; flat: true; icon: "eject"; iconSize: 14
            label: p.t("Eject ") + row.modelData.label
            onClicked: p.activate("win.sidebar-eject", row.modelData.key)
        }
        HoverHandler { id: rowHover }
        FolderDrop {
            id: rowDrop
            anchors.fill: parent
            target: row.modelData.uri
        }
        Rectangle {
            anchors.fill: parent; radius: parent.radius
            color: "transparent"; border.color: Theme.accent; border.width: 2
            visible: rowDrop.containsDrag
        }
    }

    component CloudRow: Rectangle {
        id: cloudRow
        required property var modelData
        readonly property bool browse: modelData.mode === "browse"
        x: 12
        width: root.width - 24
        height: 38
        radius: 10
        color: cloudHover.hovered ? Theme.hover : "transparent"
        Accessible.role: Accessible.Button
        Accessible.name: modelData.label
        Accessible.description: modelData.tip
        Accessible.onPressAction: cloudRow.go()
        // Keyboard: a Tab stop, Up and Down between rows, Enter or Space
        // opens (UX_GUIDELINES F2, T11).
        activeFocusOnTab: true
        Accessible.focusable: true
        Keys.onReturnPressed: cloudRow.go()
        Keys.onEnterPressed: cloudRow.go()
        Keys.onSpacePressed: cloudRow.go()
        // Space and Enter press this control, before the window's own
        // shortcuts (Space is Peek) can take them (WCAG 2.1.1).
        Keys.onShortcutOverride: event => event.accepted = event.key === Qt.Key_Space
            || event.key === Qt.Key_Return || event.key === Qt.Key_Enter
        Keys.onDownPressed: { const next = nextItemInFocusChain(true); if (next) next.forceActiveFocus(Qt.TabFocusReason) }
        Keys.onUpPressed: { const before = nextItemInFocusChain(false); if (before) before.forceActiveFocus(Qt.BacktabFocusReason) }
        FocusRing { gap: 0 }
        function go() {
            if (modelData.state === "setup") p.activate("win.cloud-setup-ask", modelData.id)
            else if (browse) p.activate("win.cloud-page", "browse|" + modelData.id)
            else p.activate("win.go-to", modelData.path)
        }
        Icon { anchors.left: parent.left; anchors.leftMargin: 10; anchors.verticalCenter: parent.verticalCenter; name: cloudRow.modelData.kind === "library" ? "building" : "cloud"
               size: 20; color: Theme.accentText }
        Text {
            anchors.left: parent.left; anchors.leftMargin: 42; anchors.verticalCenter: parent.verticalCenter
            width: parent.width - 70
            elide: Text.ElideRight
            text: cloudRow.modelData.label
            color: Theme.ink
            font.pixelSize: Theme.px(15)
        }
        // Status: arrows while syncing, bars when paused, red when it needs you.
        Item {
            anchors.right: parent.right; anchors.rightMargin: 10
            anchors.verticalCenter: parent.verticalCenter
            width: 16; height: 16
            Icon {
                anchors.centerIn: parent
                visible: ["syncing", "paused", "setup"].indexOf(cloudRow.modelData.state) >= 0
                name: cloudRow.modelData.state === "paused" ? "pause" : cloudRow.modelData.state === "setup" ? "info" : "sync"
                size: 14; color: Theme.muted
                RotationAnimation on rotation { running: cloudRow.modelData.state === "syncing" && Theme.motion
                                                from: 0; to: 360; duration: 1600; loops: Animation.Infinite }
            }
            Rectangle {
                anchors.centerIn: parent
                visible: ["error", "signin", "confirm", "offline"].indexOf(cloudRow.modelData.state) >= 0
                width: 9; height: 9; radius: 4.5
                color: cloudRow.modelData.state === "offline" ? Theme.faint : Theme.danger
            }
        }
        HoverHandler { id: cloudHover }
        ToolTip.visible: cloudHover.hovered && !!modelData.tip
        ToolTip.delay: 500
        ToolTip.text: modelData.tip || ""
        // One area for both buttons, as for the places above (Qt 6.4).
        MouseArea {
            anchors.fill: parent
            acceptedButtons: Qt.LeftButton | Qt.RightButton
            onClicked: mouse => {
                if (mouse.button === Qt.RightButton) {
                    cloudMenu.account = cloudRow.modelData
                    cloudMenu.popup()
                } else {
                    cloudRow.go()
                }
            }
        }
    }

    MenuPopup {
        id: cloudMenu
        context: true
        property var account: ({})
        readonly property string id: account.id || ""
        model: [
            { text: p.t("Open"), action: account.mode === "browse" ? "win.cloud-page" : "win.go-to",
              param: account.mode === "browse" ? "browse|" + id : (account.path || "") },
            { text: p.t("Sync Now"), action: "win.cloud-sync-now", param: id },
            account.state === "paused"
                ? { text: p.t("Resume Syncing"), action: "win.cloud-resume", param: id }
                : { text: p.t("Pause for 2 Hours"), action: "win.cloud-pause", param: id + "|7200" },
            { separator: true },
            { text: p.t("Activity"), action: "win.cloud-page", param: "activity|" + id },
            { text: p.t("Choose Folders…"), action: "win.cloud-folders-ask", param: id, enabled: account.mode !== "browse" },
            { text: p.t("Account Settings…"), action: "win.cloud-preferences", param: "" },
            { separator: true },
            { text: p.t("Sign Out…"), action: "win.cloud-signout-ask", param: id }
        ]
    }

    component ToolRow: Rectangle {
        id: tool
        required property var modelData
        readonly property bool selected: !!modelData.selected
        onSelectedChanged: if (selected) Qt.callLater(root.reveal, tool)
        Component.onCompleted: if (selected) Qt.callLater(root.reveal, tool)
        x: 12
        width: root.width - 24
        height: 38
        radius: 10
        color: modelData.selected ? Theme.alpha(Theme.accent, 0.16) : (toolHover.hovered ? Theme.hover : "transparent")
        Accessible.role: Accessible.Button
        Accessible.name: modelData.label
        Accessible.onPressAction: tool.go()
        // Keyboard: a Tab stop, Up and Down between rows, Enter or Space
        // opens (UX_GUIDELINES F2, T11).
        activeFocusOnTab: true
        Accessible.focusable: true
        Keys.onReturnPressed: tool.go()
        Keys.onEnterPressed: tool.go()
        Keys.onSpacePressed: tool.go()
        // Space and Enter press this control, before the window's own
        // shortcuts (Space is Peek) can take them (WCAG 2.1.1).
        Keys.onShortcutOverride: event => event.accepted = event.key === Qt.Key_Space
            || event.key === Qt.Key_Return || event.key === Qt.Key_Enter
        Keys.onDownPressed: { const next = nextItemInFocusChain(true); if (next) next.forceActiveFocus(Qt.TabFocusReason) }
        Keys.onUpPressed: { const before = nextItemInFocusChain(false); if (before) before.forceActiveFocus(Qt.BacktabFocusReason) }
        FocusRing { gap: 0 }
        // Tools open a page; Bookmarks rows pass their own action (P7-T08).
        function go() { p.activate(modelData.action || "win.tool-open", modelData.param !== undefined ? modelData.param : modelData.id) }
        Icon { anchors.left: parent.left; anchors.leftMargin: 10; anchors.verticalCenter: parent.verticalCenter; name: tool.modelData.icon; size: 20; color: Theme.accentText }
        Text {
            anchors.left: parent.left; anchors.leftMargin: 42; anchors.verticalCenter: parent.verticalCenter
            text: tool.modelData.label
            color: Theme.ink
            font.pixelSize: Theme.px(15)
            font.weight: tool.modelData.selected ? Font.Bold : Font.Normal
        }
        Text {
            visible: tool.modelData.count !== undefined && tool.modelData.count !== null
            anchors.right: parent.right; anchors.rightMargin: 12
            anchors.verticalCenter: parent.verticalCenter
            text: tool.modelData.count === undefined || tool.modelData.count === null ? "" : tool.modelData.count
            color: Theme.faint
            font.pixelSize: Theme.px(14)
        }
        HoverHandler { id: toolHover }
        TapHandler { onTapped: tool.go() }
    }

    component WorkspaceRow: Rectangle {
        id: wsRow
        required property var modelData
        readonly property bool current: !!modelData.open
        onCurrentChanged: if (current) Qt.callLater(root.reveal, wsRow)
        Component.onCompleted: if (current) Qt.callLater(root.reveal, wsRow)
        x: 12
        width: root.width - 24
        height: 38
        radius: 10
        color: modelData.open ? Theme.alpha(Theme.accent, 0.16) : (wsHover.hovered ? Theme.hover : "transparent")
        Accessible.role: Accessible.Button
        Accessible.name: modelData.name
        Accessible.onPressAction: p.activate("win.workspace-open", String(modelData.id))
        // Keyboard: a Tab stop, Up and Down between rows, Enter or Space
        // opens (UX_GUIDELINES F2, T11).
        activeFocusOnTab: true
        Accessible.focusable: true
        Keys.onReturnPressed: p.activate("win.workspace-open", String(wsRow.modelData.id))
        Keys.onEnterPressed: p.activate("win.workspace-open", String(wsRow.modelData.id))
        Keys.onSpacePressed: p.activate("win.workspace-open", String(wsRow.modelData.id))
        // Space and Enter press this control, before the window's own
        // shortcuts (Space is Peek) can take them (WCAG 2.1.1).
        Keys.onShortcutOverride: event => event.accepted = event.key === Qt.Key_Space
            || event.key === Qt.Key_Return || event.key === Qt.Key_Enter
        Keys.onDownPressed: { const next = nextItemInFocusChain(true); if (next) next.forceActiveFocus(Qt.TabFocusReason) }
        Keys.onUpPressed: { const before = nextItemInFocusChain(false); if (before) before.forceActiveFocus(Qt.BacktabFocusReason) }
        FocusRing { gap: 0 }
        MiniFolder { anchors.left: parent.left; anchors.leftMargin: 9; anchors.verticalCenter: parent.verticalCenter; size: 22; kind: wsRow.modelData.color }
        Text { anchors.left: parent.left; anchors.leftMargin: 42; anchors.verticalCenter: parent.verticalCenter; width: parent.width - 52; elide: Text.ElideRight
               text: wsRow.modelData.name; color: Theme.ink; font.pixelSize: Theme.px(15)
               font.weight: wsRow.modelData.open ? Font.Bold : Font.Normal }
        HoverHandler { id: wsHover }
        FolderDrop { id: wsDrop; anchors.fill: parent; target: "workspace:" + wsRow.modelData.id }
        Rectangle { anchors.fill: parent; radius: parent.radius; color: "transparent"; border.color: Theme.accent
                    border.width: 2; visible: wsDrop.containsDrag }
        MouseArea {
            anchors.fill: parent
            acceptedButtons: Qt.LeftButton | Qt.RightButton
            onClicked: mouse => {
                if (mouse.button === Qt.RightButton) p.activate("win.workspace-edit-ask", String(wsRow.modelData.id))
                else p.activate("win.workspace-open", String(wsRow.modelData.id))
            }
        }
    }

    Menu {
        id: menu
        property string key: ""
        MenuItem { text: p.t("Move Up"); onTriggered: p.activate("win.sidebar-move-up", menu.key) }
        MenuItem { text: p.t("Move Down"); onTriggered: p.activate("win.sidebar-move-down", menu.key) }
        MenuItem { text: p.t("Hide"); onTriggered: p.activate("win.sidebar-hide", menu.key) }
    }
}
