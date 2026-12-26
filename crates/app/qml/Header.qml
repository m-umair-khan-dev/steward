// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import QtQuick.Controls.Basic

// The header (DESIGN.md §3.3; reference smart-downloads.png): back/forward
// pill, folder title, grouping and view controls, preview toggle, filter
// field, menu and window buttons. Empty areas move the window.
Rectangle {
    id: root
    property var folder: ({})
    property var nav: ({})
    property var prefs: ({})
    property var ops: ({ jobs: [] })
    property var cloud: ({ accounts: [] })
    property alias filterField: filter
    /// A tool page's title ("Free Up Space"): the folder controls hide.
    property string tool: ""
    property bool twoPanes: false
    // A tiled window (P14-T34): what doesn't fit folds into the Sort menu,
    // and the filter shrinks to its icon until it is used.
    // Which optional buttons the person keeps (Customise Toolbar, T36).
    // What they hide folds into the menus, like what doesn't fit.
    function has(id) { return (root.prefs.toolbar || ["group", "view", "sort", "preview", "filter"]).indexOf(id) >= 0 }
    readonly property bool groupShown: width >= 820 && has("group")
    readonly property bool viewShown: width >= 560 && has("view")
    readonly property bool sortShown: !root.navOnly && has("sort")
    readonly property bool previewShown: root.width >= 640 && has("preview")
    // What the toolbar doesn't show, at the top of the main menu.
    readonly property var folded: root.tool ? [] : (root.sortShown ? [] : [
        { text: p.t("Sort and View"), icon: "sort", submenu: root.sortEntries }
    ]).concat(root.navOnly || !has("filter") ? [
        { text: p.t("Filter This Folder…"), action: "win.filter", param: "" }
    ] : []).concat(!root.previewShown && root.width >= 640 ? [
        { text: p.t("Preview Pane"), action: "win.toggle-preview", param: "", checked: !!root.prefs.preview }
    ] : [])
    readonly property bool filterSmall: width < 700
    // The smallest windows (a toolbar under 460, a window under about 534):
    // the toolbar keeps only navigation, so the folder’s name has room. Sort moves into the main
    // menu, and the filter opens with Ctrl+F or from the menu.
    readonly property bool navOnly: width < 460
    // Sort, size, and (in a narrow window) the view and grouping: the Sort
    // button's menu, or the main menu's Sort and View when only navigation
    // fits.
    readonly property var sortEntries: [
        { text: p.t("Name"), action: "win.sort-by", param: "name", checked: root.folder.sort === "name" },
        { text: p.t("Size"), action: "win.sort-by", param: "size", checked: root.folder.sort === "size" },
        { text: p.t("Modified"), action: "win.sort-by", param: "modified", checked: root.folder.sort === "modified" },
        { text: p.t("Created"), action: "win.sort-by", param: "created", checked: root.folder.sort === "created" },
        { text: p.t("Kind"), action: "win.sort-by", param: "kind", checked: root.folder.sort === "kind" },
        { separator: true },
        { text: p.t("Descending"), action: "win.sort-descending", param: "", checked: !!root.folder.descending },
        { separator: true },
        { text: p.t("Larger"), action: "win.zoom-in", param: "" },
        { text: p.t("Smaller"), action: "win.zoom-out", param: "" },
        { text: p.t("Normal Size"), action: "win.zoom-reset", param: "" }
    ].concat(root.viewShown ? [] : [
        { separator: true },
        { text: p.t("List"), action: "win.view-mode", param: "list", checked: root.folder.viewMode === "list" },
        { text: p.t("Columns"), action: "win.view-mode", param: "columns", checked: root.folder.viewMode === "columns" },
        { text: p.t("Grid"), action: "win.view-mode", param: "grid", checked: (root.folder.viewMode || "grid") === "grid" }
    ]).concat(root.groupShown ? [] : [
        { separator: true },
        { text: p.t("Group by Kind"), action: "win.group-by", param: "kind", checked: root.folder.groupBy === "kind" },
        { text: p.t("Group by Date"), action: "win.group-by", param: "created", checked: root.folder.groupBy === "created" },
        { text: p.t("No Groups"), action: "win.group-by", param: "none", checked: (root.folder.groupBy || "none") === "none" }
    ])
    height: 60
    color: Theme.pane
    Accessible.role: Accessible.ToolBar
    Accessible.name: p.t("Main toolbar")

    DragHandler { target: null; onActiveChanged: if (active) root.Window.window.startSystemMove() }
    // Right-click on the toolbar's free space: Customise Toolbar (T36), as
    // in Finder.
    TapHandler {
        acceptedButtons: Qt.RightButton
        onTapped: toolbarMenu.popup()
    }
    MenuPopup {
        id: toolbarMenu
        context: true
        model: [{ text: p.t("Customise Toolbar…"), action: "win.customize-toolbar", param: "" }]
    }
    TapHandler {
        onDoubleTapped: {
            const w = root.Window.window
            w.visibility = w.visibility === Window.Maximized ? Window.Windowed : Window.Maximized
        }
    }

    Row {
        id: left
        anchors.left: parent.left
        anchors.leftMargin: 16
        anchors.verticalCenter: parent.verticalCenter
        spacing: 14
        Rectangle {
            width: 78; height: 38; radius: 19
            color: Theme.pane
            border.color: Theme.line
            layer.enabled: Theme.effects
            layer.samplerName: "tex"
            layer.effect: FxShadow { shadowOpacity: 0.10; shadowBlur: 0.5; shadowVerticalOffset: 1 }
            Row {
                anchors.centerIn: parent
                IconButton { width: 36; height: 32; flat: true; icon: "back"; label: p.t("Back"); action: "win.back"
                             enabled: !!root.nav.back; onClicked: p.activate("win.back", "") }
                IconButton { width: 36; height: 32; flat: true; icon: "forward"; label: p.t("Forward"); action: "win.forward"
                             enabled: !!root.nav.forward; onClicked: p.activate("win.forward", "") }
            }
        }
        Text {
            anchors.verticalCenter: parent.verticalCenter
            text: root.tool || root.folder.title || ""
            color: Theme.ink
            Accessible.role: Accessible.StaticText
            Accessible.name: text
            font.pixelSize: Theme.px(root.navOnly ? 18 : 21)
            font.weight: Font.DemiBold
            elide: Text.ElideRight
            // Room left of the controls: margins, the nav pill and the spacing.
            width: Math.max(0, Math.min(implicitWidth, root.width - right.width - 16 - 78 - 14 - 24))
        }
    }

    Row {
        id: right
        anchors.right: parent.right
        anchors.rightMargin: 12
        anchors.verticalCenter: parent.verticalCenter
        spacing: 8

        // Says what None, Kind and Date are about (F16; Apple HIG, Segmented
        // controls); under its own switch (T48). The control already has the
        // name "Group by" for screen readers, so this is not read twice.
        Text {
            visible: !root.tool && root.groupShown && Theme.groupLabel
            anchors.verticalCenter: parent.verticalCenter
            text: p.t("Group")
            color: Theme.muted
            font.pixelSize: Theme.textBody
            Accessible.ignored: true
        }
        Segmented {
            visible: !root.tool && root.groupShown
            name: p.t("Group by")
            options: [{ id: "none", label: p.t("None") }, { id: "kind", label: p.t("Kind") }, { id: "created", label: p.t("Date") }]
            current: root.folder.groupBy || "none"
            onPicked: id => p.activate("win.group-by", id)
        }
        Segmented {
            visible: !root.tool && root.viewShown
            name: p.t("View")
            options: [{ id: "list", icon: "list", a11y: p.t("List") }, { id: "columns", icon: "columns", a11y: p.t("Columns") },
                      { id: "grid", icon: "grid", a11y: p.t("Grid") }]
            current: root.folder.viewMode || "grid"
            onPicked: id => p.activate("win.view-mode", id)
        }
        // Extra buttons the person added (T36), before the standard ones.
        Repeater {
            model: root.tool || root.navOnly ? [] : [
                { id: "new-folder", icon: "folder-plus", label: p.t("New Folder"), action: "win.new-folder" },
                { id: "search", icon: "search", label: p.t("Find Anything"), action: "win.search" },
                { id: "dual-pane", icon: "columns", label: p.t("Two Panes"), action: "win.dual-pane" },
                { id: "show-hidden", icon: "eye", label: p.t("Show Hidden Files"), action: "win.show-hidden" },
                { id: "terminal", icon: "terminal", label: p.t("Open in Terminal"), action: "win.open-terminal" }
            ].filter(b => root.has(b.id))
            delegate: IconButton {
                required property var modelData
                icon: modelData.icon; label: modelData.label; action: modelData.action
                checked: (modelData.id === "show-hidden" && !!root.prefs.showHidden)
                         || (modelData.id === "dual-pane" && root.twoPanes)
                onClicked: p.activate(modelData.action, "")
            }
        }
        IconButton {
            visible: !root.tool && root.sortShown
            icon: "sort"; label: p.t("Sort and size")
            onClicked: sortMenu.popup()
            MenuPopup {
                id: sortMenu
                model: root.sortEntries
            }
        }
        IconButton {
            // Hidden where the preview has no room (under 640, Main.qml).
            visible: !root.tool && root.previewShown
            icon: "preview"; label: p.t("Preview pane"); action: "win.toggle-preview"
            checked: !!root.prefs.preview
            onClicked: p.activate("win.toggle-preview", "")
        }
        TextField {
            id: filter
            visible: !root.tool
            readonly property bool folded: (root.navOnly || !root.has("filter")) && !activeFocus && text === ""
            // Narrower on small windows, so the folder title keeps its room;
            // none at all in the smallest, until Ctrl+F or the menu opens it.
            width: folded ? 0 : root.filterSmall && !activeFocus && text === "" ? 36 : root.width < 1100 ? 150 : 200
            opacity: folded ? 0 : 1
            Behavior on width { enabled: Theme.motion; NumberAnimation { duration: 160; easing.type: Easing.OutCubic } }
            height: 36
            placeholderText: width > 60 ? p.t("Filter this folder") : ""
            placeholderTextColor: Theme.faint
            color: Theme.ink
            leftPadding: 34
            font.pixelSize: Theme.px(13)
            Accessible.name: p.t("Filter this folder")
            background: Rectangle {
                radius: 18
                color: Theme.pane
                border.color: filter.activeFocus ? Theme.accent : Theme.controlEdge
                border.width: 1.5
                Icon { x: 11; anchors.verticalCenter: parent.verticalCenter; name: "search"; size: 16; color: Theme.faint }
            }
            onTextChanged: p.filter(text)
            Keys.onEscapePressed: { text = ""; root.Window.window.contentItem.forceActiveFocus() }
        }
        // OneDrive (ADR 0017): shows in a OneDrive folder; opens the flyout.
        Item {
            readonly property var account: root.cloud.here || null
            readonly property string state: account && account.status ? (account.status.state || "") : ""
            visible: account !== null && !root.tool
            width: visible ? 34 : 0
            height: 34
            IconButton {
                anchors.fill: parent
                icon: parent.state === "syncing" ? "sync" : parent.state === "paused" ? "pause" : "cloud"
                label: p.t("OneDrive status")
                tip: p.t("OneDrive status")
                checked: flyout.opened
                onClicked: flyout.opened ? flyout.close() : flyout.open()
            }
            // The status dot: red when something needs attention.
            Rectangle {
                visible: ["error", "signin", "confirm"].indexOf(parent.state) >= 0
                         || (parent.account && parent.account.status && (parent.account.status.problems || []).length > 0)
                width: 10; height: 10; radius: 5
                x: parent.width - 9; y: -1
                color: Theme.danger
                border.color: Theme.pane; border.width: 2
            }
            CloudFlyout {
                id: flyout
                y: parent.height + 8
                x: parent.width - width
                account: parent.account
                activity: root.cloud.activity || []
            }
        }
        // The queue (P2-T07): shows while something runs.
        Item {
            visible: (root.ops.jobs || []).length > 0
            width: visible ? 34 : 0
            height: 34
            IconButton {
                id: queueButton
                anchors.fill: parent
                icon: "progress"; label: p.t("Operations")
                checked: jobs.opened
                onClicked: jobs.opened ? jobs.close() : jobs.open()
            }
            // Progress ring around the button.
            Canvas {
                anchors.fill: parent
                anchors.margins: -3
                property real fraction: root.ops.fraction || 0
                onFractionChanged: requestPaint()
                onPaint: {
                    const ctx = getContext("2d")
                    ctx.reset()
                    ctx.lineWidth = 3
                    ctx.strokeStyle = Theme.accent
                    ctx.beginPath()
                    ctx.arc(width / 2, height / 2, width / 2 - 2, -Math.PI / 2, -Math.PI / 2 + 2 * Math.PI * fraction)
                    ctx.stroke()
                }
            }
            JobsPopup {
                id: jobs
                y: parent.height + 8
                x: parent.width - width
                jobs: root.ops.jobs || []
            }
        }
        // A newer Steward for this edition (P14-T05): a quiet button, never a
        // pop-up; it opens Software Update.
        Rectangle {
            id: updateButton
            readonly property var u: (root.prefs || {}).update || ({})
            visible: !!u.badge
            anchors.verticalCenter: parent.verticalCenter
            height: 26; radius: 13
            width: updateRow.implicitWidth + 20
            color: updateTap.hovered ? Theme.accentFillHover : Theme.accentFill
            Row {
                id: updateRow
                anchors.centerIn: parent
                spacing: 5
                Icon { name: "download"; size: 13; color: Theme.accentInk; anchors.verticalCenter: parent.verticalCenter }
                Text { text: p.t("Update"); color: Theme.accentInk; font.pixelSize: Theme.px(12); font.weight: Font.DemiBold
                       anchors.verticalCenter: parent.verticalCenter }
            }
            HoverHandler { id: updateTap; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: p.activate("win.update-show", "") }
            Accessible.role: Accessible.Button
            Accessible.name: p.t("Update to Steward %1").arg(u.latest || "")
            Accessible.onPressAction: p.activate("win.update-show", "")
        }
        IconButton {
            id: menuButton
            icon: "more"; label: p.t("Main menu")
            // Filled while its menu is open, so it is plain where the menu came from.
            checked: mainMenu.visible
            onClicked: mainMenu.visible ? mainMenu.close() : mainMenu.open()
            MenuPopup {
                id: mainMenu
                // Below the button, its right edge on the button's, pointing at it.
                x: menuButton.width - width
                y: menuButton.height + 10
                pointAt: width - menuButton.width / 2
                // A press on the button itself closes the menu through the
                // button, not twice.
                closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutsideParent
                // The commonest edits as a row of icons on top.
                quick: [
                    { text: p.t("Undo"), a11y: root.ops.undo ? p.t("Undo ") + root.ops.undo : p.t("Undo"), icon: "undo",
                      action: "win.undo", param: "", enabled: !!root.ops.undo },
                    { text: p.t("Redo"), a11y: root.ops.redo ? p.t("Redo ") + root.ops.redo : p.t("Redo"), icon: "redo",
                      action: "win.redo", param: "", enabled: !!root.ops.redo },
                    { text: p.t("New Folder"), icon: "folder-plus", action: "win.new-folder", param: "", enabled: !root.ops.trash },
                    { text: p.t("Paste"), icon: "paste", action: "win.paste", param: "", enabled: !root.ops.trash },
                    { text: p.t("Select All"), icon: "select-all", action: "win.select-all", param: "" }
                ]
                model: (root.folded.length ? root.folded.concat([{ separator: true }]) : []).concat([
                    { text: p.t("Select Matching…"), action: "win.select-matching-ask", param: "" },
                    { text: p.t("Invert Selection"), action: "win.invert-selection", param: "" },
                    { separator: true },
                    { text: p.t("Show Hidden Files"), action: "win.show-hidden", param: "", checked: !!root.prefs.showHidden },
                    { text: p.t("Expand Sidebar"), action: "win.toggle-sidebar", param: "", checked: !!root.prefs.sidebar },
                    // Beside the other layout switches, with its key (F3) shown.
                    { text: p.t("Two Panes"), action: "win.dual-pane", param: "", checked: root.twoPanes,
                      visible: !root.tool },
                    { text: p.t("Restore Sidebar"), action: "win.sidebar-reset", param: "" },
                    { text: p.t("Customise Toolbar…"), action: "win.customize-toolbar", param: "", visible: !root.tool },
                    { separator: true },
                    { text: p.t("Style"), choices: [
                        { icon: "auto-style", a11y: p.t("Follow System Style"), action: "app.color-scheme", param: "system",
                          checked: root.prefs.colorScheme === "system" },
                        { icon: "sun", a11y: p.t("Light"), action: "app.color-scheme", param: "light",
                          checked: root.prefs.colorScheme === "light" },
                        { icon: "moon", a11y: p.t("Dark"), action: "app.color-scheme", param: "dark",
                          checked: root.prefs.colorScheme === "dark" }] },
                    { separator: true },
                    { text: p.t("Preferences"), action: "app.preferences", param: "" },
                    { text: p.t("Find a Command…"), action: "win.palette", param: "" },
                    { text: p.t("Tips"), action: "win.tips", param: "" },
                    { text: p.t("Keyboard Shortcuts"), action: "win.show-help-overlay", param: "" },
                    { text: (root.prefs.update || {}).badge ? p.t("Update to Steward %1…").arg(root.prefs.update.latest)
                                                             : p.t("Check for Updates…"),
                      action: (root.prefs.update || {}).badge ? "win.update-show" : "win.update-check", param: "" },
                    { text: p.t("Report a Bug"), action: "app.report-bug", param: "" },
                    { text: p.t("About Steward"), action: "app.about", param: "" },
                    { separator: true },
                    { text: p.t("Quit"), action: "app.quit", param: "" }
                ])
            }
        }
        Item { width: 4; height: 1 }
        // Window buttons (Ubuntu side: right).
        IconButton { width: 28; height: 28; iconSize: 14; icon: "minimize"; label: p.t("Minimize")
                     onClicked: root.Window.window.showMinimized() }
        IconButton { width: 28; height: 28; iconSize: 13; icon: "maximize"; label: p.t("Maximize")
                     onClicked: { const w = root.Window.window
                                  w.visibility = w.visibility === Window.Maximized ? Window.Windowed : Window.Maximized } }
        IconButton { width: 28; height: 28; iconSize: 14; icon: "close"; label: p.t("Close"); action: "win.close-window"
                     onClicked: p.activate("win.close-window", "") }
    }
}
