// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Dialogs

// Preferences (P6-T03): General, Appearance, Shortcuts (the list of every
// key, from the same table that binds them), Search and index, and What's
// New: every version's notes, newest first (P11-T33).
Sheet {
    id: root
    property var prefs: ({})
    property var accels: []
    /// OneDrive (Preferences › Cloud) and which page to open on.
    property var cloud: ({ accounts: [] })
    property var info: ({})

    // Shortcuts (P7-T11): change, clear, restore defaults. While a new key is
    // being recorded, every app shortcut is paused (Main.qml).
    property string recording: ""
    property string recordingName: ""

    // Qt key-sequence text for a key press, e.g. "Ctrl+Shift+O".
    function sequence(event) {
        const named = {
            [Qt.Key_Left]: "Left", [Qt.Key_Right]: "Right", [Qt.Key_Up]: "Up", [Qt.Key_Down]: "Down",
            [Qt.Key_Home]: "Home", [Qt.Key_End]: "End", [Qt.Key_PageUp]: "PgUp", [Qt.Key_PageDown]: "PgDown",
            [Qt.Key_Delete]: "Del", [Qt.Key_Insert]: "Ins", [Qt.Key_Space]: "Space", [Qt.Key_Return]: "Return",
            [Qt.Key_Enter]: "Enter", [Qt.Key_Tab]: "Tab", [Qt.Key_Backspace]: "Backspace",
            [Qt.Key_Comma]: ",", [Qt.Key_Period]: ".", [Qt.Key_Slash]: "/", [Qt.Key_Minus]: "-",
            [Qt.Key_Equal]: "=", [Qt.Key_Plus]: "+", [Qt.Key_Semicolon]: ";", [Qt.Key_Apostrophe]: "'",
            [Qt.Key_BracketLeft]: "[", [Qt.Key_BracketRight]: "]", [Qt.Key_Backslash]: "\\",
            [Qt.Key_QuoteLeft]: "`", [Qt.Key_Question]: "?", [Qt.Key_Menu]: "Menu"
        }
        let key = named[event.key]
        if (!key && event.key >= Qt.Key_A && event.key <= Qt.Key_Z) key = String.fromCharCode(event.key)
        if (!key && event.key >= Qt.Key_0 && event.key <= Qt.Key_9) key = String.fromCharCode(event.key)
        if (!key && event.key >= Qt.Key_F1 && event.key <= Qt.Key_F35) key = "F" + (event.key - Qt.Key_F1 + 1)
        if (!key) return ""       // a modifier on its own, or a key we cannot name
        let parts = []
        if (event.modifiers & Qt.ControlModifier) parts.push("Ctrl")
        if (event.modifiers & Qt.AltModifier) parts.push("Alt")
        if (event.modifiers & Qt.ShiftModifier) parts.push("Shift")
        if (event.modifiers & Qt.MetaModifier) parts.push("Meta")
        parts.push(key)
        return parts.join("+")
    }

    property string page: "general"
    // Every version's release notes, read when What's New is first shown.
    property var releases: []
    onPageChanged: {
        lastPage = page
        if (page === "news" && releases.length === 0) releases = JSON.parse(p.releases())
    }
    title: p.t("Preferences")
    // Wide enough for all seven page names in one row (with the tabs'
    // narrower padding), down to the window's smallest width.
    cardWidth: 900
    cardHeight: 600
    // Reopens where the person left it, unless a caller asks for a page
    // (UX_GUIDELINES T33; GNOME HIG, Preferences). Kept for this run only.
    property string lastPage: "general"
    // Appearance › Layout starts folded: its switches are for going back
    // to the earlier look, which few people need (progressive disclosure).
    property bool layoutOpen: false
    onVisibleChanged: { if (visible) page = root.info.page || lastPage; else recording = "" }

    // A terminal or editor chooser: the apps found, the system's default
    // (terminals), and "Your own command" with {} for the folder.
    component OpenInChoice: Column {
        id: openIn
        property string role: "terminal"
        property string label: ""
        readonly property var info: root.prefs.openIn || ({})
        readonly property var apps: (role === "terminal" ? info.terminals : info.editors) || []
        readonly property string chosen: (role === "terminal" ? info.terminal : info.editor) || ""
        readonly property var options: (role === "terminal" && info.systemTerminal
                                         ? [{ id: "", label: p.t("The system’s terminal") }] : [])
                                        .concat(apps)
                                        .concat([{ id: "custom", label: p.t("Your own command…") }])
        width: parent.width
        spacing: 4
        Item {
            width: parent.width; height: 48
            Text { anchors.verticalCenter: parent.verticalCenter; text: openIn.label; color: Theme.ink; font.pixelSize: Theme.px(14) }
            ComboBox {
                id: combo
                anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter
                width: 240
                model: openIn.options
                textRole: "label"
                currentIndex: Math.max(0, openIn.options.findIndex(o => o.id === openIn.chosen))
                Accessible.name: openIn.label
                onActivated: index => p.setpref("open-in-" + openIn.role, openIn.options[index].id)
                // In the app's style: a white rounded box with a chevron.
                implicitHeight: 34
                background: Rectangle { radius: 10; color: Theme.pane; border.color: combo.activeFocus ? Theme.accent : Theme.controlEdge }
                contentItem: Text {
                    leftPadding: 12; rightPadding: 30
                    verticalAlignment: Text.AlignVCenter
                    text: combo.displayText; color: Theme.ink; font.pixelSize: Theme.px(13); elide: Text.ElideRight
                }
                indicator: Icon { x: combo.width - width - 10; anchors.verticalCenter: parent.verticalCenter
                                  name: "chevron"; size: 14; rotation: 90; color: Theme.muted }
                popup.background: Rectangle { radius: 12; color: Theme.card; border.color: Theme.line }
                delegate: ItemDelegate {
                    required property var modelData
                    required property int index
                    width: combo.width
                    highlighted: combo.highlightedIndex === index
                    contentItem: Text { text: parent.modelData.label; color: Theme.ink; font.pixelSize: Theme.px(13)
                                        verticalAlignment: Text.AlignVCenter }
                    background: Rectangle { radius: 8; color: parent.highlighted ? Theme.hover : "transparent" }
                }
            }
        }
        TextField {
            visible: openIn.chosen === "custom"
            width: parent.width
            placeholderText: openIn.role === "terminal" ? p.t("e.g. foot -D {}") : p.t("e.g. hx {}")
            text: (openIn.role === "terminal" ? openIn.info.terminalCommand : openIn.info.editorCommand) || ""
            Accessible.name: openIn.label + p.t(": your own command")
            color: Theme.ink
            background: Rectangle { radius: 9; color: Theme.pane; border.color: Theme.line }
            onEditingFinished: p.setpref("open-in-" + openIn.role + "-command", text)
        }
    }

    // A switch with a line of explanation.
    component PrefSwitch: Item {
        id: ps
        property string label: ""
        property string note: ""
        property string key: ""
        property bool on: false
        // Held on by a system setting: shown on and not changeable here.
        property bool locked: false
        width: parent.width; height: 70
        Column {
            anchors.verticalCenter: parent.verticalCenter
            width: parent.width - 70
            Text { text: ps.label; color: Theme.ink; font.pixelSize: Theme.px(14) }
            Text { width: parent.width; wrapMode: Text.WordWrap; color: Theme.muted; font.pixelSize: Theme.px(12); text: ps.note
                   Accessible.role: Accessible.StaticText; Accessible.name: text }
        }
        Switch {
            anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter
            checked: ps.on || ps.locked
            enabled: !ps.locked
            Accessible.name: ps.label
            // Any change (a click, or an accessibility Toggle); writes only a real change.
            onCheckedChanged: if (!ps.locked && checked !== ps.on) p.setpref(ps.key, checked ? "true" : "false")
        }
    }

    component Choice: Item {
        id: choice
        property string label: ""
        property string key: ""
        property var options: []
        width: parent.width
        height: 48
        Text { anchors.verticalCenter: parent.verticalCenter; text: choice.label; color: Theme.ink; font.pixelSize: Theme.px(14) }
        Segmented {
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            name: choice.label
            options: choice.options
            current: choice.key === "update-check" ? ((root.prefs.update || {}).frequency || "daily")
                     : root.prefs[choice.key === "default-view" ? "defaultView" : choice.key === "row-size" ? "rowSize"
                                : choice.key === "color-scheme" ? "colorScheme"
                                : choice.key === "pivot-colours" ? "pivotColours" : "accent"] || ""
            onPicked: id => p.setpref(choice.key, id)
        }
    }

    // Takes the key press while recording.
    Item {
        id: recorder
        width: 1; height: 1
        Keys.onPressed: event => {
            if (root.recording === "") { event.accepted = false; return }
            event.accepted = true
            if (event.key === Qt.Key_Escape) { root.recording = ""; root.refocus(); return }
            const keys = root.sequence(event)
            if (keys === "") return
            // The Shelf's global key is a setting; the rest are app shortcuts.
            if (root.recording === "__shelf") p.setpref("shelf-shortcut", keys)
            else p.activate("win.shortcut-set", root.recording + "|" + keys)
            root.recording = ""
            root.refocus()
        }
    }
    // The pages, down the left side like a settings window: an icon and a
    // name each, never cut short; the highlight glides to the page picked.
    readonly property var sections: [
        { id: "general", label: p.t("General"), icon: "gauge" },
        { id: "appearance", label: p.t("Appearance"), icon: "palette" },
        { id: "shortcuts", label: p.t("Shortcuts"), icon: "terminal" },
        { id: "shelf", label: p.t("Shelf and Tray"), icon: "box" },
        { id: "search", label: p.t("Search and Index"), icon: "search" }]
        .concat(root.cloud.supported === false ? [] : [{ id: "cloud", label: p.t("Cloud"), icon: "cloud" }])
        .concat([{ id: "optional", label: p.t("Optional"), a11y: p.t("Optional Features"), icon: "star" },
                 { id: "extensions", label: p.t("Extensions"), icon: "package" },
                 { id: "news", label: p.t("What’s New"), icon: "tips" }])
    Rectangle {
        id: nav
        width: 196
        height: parent.height
        radius: 14
        color: Theme.sidebar
        ListView {
            id: tabs
            anchors.fill: parent
            anchors.margins: 8
            spacing: 2
            clip: true
            interactive: contentHeight > height
            boundsBehavior: Flickable.StopAtBounds
            Accessible.role: Accessible.Grouping
            Accessible.name: p.t("Preferences pages")
            model: root.sections
            currentIndex: Math.max(0, root.sections.findIndex(o => o.id === root.page))
            highlightFollowsCurrentItem: true
            highlightMoveDuration: Theme.motion ? 220 : 0
            highlightMoveVelocity: -1
            highlightResizeDuration: 0
            highlight: Rectangle { radius: 9; color: Theme.alpha(Theme.accent, 0.16) }
            delegate: Rectangle {
                id: entry
                required property var modelData
                required property int index
                readonly property bool current: root.page === modelData.id
                width: ListView.view.width
                height: 36
                radius: 9
                color: !current && entryHover.hovered ? Theme.hover : "transparent"
                Accessible.role: Accessible.Button
                Accessible.name: modelData.a11y || modelData.label
                Accessible.checked: current
                Accessible.onPressAction: root.page = modelData.id
                Icon {
                    x: 11
                    anchors.verticalCenter: parent.verticalCenter
                    name: entry.modelData.icon
                    size: 16
                    color: entry.current ? Theme.accentText : Theme.muted
                }
                Text {
                    x: 37
                    width: parent.width - x - 8
                    anchors.verticalCenter: parent.verticalCenter
                    text: entry.modelData.label
                    wrapMode: Text.WordWrap
                    maximumLineCount: 2
                    color: entry.current ? Theme.accentText : Theme.ink
                    font.pixelSize: Theme.px(13)
                    font.weight: entry.current ? Font.DemiBold : Font.Normal
                }
                HoverHandler { id: entryHover }
                TapHandler { onTapped: root.page = entry.modelData.id }
            }
        }
    }

    Flickable {
        id: pageScroll
        anchors.left: nav.right; anchors.leftMargin: 22
        width: parent.width - nav.width - 22
        height: parent.height
        contentHeight: pages.implicitHeight
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }
        Behavior on contentY { enabled: Theme.motion && !pageScroll.moving; NumberAnimation { duration: 200; easing.type: Easing.OutCubic } }

        // Keyboard focus that lands below or above what shows (Tab through a
        // long page, or a screen reader moving to a field) scrolls it into
        // view. Only items on the shown page, and only while visible: a
        // closing dialog's focus item is not touched (Qt 6.4, P11-T34).
        function reveal(item) {
            if (!root.visible || !item || !item.visible || contentHeight <= height)
                return
            let up = item
            while (up && up !== pages)
                up = up.parent
            if (!up)
                return
            const top = item.mapToItem(pages, 0, 0).y, bottom = top + item.height
            if (top < contentY)
                contentY = Math.max(0, top - 12)
            else if (bottom > contentY + height)
                contentY = Math.min(contentHeight - height, bottom - height + 12)
        }
        Connections {
            target: pageScroll.Window.window
            function onActiveFocusItemChanged() {
                pageScroll.reveal(pageScroll.Window.window.activeFocusItem)
            }
        }

        Item {
            id: pages
            width: parent.width
            implicitHeight: (general.visible ? general.implicitHeight : 0) + (appearance.visible ? appearance.implicitHeight : 0)
                            + (shortcuts.visible ? shortcuts.implicitHeight : 0) + (search.visible ? search.implicitHeight : 0)
                            + (shelfPage.visible ? shelfPage.implicitHeight : 0)
                            + (cloudPage.visible ? cloudPage.implicitHeight : 0)
                            + (newsPage.visible ? newsPage.implicitHeight : 0)
                            + (optionalPage.visible ? optionalPage.implicitHeight : 0)
                            + (extensionsPage.visible ? extensionsPage.implicitHeight : 0)

    // What's New: every version, newest first, as in the dialog after an update.
    Column {
        id: newsPage
        visible: root.page === "news"
        width: parent.width
        spacing: 22
        Repeater {
            model: root.releases
            delegate: Column {
                required property var modelData
                width: newsPage.width
                spacing: 8
                Row {
                    spacing: 10
                    Text {
                        id: versionTitle
                        text: "Steward " + modelData.version
                        color: Theme.ink; font.pixelSize: Theme.px(16); font.weight: Font.Bold
                        Accessible.role: Accessible.Heading
                        Accessible.name: text
                    }
                    Text {
                        anchors.baseline: versionTitle.baseline
                        text: new Date(modelData.date + "T12:00:00").toLocaleDateString(Qt.locale(), "d MMMM yyyy")
                        color: Theme.muted; font.pixelSize: Theme.px(12)
                    }
                }
                Text {
                    width: parent.width
                    visible: text !== ""
                    text: modelData.summary
                    wrapMode: Text.WordWrap
                    color: Theme.muted; font.pixelSize: Theme.px(13)
                }
                Repeater {
                    model: modelData.items
                    delegate: Row {
                        required property string modelData
                        spacing: 10
                        width: newsPage.width
                        Rectangle { width: 6; height: 6; radius: 3; color: Theme.accent; y: 7 }
                        Text {
                            width: parent.width - 16
                            wrapMode: Text.WordWrap
                            textFormat: Text.StyledText
                            text: parent.modelData
                            color: Theme.ink; font.pixelSize: Theme.px(13)
                            Accessible.role: Accessible.StaticText
                            Accessible.name: text.replace(/<[^>]*>/g, "")
                        }
                    }
                }
            }
        }
    }

    // Extensions (PX-T01): programs of their own that Steward can use once
    // they are installed and turned on here. Pivot is the first.
    Column {
        id: extensionsPage
        visible: root.page === "extensions"
        width: parent.width
        spacing: 12
        Column {
            width: parent.width
            spacing: 3
            Text { text: p.t("Extensions"); color: Theme.ink; font.pixelSize: Theme.px(17); font.weight: Font.DemiBold
                   Accessible.role: Accessible.Heading; Accessible.name: text }
            Text { width: parent.width; wrapMode: Text.WordWrap; color: Theme.muted; font.pixelSize: Theme.px(13)
                   text: p.t("Programs of their own that work inside Steward once they are installed and turned on. Steward shows nothing of one that is off.") }
        }
        OptionalCard {
            id: pivotCard
            // Built in (the pivot build feature), installed on its own, or
            // missing; only one Steward can use can be turned on.
            readonly property bool builtIn: root.prefs.pivot === true
            title: p.t("Pivot")
            icon: "convert"
            tint: Theme.feature("pivot")
            // Pivot installed on its own has the switch too: it turns Convert
            // with Pivot… in Steward's menus off and on (P14-T116). Pivot's own
            // settings (its window) show with it; Steward's colours and the
            // Shift drag inside Steward need Pivot inside (P14-T112).
            readonly property bool installedAlone: !builtIn && root.prefs.pivotInstalled === true
            switchable: builtIn || installedAlone
            checked: (builtIn || installedAlone) && root.prefs.pivotEnabled !== false
            showExtra: checked || installedAlone
            text: installedAlone
                  ? p.t("Converts and edits pictures, video, sound, documents and PDFs. Convert with Pivot… in the menus and the command palette opens Pivot’s wheel of formats where you clicked; the original stays.")
                  : p.t("Converts and edits pictures, video, sound, documents and PDFs. Convert… in the menus and the command palette opens a wheel of formats; the original stays, and Undo removes what was made.")
            readonly property var ext: root.prefs.extension || ({})
            status: builtIn ? p.t("Part of this Steward.")
                    : root.prefs.pivotInstalled === true
                      ? p.t("Installed. Steward uses the Pivot installed on this computer.")
                      : ext.installing ? p.t("Installing Pivot and the programs it converts with…")
                      : ext.failed ? p.t("Pivot was not installed. Try again, or install it from its release page.")
                      : p.t("Not installed.")
            busy: !!ext.installing
            onToggled: (on) => p.setpref("pivot-enabled", on ? "true" : "false")
            // Pivot's own setting, shared with Pivot's windows (PX-T06).
            Choice { label: p.t("Colours"); key: "pivot-colours"; visible: pivotCard.builtIn
                     options: [{ id: "host", label: p.t("Steward’s") }, { id: "own", label: p.t("Pivot’s own") }] }
            PrefSwitch { label: p.t("Open files from other apps in Pivot’s window"); key: "pivot-opens-window"
                         width: parent.width
                         note: p.t("Off, a file manager’s Convert with Pivot… opens the wheel on its own, where you clicked.")
                         on: root.prefs.pivotOpensWindow === true }
            PrefSwitch { label: p.t("Tap Shift while dragging to convert"); key: "pivot-drag-wheel"
                         width: parent.width; visible: pivotCard.builtIn
                         note: p.t("While you drag files in Steward, press and release Shift to open the wheel, then drop on a format.")
                         on: root.prefs.pivotDragWheel !== false }
        }
        // Missing (PX-T02): the .deb installs it from Pivot's own releases
        // after the administrator password; the others open its page.
        PillButton {
            visible: root.prefs.pivot !== true && root.prefs.pivotInstalled !== true
            enabled: !(root.prefs.extension || {}).installing
            primary: true
            text: (root.prefs.extension || {}).here ? p.t("Install Pivot") : p.t("Get Pivot")
            onClicked: p.activate("win.extension-install", "pivot")
        }
    }

    // Optional Features (P13-T01, ADR 0019): each is off until turned on here.
    Column {
        id: optionalPage
        visible: root.page === "optional"
        width: parent.width
        spacing: 12
        // A short welcome: what these are, in one line.
        Rectangle {
            width: parent.width
            height: hero.implicitHeight + 36
            radius: 18
            gradient: Gradient {
                orientation: Gradient.Horizontal
                GradientStop { position: 0; color: Theme.alpha(Theme.accent, 0.16) }
                GradientStop { position: 1; color: Theme.alpha(Theme.chart, 0.10) }
            }
            border.color: Theme.line
            Row {
                id: hero
                x: 18; y: 18
                width: parent.width - 36
                spacing: 14
                Rectangle {
                    width: 48; height: 48; radius: 24
                    color: Theme.accentFill
                    Icon { anchors.centerIn: parent; name: "star"; size: 22; color: Theme.accentInk }
                }
                Column {
                    width: parent.width - 62
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 3
                    Text { text: p.t("Optional Features"); color: Theme.ink; font.pixelSize: Theme.px(17); font.weight: Font.DemiBold
                           Accessible.role: Accessible.Heading; Accessible.name: text }
                    Text { width: parent.width; wrapMode: Text.WordWrap; color: Theme.muted; font.pixelSize: Theme.px(13)
                           text: p.t("These stay off until you turn them on. Each works on this computer only.") }
                }
            }
        }
        OptionalCard {
            title: p.t("Previous versions")
            icon: "history"
            tint: Theme.feature("versions")
            checked: !!root.prefs.versionsEnabled
            text: p.t("Properties gains a Versions tab with earlier copies from the snapshots your system keeps (ZFS, Snapper or Timeshift). Steward only reads them; it never makes or deletes snapshots.")
            onToggled: (on) => p.setpref("versions-enabled", on ? "true" : "false")
        }
        // Search by meaning (P13-T05): the line says what turning it on
        // downloads, then how far it got, with a bar.
        OptionalCard {
            title: p.t("Plain-language search")
            icon: "search"
            tint: Theme.accent
            checked: !!root.prefs.smartSearch
            text: p.t("Search reads phrases such as “pdf from last week bigger than 1 MB” as filters, in any of Steward’s languages. Nothing leaves this computer.")
            status: root.prefs.smartStatus || ""
            progress: root.prefs.smartProgress === undefined ? -1 : root.prefs.smartProgress
            busy: !!root.prefs.smartBusy
            onToggled: (on) => p.setpref("smart-search", on ? "true" : "false")
            // Filters only or a model, each with how it fits (P14-T39).
            SmartSearchOptions {
                width: parent.width
                smart: root.prefs.smart || ({})
                indexPaused: !!root.prefs.indexPaused
                leaveOut: root.prefs.smartSearchExclude || []
            }
        }
        OptionalCard {
            id: gateCard
            title: p.t("AI assistant gate")
            icon: "shield"
            tint: Theme.feature("gate")
            checked: !!root.prefs.agentsEnabled
            text: p.t("Assistants such as Claude reach your files through “steward mcp”. They see only the folders below; every change waits for your approval here, and deleting only ever means the Trash.")
            onToggled: (on) => p.setpref("agents-enabled", on ? "true" : "false")
        Column {
            id: gateFolders
            width: gateCard.width - 32
            spacing: 6
            Text { text: p.t("Shared folders"); color: Theme.ink; font.pixelSize: Theme.px(13); font.weight: Font.DemiBold }
            Text { visible: (root.prefs.agentFolders || []).length === 0; width: parent.width; wrapMode: Text.WordWrap
                   color: Theme.muted; font.pixelSize: Theme.px(12)
                   text: p.t("No folders yet: assistants see nothing until you add one.") }
            Repeater {
                model: root.prefs.agentFolders || []
                delegate: Rectangle {
                    id: shareRow
                    required property var modelData
                    width: gateFolders.width
                    height: 44
                    radius: 10
                    color: Theme.track
                    Text {
                        anchors.left: parent.left; anchors.leftMargin: 12
                        anchors.verticalCenter: parent.verticalCenter
                        width: parent.width - shareControls.width - 36
                        elide: Text.ElideMiddle
                        text: shareRow.modelData.display
                        color: Theme.ink; font.pixelSize: Theme.px(13)
                    }
                    Row {
                        id: shareControls
                        anchors.right: parent.right; anchors.rightMargin: 8
                        anchors.verticalCenter: parent.verticalCenter
                        spacing: 8
                        TickBox {
                            anchors.verticalCenter: parent.verticalCenter
                            checked: !!shareRow.modelData.mayChange
                            label: p.t("May change") + " " + shareRow.modelData.display
                            onToggled: p.activate("win.agent-folder-access",
                                                  (shareRow.modelData.mayChange ? "ro:" : "rw:") + shareRow.modelData.path)
                        }
                        Text { anchors.verticalCenter: parent.verticalCenter; text: p.t("May change")
                               color: Theme.ink; font.pixelSize: Theme.px(12) }
                        IconButton {
                            anchors.verticalCenter: parent.verticalCenter
                            width: 28; height: 28; iconSize: 12
                            icon: "close"
                            label: p.t("Stop sharing") + " " + shareRow.modelData.display
                            onClicked: p.activate("win.agent-folder-remove", shareRow.modelData.path)
                        }
                    }
                }
            }
            Row {
                spacing: 8
                PillButton { text: p.t("Add Folder…"); onClicked: agentFolderDialog.open() }
                PillButton { text: p.t("Activity"); onClicked: p.activate("win.assistant-activity", "") }
            }
            Text { width: parent.width; wrapMode: Text.WordWrap; color: Theme.muted; font.pixelSize: Theme.px(12)
                   text: p.t("To connect an assistant, add an MCP server with the command “steward mcp”.") }
            Text { width: parent.width; wrapMode: Text.WordWrap; color: Theme.muted; font.pixelSize: Theme.px(12)
                   text: p.t("What the gate cannot do: Steward cannot stop an assistant that has another way to your disk, such as its own file tools or a terminal. Turn those off in the assistant.") }
        }
        }
        FolderDialog {
            id: agentFolderDialog
            title: p.t("Share a folder with assistants")
            onAccepted: p.activate("win.agent-folder-add", decodeURIComponent(selectedFolder.toString().replace("file://", "")))
        }
    }

    CloudPrefs {
        id: cloudPage
        visible: root.page === "cloud"
        width: parent.width
        cloud: root.cloud
    }

    Column {
        id: general
        visible: root.page === "general"
        width: parent.width
        spacing: 2
        Choice { label: p.t("Default view"); key: "default-view"
                 options: [{ id: "grid", label: p.t("Grid") }, { id: "list", label: p.t("List") },
                           { id: "columns", label: p.t("Columns") }] }
        Item {
            width: parent.width; height: 48
            Text { anchors.verticalCenter: parent.verticalCenter; text: p.t("Show hidden files"); color: Theme.ink; font.pixelSize: Theme.px(14) }
            Switch {
                id: hidden
                anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter
                checked: !!root.prefs.showHidden
                Accessible.name: p.t("Show hidden files")
                // Any change (a click, or an accessibility Toggle, which on Qt 6.4 does
                // not emit toggled()); writes only when it differs from the setting.
                onCheckedChanged: if (checked !== !!root.prefs.showHidden) p.setpref("show-hidden", checked ? "true" : "false")
            }
        }

        // Use as the default file manager (P6-T07).
        Item {
            width: parent.width; height: 56
            Column {
                anchors.verticalCenter: parent.verticalCenter
                width: parent.width - 70
                Text { text: p.t("Use as default file manager"); color: Theme.ink; font.pixelSize: Theme.px(14) }
                Text { width: parent.width; wrapMode: Text.WordWrap; color: Theme.muted; font.pixelSize: Theme.px(12)
                       text: p.t("Folders open in Steward, and other apps' “Show in folder” comes here.") }
            }
            Switch {
                anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter
                checked: !!root.prefs.defaultFileManager
                Accessible.name: p.t("Use as default file manager")
                // Any change (a click, or an accessibility Toggle, which on Qt 6.4 does
                // not emit toggled()); writes only when it differs from the setting.
                onCheckedChanged: if (checked !== !!root.prefs.defaultFileManager) p.setpref("default-file-manager", checked ? "true" : "false")
            }
        }

        // Bookmarks (P7-T08): the app's only outbound request, disclosed here.
        Item {
            width: parent.width; height: 70
            Column {
                anchors.verticalCenter: parent.verticalCenter
                width: parent.width - 70
                Text { text: p.t("Fetch link titles and pictures"); color: Theme.ink; font.pixelSize: Theme.px(14) }
                Text { width: parent.width; wrapMode: Text.WordWrap; color: Theme.muted; font.pixelSize: Theme.px(12)
                       text: p.t("When you save a bookmark, Steward contacts that link’s site for its title and picture.") }
            }
            Switch {
                anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter
                checked: !!root.prefs.bookmarkFetch
                Accessible.name: p.t("Fetch link titles and pictures")
                onCheckedChanged: if (checked !== !!root.prefs.bookmarkFetch) p.setpref("bookmark-fetch", checked ? "true" : "false")
            }
        }

        // Open In (P7-T02): which terminal (F4) and editor (Shift+F4).
        OpenInChoice { role: "terminal"; label: p.t("Terminal (F4)") }
        OpenInChoice { role: "editor"; label: p.t("Editor (Shift+F4)") }

        // Which folder is Downloads (P4-T06).
        Item {
            width: parent.width; height: 48
            Text { anchors.verticalCenter: parent.verticalCenter; text: p.t("Downloads folder"); color: Theme.ink; font.pixelSize: Theme.px(14) }
            TextField {
                id: downloadsField
                anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter
                width: 230
                placeholderText: p.t("The system’s Downloads")
                text: root.prefs.downloadsFolder || ""
                Accessible.name: p.t("Downloads folder")
                color: Theme.ink
                background: Rectangle { radius: 9; color: Theme.pane; border.color: Theme.line }
                onAccepted: p.activate("win.set-downloads", text)
            }
        }

        // Check for Updates (P14-T05): how often, and now.
        Text {
            text: p.t("Updates"); color: Theme.ink; font.pixelSize: Theme.px(15); font.weight: Font.DemiBold
            topPadding: 18; bottomPadding: 4
            Accessible.role: Accessible.Heading; Accessible.name: text
        }
        Choice { label: p.t("Check for updates"); key: "update-check"
                 options: [{ id: "daily", label: p.t("Daily") }, { id: "weekly", label: p.t("Weekly") },
                           { id: "monthly", label: p.t("Monthly") }, { id: "never", label: p.t("Never") }] }
        // Install updates automatically (P14-T14, ADR 0024): turning it on is
        // the person's consent; on the .deb, Ubuntu asks for the password once.
        Item {
            id: autoRow
            readonly property var u: root.prefs.update || ({})
            visible: !!u.canInstall
            width: parent.width; height: visible ? 70 : 0
            Column {
                anchors.verticalCenter: parent.verticalCenter
                width: parent.width - 70
                Text { text: p.t("Install updates automatically"); color: Theme.ink; font.pixelSize: Theme.px(14) }
                Text {
                    width: parent.width; wrapMode: Text.WordWrap; color: Theme.muted; font.pixelSize: Theme.px(12)
                    text: autoRow.u.edition === "flatpak"
                        ? p.t("New versions download and are checked in the background; your software installer finishes them with one click.")
                        : autoRow.u.edition === "arch"
                        ? p.t("New versions download and are checked in the background; one click installs them, after your password.")
                        : p.t("New versions install in the background. Ubuntu asks for your password once, when you turn this on.")
                }
            }
            Switch {
                anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter
                checked: !!autoRow.u.auto || !!autoRow.u.autoPending
                enabled: !autoRow.u.autoPending
                Accessible.name: p.t("Install updates automatically")
                // A click or an accessibility Toggle asks; the setting answers
                // (the password question may say no), so the switch follows it.
                onCheckedChanged: if (checked !== (!!autoRow.u.auto || !!autoRow.u.autoPending)) {
                    p.activate("win.update-auto", checked ? "true" : "false")
                    checked = Qt.binding(() => !!autoRow.u.auto || !!autoRow.u.autoPending)
                }
            }
        }
        Item {
            readonly property var u: root.prefs.update || ({})
            width: parent.width; height: 56
            Column {
                anchors.verticalCenter: parent.verticalCenter
                width: parent.width - checkNow.width - 16
                Text { text: p.t("Steward %1 · %2").arg(parent.parent.u.current || "").arg(parent.parent.u.editionLabel || "")
                       color: Theme.ink; font.pixelSize: Theme.px(14) }
                Text { width: parent.width; wrapMode: Text.WordWrap; color: Theme.muted; font.pixelSize: Theme.px(12)
                       text: p.t("Steward asks its GitHub releases for a newer version made for this edition. Last checked: %1")
                             .arg(parent.parent.u.lastChecked || "") }
            }
            PillButton {
                id: checkNow
                anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter
                text: p.t("Check Now")
                onClicked: p.activate("win.update-check", "")
            }
        }

        // The sidebar (issue #4): keep it open or let it hide, and which
        // Favorites it shows. Hidden ones come back here.
        Text {
            text: p.t("Sidebar"); color: Theme.ink; font.pixelSize: Theme.px(15); font.weight: Font.DemiBold
            topPadding: 18; bottomPadding: 4
            Accessible.role: Accessible.Heading; Accessible.name: text
        }
        Item {
            width: parent.width; height: 56
            Column {
                anchors.verticalCenter: parent.verticalCenter
                width: parent.width - 70
                Text { text: p.t("Keep sidebar open"); color: Theme.ink; font.pixelSize: Theme.px(14) }
                Text { width: parent.width; wrapMode: Text.WordWrap; color: Theme.muted; font.pixelSize: Theme.px(12)
                       text: p.t("When off, the sidebar hides to a row of icons and slides out when you point at it.") }
            }
            Switch {
                anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter
                checked: root.prefs.sidebar !== false
                Accessible.name: p.t("Keep sidebar open")
                onCheckedChanged: if (checked !== (root.prefs.sidebar !== false)) p.setpref("sidebar-visible", checked ? "true" : "false")
            }
        }
        Repeater {
            model: root.prefs.sidebarItems || []
            delegate: Item {
                id: sidebarItem
                required property var modelData
                width: parent ? parent.width : 0; height: 40
                Icon { x: 2; anchors.verticalCenter: parent.verticalCenter; name: sidebarItem.modelData.icon; size: 18; color: Theme.accentText }
                Text { x: 32; anchors.verticalCenter: parent.verticalCenter; text: sidebarItem.modelData.label
                       color: Theme.ink; font.pixelSize: Theme.px(14) }
                Switch {
                    anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter
                    checked: !!sidebarItem.modelData.shown
                    Accessible.name: p.t("Show in sidebar: ") + sidebarItem.modelData.label
                    onCheckedChanged: if (checked !== !!sidebarItem.modelData.shown)
                        p.activate(checked ? "win.sidebar-show" : "win.sidebar-hide", sidebarItem.modelData.key)
                }
            }
        }
        // Features (P11-T53): turn off what you do not use; it leaves the
        // sidebar (and, for colour tags, the menus and the files).
        Item {
            width: parent.width; height: featuresTitle.implicitHeight + 22
            Column {
                anchors.bottom: parent.bottom; anchors.bottomMargin: 4
                width: parent.width
                spacing: 2
                Text { id: featuresTitle; text: p.t("Features"); color: Theme.ink; font.pixelSize: Theme.px(15); font.weight: Font.DemiBold
                       Accessible.role: Accessible.Heading; Accessible.name: text }
                Text { width: parent.width; wrapMode: Text.WordWrap; color: Theme.muted; font.pixelSize: Theme.px(12)
                       text: p.t("Turn off what you don’t use. It leaves the sidebar; nothing is deleted.") }
            }
        }
        Repeater {
            model: root.prefs.features || []
            delegate: Item {
                id: featureItem
                required property var modelData
                width: parent ? parent.width : 0; height: 52
                Icon { x: 2; anchors.verticalCenter: parent.verticalCenter; name: featureItem.modelData.icon; size: 18; color: Theme.accentText }
                Column {
                    x: 32
                    width: parent.width - 32 - 70
                    anchors.verticalCenter: parent.verticalCenter
                    Text { text: featureItem.modelData.label; color: Theme.ink; font.pixelSize: Theme.px(14) }
                    Text { width: parent.width; elide: Text.ElideRight; color: Theme.muted; font.pixelSize: Theme.px(12)
                           text: featureItem.modelData.note }
                }
                Switch {
                    anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter
                    checked: !!featureItem.modelData.shown
                    Accessible.name: p.t("Feature: ") + featureItem.modelData.label
                    // The switches are built again from the new settings, so
                    // the keyboard goes back to the card (Escape still closes).
                    onCheckedChanged: if (checked !== !!featureItem.modelData.shown) {
                        p.activate(checked ? "win.sidebar-show" : "win.sidebar-hide", featureItem.modelData.key)
                        Qt.callLater(root.refocus)
                    }
                }
            }
        }
        Item {
            width: parent.width; height: 48
            Text { anchors.verticalCenter: parent.verticalCenter; width: parent.width - restoreSidebar.width - 12
                   wrapMode: Text.WordWrap; color: Theme.muted; font.pixelSize: Theme.px(12)
                   text: p.t("Shows every item again, in the usual order.") }
            PillButton { id: restoreSidebar; anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter
                         text: p.t("Restore Sidebar"); onClicked: p.activate("win.sidebar-reset", "") }
        }
    }

    Column {
        id: appearance
        visible: root.page === "appearance"
        width: parent.width
        spacing: 2
        Choice { label: p.t("Style"); key: "color-scheme"
                 options: [{ id: "system", label: p.t("System") }, { id: "light", label: p.t("Light") }, { id: "dark", label: p.t("Dark") }] }
        // Colour: the system's accent, or one of Steward's own (each with a
        // light and a dark shade, so it suits all three styles).
        Item {
            width: parent.width; height: 52
            readonly property bool followsSystem: (root.prefs.colorScheme || "system") === "system"
            Text { anchors.verticalCenter: parent.verticalCenter; text: p.t("Colour"); color: Theme.ink; font.pixelSize: Theme.px(14) }
            // Style "System": the colour is Ubuntu's (Settings › Appearance).
            Row {
                visible: parent.followsSystem
                anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter
                spacing: 10
                Text { anchors.verticalCenter: parent.verticalCenter; color: Theme.muted; font.pixelSize: Theme.px(12)
                       text: p.t("Ubuntu’s accent colour, from Settings › Appearance")
                       Accessible.role: Accessible.StaticText; Accessible.name: text }
                Rectangle { width: 28; height: 28; radius: 14; color: Theme.systemAccentColor
                            anchors.verticalCenter: parent.verticalCenter }
            }
            // Light or Dark: one of the app's own colours (Aubergine matches the icon).
            Row {
                visible: !parent.followsSystem
                anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter
                spacing: 8
                Accessible.role: Accessible.Grouping
                Accessible.name: p.t("Colour")
                Repeater {
                    model: [
                        { id: "steward", label: p.t("Aubergine") },
                        { id: "blue", label: p.t("Blue") }, { id: "teal", label: p.t("Teal") },
                        { id: "green", label: p.t("Green") }, { id: "orange", label: p.t("Orange") },
                        { id: "rose", label: p.t("Rose") }, { id: "graphite", label: p.t("Graphite") }
                    ]
                    delegate: Rectangle {
                        id: swatch
                        required property var modelData
                        // Not shown as chosen while a featured colour is on.
                        readonly property bool chosen: !root.prefs.featured
                            && ((root.prefs.accent || "steward") === "system" ? "steward" : (root.prefs.accent || "steward")) === modelData.id
                        readonly property var set: Theme.accents[modelData.id]
                        // Picking one of these turns a featured colour off.
                        function choose() { p.setpref("featured-colour", ""); p.setpref("accent", modelData.id) }
                        width: 28; height: 28; radius: 14
                        color: set[Theme.dark ? 1 : 0]
                        border.color: chosen ? Theme.ink : "transparent"
                        border.width: 2
                        Accessible.role: Accessible.RadioButton
                        Accessible.name: modelData.label
                        Accessible.checked: chosen
                        Accessible.onPressAction: swatch.choose()
                        Rectangle {
                            visible: swatch.chosen
                            anchors.centerIn: parent; width: 22; height: 22; radius: 11
                            color: "transparent"; border.color: Theme.pane; border.width: 2
                        }
                        ToolTip.visible: tipHover.hovered
                        ToolTip.text: modelData.label
                        HoverHandler { id: tipHover; cursorShape: Qt.PointingHandCursor }
                        TapHandler { onTapped: swatch.choose() }
                    }
                }
            }
        }
        // Featured colour (P11-T10): Aqua Splash, the colour of the year 2027,
        // in a card of its own below the colours. On, it wins over the colour
        // above (and Ubuntu's accent); picking a colour above turns it off.
        // On, the card opens the six palettes; Surf & Turf is the default.
        Rectangle {
            id: featured
            readonly property bool on: root.prefs.featured === "aqua-splash"
            // Not "palette": that is every Item's own (Qt 6.4 warns, and a
            // change of it reaches Qt's colour handling).
            readonly property string paletteId: root.prefs.featuredPalette || "surf-turf"
            function toggle() { p.setpref("featured-colour", on ? "" : "aqua-splash") }
            width: parent.width
            height: featuredBody.implicitHeight + 24
            radius: 16
            color: on ? Theme.alpha(Theme.aquaSplash, Theme.dark ? 0.12 : 0.14) : Theme.sunken
            border.color: on ? Theme.accent : Theme.line
            border.width: on ? 2 : 1
            Behavior on height { enabled: Theme.motion; NumberAnimation { duration: 220; easing.type: Easing.OutCubic } }
            Accessible.role: Accessible.Grouping
            Accessible.name: p.t("Aqua Splash")
            Accessible.description: p.t("Colour of the Year 2027")
            Column {
                id: featuredBody
                x: 14; y: 12
                width: parent.width - 28
                spacing: 14
                Row {
                    id: featuredRow
                    width: parent.width
                    spacing: 14
                    // The swatch: Aqua Splash with the theme's deeper shade around it.
                    Rectangle {
                        width: 44; height: 44; radius: 22
                        anchors.verticalCenter: parent.verticalCenter
                        color: Theme.aquaSplash
                        border.color: Theme.palettes["surf-turf"].marks[0]; border.width: 3
                        Icon { anchors.centerIn: parent; visible: featured.on; name: "check"; size: 20
                               color: Theme.palettes["surf-turf"].marks[2] }
                    }
                    Column {
                        width: parent.width - 44 - 14 - featuredSwitch.width - 14
                        anchors.verticalCenter: parent.verticalCenter
                        spacing: 3
                        Row {
                            spacing: 8
                            Text { text: p.t("Aqua Splash"); color: Theme.ink; font.pixelSize: Theme.px(15); font.weight: Font.Bold }
                            // "New · Free": a feature for everyone, nothing to buy.
                            Rectangle {
                                anchors.verticalCenter: parent.verticalCenter
                                width: badge.implicitWidth + 14; height: 20; radius: 10
                                color: Theme.accentFill
                                Text { id: badge; anchors.centerIn: parent; text: p.t("New · Free")
                                       color: Theme.accentInk; font.pixelSize: Theme.px(11); font.weight: Font.DemiBold
                                       Accessible.role: Accessible.StaticText; Accessible.name: text }
                            }
                        }
                        Text { text: p.t("Colour of the Year 2027"); color: Theme.accentText; font.pixelSize: Theme.px(12); font.weight: Font.DemiBold
                               Accessible.role: Accessible.StaticText; Accessible.name: text }
                        Text { width: parent.width; wrapMode: Text.WordWrap; color: Theme.muted; font.pixelSize: Theme.px(12)
                               text: p.t("A calm blue-green for the whole window, in six palettes, light and dark.") }
                    }
                    Switch {
                        id: featuredSwitch
                        anchors.verticalCenter: parent.verticalCenter
                        checked: featured.on
                        Accessible.name: p.t("Use Aqua Splash")
                        onCheckedChanged: if (checked !== featured.on) featured.toggle()
                    }
                }

                // The palettes: only while Aqua Splash is on.
                Column {
                    visible: featured.on
                    width: parent.width
                    spacing: 8
                    Accessible.role: Accessible.List
                    Accessible.name: p.t("Aqua Splash palettes")
                    Text { text: p.t("Palette"); color: Theme.muted; font.pixelSize: Theme.px(12); font.weight: Font.DemiBold }
                    Repeater {
                        model: [
                            { id: "surf-turf", name: p.t("Surf & Turf"), note: p.t("Sand dunes and cool ocean water. Calm and easy on the eyes.") },
                            { id: "space", name: p.t("A Place in Space"), note: p.t("Night-sky blues with soft violets and mauves.") },
                            { id: "medley", name: p.t("A Treasured Medley"), note: p.t("Warm minerals: amber, mineral yellow and bronze.") },
                            { id: "destinations", name: p.t("Destinations"), note: p.t("Spice-market warmth with a deep sea-blue accent.") },
                            { id: "birds", name: p.t("Birds of a Feather"), note: p.t("Feather greys with peacock teal.") },
                            { id: "pool", name: p.t("Pool Party"), note: p.t("Bright and playful, with a deep blue accent.") }
                        ]
                        delegate: Rectangle {
                            id: choice
                            required property var modelData
                            required property int index
                            readonly property bool chosen: featured.paletteId === modelData.id
                            readonly property var colours: Theme.palettes[modelData.id].preview
                            function pick() { p.setpref("featured-palette", modelData.id) }
                            width: parent.width
                            height: 64
                            radius: 12
                            color: chosen ? Theme.alpha(Theme.accent, Theme.dark ? 0.16 : 0.10)
                                          : (choiceHover.hovered ? Theme.hover : Theme.card)
                            border.color: chosen ? Theme.accent : Theme.line
                            border.width: chosen ? 2 : 1
                            Behavior on color { ColorAnimation { duration: 120 } }
                            Accessible.role: Accessible.RadioButton
                            Accessible.name: modelData.name
                            Accessible.description: modelData.note
                            Accessible.checked: chosen
                            Accessible.onPressAction: choice.pick()
                            // The palette's colours as overlapping dots.
                            Row {
                                id: dots
                                x: 12; anchors.verticalCenter: parent.verticalCenter
                                spacing: -8
                                Repeater {
                                    model: choice.colours
                                    delegate: Rectangle {
                                        required property var modelData
                                        width: 26; height: 26; radius: 13
                                        color: modelData
                                        border.color: Theme.card; border.width: 2
                                    }
                                }
                            }
                            Column {
                                anchors.left: dots.right; anchors.leftMargin: 14
                                anchors.right: mark.left; anchors.rightMargin: 10
                                anchors.verticalCenter: parent.verticalCenter
                                spacing: 2
                                Row {
                                    spacing: 6
                                    Text { text: choice.modelData.name; color: Theme.ink; font.pixelSize: Theme.px(14)
                                           font.weight: choice.chosen ? Font.Bold : Font.DemiBold }
                                    Text { visible: choice.index === 0; text: p.t("Default")
                                           anchors.verticalCenter: parent.verticalCenter
                                           color: Theme.faint; font.pixelSize: Theme.px(11) }
                                }
                                Text { width: parent.width; elide: Text.ElideRight; text: choice.modelData.note
                                       color: Theme.muted; font.pixelSize: Theme.px(12) }
                            }
                            // Selected: a filled circle with a tick; otherwise an empty ring.
                            Rectangle {
                                id: mark
                                anchors.right: parent.right; anchors.rightMargin: 14
                                anchors.verticalCenter: parent.verticalCenter
                                width: 22; height: 22; radius: 11
                                color: choice.chosen ? Theme.accentFill : "transparent"
                                border.color: choice.chosen ? Theme.accentFill : Theme.faint
                                border.width: 2
                                Icon { anchors.centerIn: parent; visible: choice.chosen; name: "check"; size: 13; color: Theme.accentInk }
                            }
                            HoverHandler { id: choiceHover; cursorShape: Qt.PointingHandCursor }
                            TapHandler { onTapped: choice.pick() }
                        }
                    }
                }
            }
        }
        Choice { label: p.t("Card size"); key: "row-size"
                 options: [{ id: "small", label: p.t("Small") }, { id: "medium", label: p.t("Medium") }, { id: "large", label: p.t("Large") }] }
        PrefSwitch { label: p.t("Show sizes on folders"); key: "folder-sizes"
                     note: p.t("How much each folder holds, under its item count.")
                     on: root.prefs.folderSizes === true }
        PrefSwitch { label: p.t("Stronger contrast"); key: "ui-strict-contrast"
                     // Follows High Contrast in Settings, as Apple's apps follow
                     // Increase Contrast (UX_GUIDELINES T39).
                     note: root.prefs.systemContrast === true
                           ? p.t("On while High Contrast is on in Settings › Accessibility.")
                           : p.t("Draws secondary text and the edges of controls darker (lighter in Dark), to the strictest level for readability.")
                     locked: root.prefs.systemContrast === true
                     on: root.prefs.uiStrictContrast === true }
        PrefSwitch { label: p.t("Open kind folders in place"); key: "ui-expand-kinds"
                     note: p.t("With Group by Kind, a kind folder shows its files right below it, and the rest of the folder stays in view. Off: it shows only that kind.")
                     on: root.prefs.uiExpandKinds === true }

        // Layout (UX_GUIDELINES T48): each change from the UX pass can be
        // turned off to get the earlier look back. The section is folded
        // until its header is pressed: a disclosure chevron that points to
        // the end when closed and down when open, as the sidebar's
        // Locations and the Tips groups do.
        Item {
            id: layoutHead
            width: parent.width; height: 48
            activeFocusOnTab: true
            Accessible.role: Accessible.Button
            Accessible.name: p.t("Layout")
            Accessible.description: root.layoutOpen ? p.t("Expanded") : p.t("Collapsed")
            Accessible.focusable: true
            Accessible.onPressAction: root.layoutOpen = !root.layoutOpen
            Keys.onReturnPressed: root.layoutOpen = !root.layoutOpen
            Keys.onEnterPressed: root.layoutOpen = !root.layoutOpen
            Keys.onSpacePressed: root.layoutOpen = !root.layoutOpen
            Keys.onShortcutOverride: event => event.accepted = event.key === Qt.Key_Space
                || event.key === Qt.Key_Return || event.key === Qt.Key_Enter
            Rectangle {
                anchors.fill: parent; anchors.topMargin: Theme.space2
                radius: Theme.radiusMedium
                color: layoutHover.hovered ? Theme.hover : "transparent"
                Behavior on color { ColorAnimation { duration: 120 } }
            }
            FocusRing { gap: 0 }
            Icon {
                id: layoutChevron
                // Anchored, not placed by x, so it moves to the right in a
                // right-to-left language; Icon turns the chevron round there.
                anchors.left: parent.left; anchors.leftMargin: Theme.space2
                y: Theme.space2 + (parent.height - Theme.space2 - height) / 2
                name: "chevron"; size: 14; color: Theme.muted
                rotation: root.layoutOpen ? 90 : 0
                Behavior on rotation { enabled: Theme.motion; NumberAnimation { duration: 160; easing.type: Easing.OutCubic } }
            }
            Column {
                anchors.left: layoutChevron.right; anchors.leftMargin: Theme.space2
                anchors.right: parent.right; anchors.rightMargin: Theme.space2
                y: Theme.space2 + (parent.height - Theme.space2 - height) / 2
                Text { text: p.t("Layout"); color: Theme.ink; font.pixelSize: Theme.px(15); font.weight: Font.DemiBold }
                Text { width: parent.width; elide: Text.ElideRight; visible: !root.layoutOpen
                       color: Theme.muted; font.pixelSize: Theme.px(12)
                       text: p.t("Switch parts of the newer design back to the earlier look") }
            }
            HoverHandler { id: layoutHover; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: root.layoutOpen = !root.layoutOpen }
        }
        Item {
            width: parent.width
            height: root.layoutOpen ? layoutBody.implicitHeight : 0
            clip: true
            // Folded switches leave the Tab order and the accessibility tree.
            visible: height > 0
            Behavior on height { enabled: Theme.motion; NumberAnimation { duration: 200; easing.type: Easing.OutCubic } }
            Column {
                id: layoutBody
                width: parent.width
                PrefSwitch { label: p.t("Small windows open beside their button"); key: "ui-popovers"
                             note: p.t("Add Bookmark, New Collection and Folder Style open as a bubble next to the button. Off: in the middle of the window.")
                             on: root.prefs.uiPopovers !== false }
                PrefSwitch { label: p.t("Long names use two lines"); key: "ui-wrap-names"
                             note: p.t("Off: one line, shortened in the middle.")
                             on: root.prefs.uiWrapNames !== false }
                PrefSwitch { label: p.t("Quieter folder cards"); key: "ui-quiet-folders"
                             note: p.t("Empty folders say “Empty”, and the info button shows when you point at a folder.")
                             on: root.prefs.uiQuietFolders !== false }
                PrefSwitch { label: p.t("“Home” in the path"); key: "ui-home-in-path"
                             note: p.t("Inside your home folder the path starts at Home. Off: it starts at Computer.")
                             on: root.prefs.uiHomeInPath !== false }
                PrefSwitch { label: p.t("Short status bar"); key: "ui-short-status"
                             note: p.t("Shows what is selected and the free space; the item count is already above. Off: the count too.")
                             on: root.prefs.uiShortStatus !== false }
                PrefSwitch { label: p.t("Label the grouping buttons"); key: "ui-group-label"
                             note: p.t("Puts “Group” before None, Kind and Date in the toolbar.")
                             on: root.prefs.uiGroupLabel === true }
            }
        }
        Text {
            width: parent.width; wrapMode: Text.WordWrap; color: Theme.muted; font.pixelSize: Theme.px(13); topPadding: 10
            text: p.t("Animations follow the system: Settings › Accessibility › Seeing › Reduce Animation.")
        }
    }

    Column {
        id: shortcuts
        visible: root.page === "shortcuts"
        width: parent.width
        spacing: 2
        Item {
            width: parent.width; height: 44
            Text { anchors.verticalCenter: parent.verticalCenter; width: parent.width - reset.width - 12
                   wrapMode: Text.WordWrap; color: Theme.muted; font.pixelSize: Theme.px(12)
                   text: root.recording ? p.t("Press the new shortcut for “") + root.recordingName + p.t("”. Esc cancels.")
                                        : p.t("Choose Change, then press the keys you want.") }
            PillButton { id: reset; anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter
                         implicitHeight: 32; text: p.t("Restore Defaults")
                         onClicked: { root.recording = ""; p.activate("win.shortcuts-reset", "") } }
        }
        TextField {
            id: shortcutFilter
            width: parent.width
            placeholderText: p.t("Find a shortcut")
            Accessible.name: p.t("Find a shortcut")
            color: Theme.ink
            background: Rectangle { radius: 9; color: Theme.pane; border.color: shortcutFilter.activeFocus ? Theme.accent : Theme.controlEdge }
        }
        Item { width: 1; height: 6 }
        Item {
            width: parent.width
            height: list.implicitHeight
            Accessible.role: Accessible.List
            Accessible.name: p.t("Keyboard shortcuts")
            Column {
                id: list
                width: parent.width
                Repeater {
                    model: {
                        const q = shortcutFilter.text.trim().toLowerCase()
                        return q === "" ? root.accels
                            : root.accels.filter(a => a.description.toLowerCase().indexOf(q) >= 0
                                                 || a.keys.join(" ").toLowerCase().indexOf(q) >= 0)
                    }
                    delegate: Rectangle {
                        id: entry
                        required property var modelData
                        readonly property bool on: root.recording === modelData.id
                        width: shortcuts.width
                        height: 36
                        radius: 8
                        color: on ? Theme.alpha(Theme.accent, 0.12) : "transparent"
                        Accessible.role: Accessible.StaticText
                        Accessible.name: modelData.description + ": "
                                         + (modelData.keys.length ? modelData.keys.join(p.t(" or ")) : p.t("no shortcut"))
                        Text { x: 6; anchors.verticalCenter: parent.verticalCenter; text: entry.modelData.description
                               color: Theme.ink; font.pixelSize: Theme.px(13); width: parent.width - right.width - 18; elide: Text.ElideRight
                               font.weight: entry.modelData.custom ? Font.DemiBold : Font.Normal }
                        Row {
                            id: right
                            anchors.right: parent.right; anchors.rightMargin: 4
                            anchors.verticalCenter: parent.verticalCenter
                            spacing: 4
                            Text { visible: entry.on; text: p.t("Press keys…"); color: Theme.accentText; font.pixelSize: Theme.px(12)
                                   anchors.verticalCenter: parent.verticalCenter }
                            Text { visible: !entry.on && entry.modelData.keys.length === 0; text: p.t("None")
                                   color: Theme.faint; font.pixelSize: Theme.px(12); anchors.verticalCenter: parent.verticalCenter }
                            Repeater {
                                model: entry.on || entry.modelData.keys.length === 0 ? []
                                       : entry.modelData.keys[0].split(/\+(?!$)/).filter(k => k !== "")
                                delegate: Rectangle {
                                    required property string modelData
                                    anchors.verticalCenter: parent.verticalCenter
                                    width: Math.max(26, key.implicitWidth + 14); height: 24; radius: 6
                                    color: Theme.track; border.color: Theme.line
                                    Text { id: key; anchors.centerIn: parent; text: parent.modelData; color: Theme.ink; font.pixelSize: Theme.px(12) }
                                }
                            }
                            IconButton { width: 26; height: 26; iconSize: 13; flat: true; icon: "pencil"
                                         label: p.t("Change shortcut for ") + entry.modelData.description
                                         onClicked: { root.recording = entry.modelData.id; root.recordingName = entry.modelData.description
                                                      recorder.forceActiveFocus() } }
                            IconButton { width: 26; height: 26; iconSize: 13; flat: true; icon: "close"
                                         enabled: entry.modelData.keys.length > 0
                                         label: p.t("Clear shortcut for ") + entry.modelData.description
                                         onClicked: p.activate("win.shortcut-clear", entry.modelData.id) }
                        }
                    }
                }
            }
        }
    }

    // Shelf and tray (P8-T02, P8-T03).
    Column {
        id: shelfPage
        visible: root.page === "shelf"
        width: parent.width
        spacing: 2
        Item {
            width: parent.width; height: 70
            Column {
                anchors.verticalCenter: parent.verticalCenter
                width: parent.width - 70
                Text { text: p.t("Open the Shelf with a key"); color: Theme.ink; font.pixelSize: Theme.px(14) }
                Text { width: parent.width; wrapMode: Text.WordWrap; color: Theme.muted; font.pixelSize: Theme.px(12)
                       text: p.t("Works from any app. Steward adds it to GNOME’s keyboard shortcuts and removes it when you turn this off.") }
            }
            Switch {
                anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter
                checked: !!root.prefs.shelfShortcutEnabled
                Accessible.name: p.t("Open the Shelf with a key")
                onCheckedChanged: if (checked !== !!root.prefs.shelfShortcutEnabled) p.setpref("shelf-shortcut-enabled", checked ? "true" : "false")
            }
        }
        Item {
            width: parent.width; height: 44
            Text { anchors.verticalCenter: parent.verticalCenter; text: p.t("Key"); color: Theme.ink; font.pixelSize: Theme.px(14) }
            Row {
                anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter
                spacing: 4
                Text { visible: root.recording === "__shelf"; text: p.t("Press keys…"); color: Theme.accentText
                       font.pixelSize: Theme.px(12); anchors.verticalCenter: parent.verticalCenter }
                Repeater {
                    model: root.recording === "__shelf" ? [] : (root.prefs.shelfShortcut || "").split(/\+(?!$)/).filter(k => k !== "")
                    delegate: Rectangle {
                        required property string modelData
                        anchors.verticalCenter: parent.verticalCenter
                        width: Math.max(26, keyText.implicitWidth + 14); height: 24; radius: 6
                        color: Theme.track; border.color: Theme.line
                        Text { id: keyText; anchors.centerIn: parent; text: parent.modelData; color: Theme.ink; font.pixelSize: Theme.px(12) }
                    }
                }
                IconButton { width: 26; height: 26; iconSize: 13; flat: true; icon: "pencil"
                             label: p.t("Change the Shelf key")
                             onClicked: { root.recording = "__shelf"; root.recordingName = p.t("Shelf"); recorder.forceActiveFocus() } }
            }
        }
        PrefSwitch {
            label: p.t("Show an icon in the top bar")
            note: p.t("Click it to open the Shelf. With the icon on, closing the window keeps Steward running for the Shelf.")
            key: "tray-icon"; on: !!root.prefs.trayIcon
        }
        PrefSwitch {
            label: p.t("Open at login")
            note: p.t("Starts Steward in the background, without a window, so the Shelf and the icon are ready.")
            key: "open-at-login"; on: !!root.prefs.openAtLogin
        }
    }

    Column {
        id: search
        visible: root.page === "search"
        width: parent.width
        spacing: 2
        // Activities search (P8-T04): what GNOME's search may show from Steward.
        PrefSwitch { label: p.t("Workspaces in Activities search"); key: "search-provider-workspaces"
                     note: p.t("Type a workspace’s name in the Activities overview to open it.")
                     on: !!root.prefs.providerWorkspaces }
        PrefSwitch { label: p.t("Bookmark collections in Activities search"); key: "search-provider-collections"
                     note: p.t("Collections of saved links, by name.")
                     on: !!root.prefs.providerCollections }
        PrefSwitch { label: p.t("Links in Activities search"); key: "search-provider-links"
                     note: p.t("Saved links, by title, address or tag; they open in the browser.")
                     on: !!root.prefs.providerLinks }
        // Search and index (P3-T12).
        Text {
            width: parent.width
            wrapMode: Text.WordWrap
            color: Theme.muted; font.pixelSize: Theme.px(13)
            text: !root.prefs.indexRunning ? p.t("The index is not running.")
                  : root.prefs.indexPaused ? p.t("Indexing is paused.") : p.t("The index is up to date and following changes.")
            Accessible.role: Accessible.StaticText
            Accessible.name: text
        }
        Item {
            width: parent.width; height: 44
            Text { anchors.verticalCenter: parent.verticalCenter; text: p.t("Pause indexing"); color: Theme.ink; font.pixelSize: Theme.px(14) }
            Switch {
                anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter
                checked: !!root.prefs.indexPaused
                Accessible.name: p.t("Pause indexing")
                // Any change (a click, or an accessibility Toggle, which on Qt 6.4 does
                // not emit toggled()); writes only when it differs from the setting.
                onCheckedChanged: if (checked !== !!root.prefs.indexPaused) p.activate("win.index-paused", checked ? "true" : "false")
            }
        }
        Item {
            width: parent.width; height: 44
            Text { anchors.verticalCenter: parent.verticalCenter; text: p.t("Lighter on battery"); color: Theme.ink; font.pixelSize: Theme.px(14) }
            Switch {
                anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter
                checked: !!root.prefs.indexPauseOnBattery
                Accessible.name: p.t("Lighter on battery")
                // Any change (a click, or an accessibility Toggle, which on Qt 6.4 does
                // not emit toggled()); writes only when it differs from the setting.
                onCheckedChanged: if (checked !== !!root.prefs.indexPauseOnBattery) p.setpref("index-pause-on-battery", checked ? "true" : "false")
            }
        }
        Text {
            width: parent.width; wrapMode: Text.WordWrap; color: Theme.ink; font.pixelSize: Theme.px(13); topPadding: 6
            text: p.t("Indexed: ") + ((root.prefs.indexRoots || []).length ? root.prefs.indexRoots.join(", ") : (root.prefs.home || p.t("Home")))
                  + ". Removable drives and network shares are left out."
        }
        Text { text: p.t("Left out"); color: Theme.ink; font.pixelSize: Theme.px(14); topPadding: 8; visible: (root.prefs.indexExclude || []).length > 0 }
        Repeater {
            model: root.prefs.indexExclude || []
            delegate: Item {
                required property string modelData
                width: parent.width; height: 34
                Text { anchors.verticalCenter: parent.verticalCenter; text: parent.modelData; color: Theme.ink
                       font.pixelSize: Theme.px(13); elide: Text.ElideMiddle; width: parent.width - 40 }
                IconButton { anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter
                             width: 26; height: 26; iconSize: 12; flat: true; icon: "close"
                             label: p.t("Stop leaving out ") + parent.modelData
                             onClicked: p.activate("win.index-exclude", "-" + parent.modelData) }
            }
        }
        Row {
            width: parent.width
            spacing: 8
            topPadding: 6
            TextField {
                id: exclude
                width: parent.width - add.width - rebuild.width - 16
                placeholderText: p.t("A folder to leave out, e.g. ~/Videos/Raw")
                Accessible.name: p.t("Folder to leave out")
                color: Theme.ink
                background: Rectangle { radius: 9; color: Theme.pane; border.color: Theme.line }
                onAccepted: add.clicked()
            }
            PillButton { id: add; text: p.t("Leave Out")
                         onClicked: { if (exclude.text.trim() !== "") p.activate("win.index-exclude", "+" + exclude.text); exclude.text = "" } }
            PillButton { id: rebuild; text: p.t("Rebuild"); onClicked: p.activate("win.index-rebuild", "") }
        }
        }
        }
    }
}
