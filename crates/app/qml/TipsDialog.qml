// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import QtQuick.Controls.Basic

// Tips (P11-T41), from the main menu: the features people miss, one at a
// time. A looping scene acts each one out (TipScene), then a few words, the
// steps, the keys, and Try It, which closes Tips and does it. The tips on
// the left go in order; Left and Right, or Previous and Next, move along.
// From the third open of the window Tips also opens by itself at start-up,
// with a box to stop that (P11-T42); opened from the menu it has none.
Sheet {
    id: root
    property var info: ({ tips: [], current: "", index: 0 })
    readonly property var tips: info.tips || []
    readonly property int index: info.index || 0
    readonly property var tip: tips[index] || ({ id: "", action: "", param: "" })
    readonly property var words: textOf(tip.id)
    title: p.t("Tips")
    cardWidth: 880
    cardHeight: 640

    function go(i) {
        if (i >= 0 && i < tips.length) p.activate("win.tips", tips[i].id)
    }
    function tryIt() {
        const action = tip.action, param = tip.param
        root.close()
        p.activate(action, param)
    }

    // The words for each tip. Keys are written as the Keyboard Shortcuts
    // window writes them.
    function textOf(id) {
        switch (id) {
        case "tabs": return {
            icon: "copy", eyebrow: p.t("Tabs"),
            title: p.t("Keep several folders open at once"),
            body: p.t("Each tab keeps its own folder, history and selection, so you can work in two places and pick up where you left off."),
            steps: [p.t("Press Ctrl+T to open this folder in a new tab."),
                    p.t("Right-click a folder and choose Open in New Tab."),
                    p.t("Press Ctrl+Tab to move between tabs, and Ctrl+W to close one."),
                    p.t("Right-click a tab to pin it, or to move it to a window of its own.")],
            keys: ["Ctrl+T", "Ctrl+Tab", "Ctrl+W"], tryLabel: p.t("Open a New Tab") }
        case "dual-pane": return {
            icon: "sidebar", eyebrow: p.t("Dual Pane"),
            title: p.t("Two folders, side by side"),
            body: p.t("Split the window to compare two folders, or to copy and move files between them without dragging."),
            steps: [p.t("Press F3 to split the window into two panes."),
                    p.t("Press Tab to switch to the other pane."),
                    p.t("Select files and press F5 to copy them across, or F6 to move them.")],
            keys: ["F3", "F5", "F6"], tryLabel: p.t("Split the Window") }
        case "find": return {
            icon: "search", eyebrow: p.t("Find Anything"),
            title: p.t("Find any file in seconds"),
            body: p.t("Type part of a name, or words from inside a document. Steward looks through your home folder as you type."),
            steps: [p.t("Press Ctrl+K from anywhere in Steward."),
                    p.t("Type part of a name, or a phrase from the file."),
                    p.t("Press Enter to open it, or Ctrl+Enter to show it in its folder.")],
            keys: ["Ctrl+K"], tryLabel: p.t("Find Something") }
        case "shelf": return {
            icon: "pin", eyebrow: p.t("Shelf"),
            title: p.t("Your folders, from any app"),
            body: p.t("The Shelf is a small window you can call up over any app. Drop files on a pinned folder to move them there, or into Holding to keep them for later without moving them."),
            steps: [p.t("Open the Shelf from the Steward icon in the top bar, or turn on its key in Preferences › Shelf and Tray."),
                    p.t("Drag files onto a pinned folder to move them, or press 1 to 9 to open one."),
                    p.t("Drop files into Holding to gather them, then drag them out where they belong.")],
            keys: ["Ctrl+Alt+Space"], tryLabel: p.t("Open the Shelf") }
        case "tidy": return {
            icon: "clean", eyebrow: p.t("Tidy"),
            title: p.t("Tidy a messy folder in one step"),
            body: p.t("Steward sorts loose files into folders by kind and shows you the plan before anything moves. Nothing is deleted, and Undo puts everything back."),
            steps: [p.t("Open a cluttered folder, such as Downloads."),
                    p.t("Press Ctrl+Shift+O."),
                    p.t("Check the plan, then choose Tidy.")],
            keys: ["Ctrl+Shift+O", "Ctrl+Z"], tryLabel: p.t("Tidy This Folder") }
        case "peek": return {
            icon: "eye", eyebrow: p.t("Peek"),
            title: p.t("Look inside without opening"),
            body: p.t("See a picture, PDF, video or text file at full size without starting another app."),
            steps: [p.t("Select a file."),
                    p.t("Press Space to peek at it. Left and Right move to the next file."),
                    p.t("Press Space or Escape to close it.")],
            keys: ["Space"], tryLabel: "" }
        case "undo": return {
            icon: "undo", eyebrow: p.t("Undo"),
            title: p.t("Changed your mind? Undo it"),
            body: p.t("Moving, renaming, trashing, compressing and changing permissions can all be undone, one step at a time."),
            steps: [p.t("Press Ctrl+Z to undo the last change."),
                    p.t("Press Ctrl+Shift+Z to redo it."),
                    p.t("The main menu says what Undo will put back.")],
            keys: ["Ctrl+Z", "Ctrl+Shift+Z"], tryLabel: "" }
        case "starred": return {
            icon: "star", eyebrow: p.t("Starred and Recent"),
            title: p.t("Keep your favourite files one click away"),
            body: p.t("Star the files and folders you keep coming back to. Recent lists what you opened lately, in any app."),
            steps: [p.t("Select an item and press Ctrl+D to star it."),
                    p.t("Open Starred or Recent with the buttons beside Favourites in the sidebar."),
                    p.t("Double-click an item to open it, or show it in its folder.")],
            keys: ["Ctrl+D"], tryLabel: p.t("Show Starred") }
        case "clean": return {
            icon: "gauge", eyebrow: p.t("Free Up Space"),
            title: p.t("See what is filling your disk"),
            body: p.t("Steward finds caches, old downloads and large files, says what is safe to clear, and removes nothing until you choose."),
            steps: [p.t("Press Ctrl+Shift+K, or choose Free Up Space in the sidebar."),
                    p.t("Look through the suggestions and tick what can go."),
                    p.t("Clear the ticked items.")],
            keys: ["Ctrl+Shift+K"], tryLabel: p.t("Free Up Space") }
        case "palette": return {
            icon: "search", eyebrow: p.t("Command Palette"),
            title: p.t("Every command, a few keys away"),
            body: p.t("No need to remember where a command lives. Type a few letters of what you want to do and Steward finds it, with its shortcut."),
            steps: [p.t("Press Ctrl+P."),
                    p.t("Type a few letters, such as “split” or “hidden”."),
                    p.t("Press Enter to run the command, or Up and Down to pick another.")],
            keys: ["Ctrl+P"], tryLabel: p.t("Find a Command") }
        case "columns": return {
            icon: "columns", eyebrow: p.t("Column View"),
            title: p.t("See where you are, column by column"),
            body: p.t("Each folder opens in a column beside the one it is in, so you can walk deep into folders and still see the way back."),
            steps: [p.t("Press Ctrl+3, or choose the middle view button."),
                    p.t("Select a folder to see what is in it in the next column."),
                    p.t("Press Right to go into it, and Left to come back.")],
            keys: ["Ctrl+3", "Ctrl+1"], tryLabel: p.t("Show Columns") }
        case "select": return {
            icon: "select-all", eyebrow: p.t("Select Matching"),
            title: p.t("Select every file like this one"),
            body: p.t("Pick out all the photos, every PDF or each report from a crowded folder by typing a pattern, then flip the selection to get the rest."),
            steps: [p.t("Press Ctrl+Shift+S."),
                    p.t("Type a pattern, such as *.jpg, or part of a name."),
                    p.t("Press Ctrl+Shift+I to select everything else instead.")],
            keys: ["Ctrl+Shift+S", "Ctrl+Shift+I"], tryLabel: p.t("Select Matching") }
        case "archives": return {
            icon: "box", eyebrow: p.t("Look Inside"),
            title: p.t("Open an archive like a folder"),
            body: p.t("See what is in a ZIP, 7z, RAR or tar file without unpacking it. Open just the file you need, or extract everything."),
            steps: [p.t("Right-click an archive and choose Look Inside."),
                    p.t("Double-click folders to go in, and a file to open a copy of it."),
                    p.t("Choose Extract All to unpack the whole archive beside it.")],
            keys: [], tryLabel: "" }
        case "tags": return {
            icon: "palette", eyebrow: p.t("Colour Tags"),
            title: p.t("Mark files with a colour"),
            body: p.t("Tag anything with one or more colours, then find it again from the sidebar, wherever it lives. Tags stay when you rename."),
            steps: [p.t("Right-click files or folders and click a colour."),
                    p.t("Click the colour again to take it off."),
                    p.t("Click a colour under Tags in the sidebar to see everything with it.")],
            keys: [], tryLabel: "" }
        // The optional features (P13): off until turned on, so Try It
        // opens Preferences on the Optional page.
        case "versions": return {
            icon: "history", eyebrow: p.t("Previous Versions"),
            title: p.t("Bring back an earlier copy"),
            body: p.t("If your computer keeps snapshots, Steward lists the earlier copies of a file. Restore one, and the current file goes to the Trash, so one Undo puts it back."),
            steps: [p.t("Turn on Previous versions in Preferences › Optional."),
                    p.t("Select a file and press Alt+Enter, then choose Versions."),
                    p.t("Open an earlier copy to look at it, or Restore it.")],
            keys: ["Alt+Enter"], tryLabel: p.t("Open Optional Features") }
        case "plain-search": return {
            icon: "search", eyebrow: p.t("Plain-Language Search"),
            title: p.t("Search the way you would ask"),
            body: p.t("Type what you remember, such as “pdf from last week bigger than 1 MB”. Steward turns the kind, date and size into filters, in any of its languages, on your computer only."),
            steps: [p.t("Turn on Plain-language search in Preferences › Optional."),
                    p.t("Press Ctrl+K and describe the file in your own words."),
                    p.t("Check “Understood as” under the search box to see the filters.")],
            keys: ["Ctrl+K"], tryLabel: p.t("Open Optional Features") }
        case "assistants": return {
            icon: "shield", eyebrow: p.t("AI Assistant Gate"),
            title: p.t("Let an AI assistant help, safely"),
            body: p.t("An assistant connected through steward mcp sees only the folders you share, never secret files, and changes nothing until you approve its plan."),
            steps: [p.t("Turn on the AI assistant gate in Preferences › Optional and add a folder."),
                    p.t("Point the assistant at the command steward mcp."),
                    p.t("Read each plan it proposes, then Approve or Decline.")],
            keys: [], tryLabel: p.t("Open Optional Features") }
        }
        return { icon: "tips", eyebrow: "", title: "", body: "", steps: [], keys: [], tryLabel: "" }
    }

    initialFocus: keys

    Item {
        id: keys
        width: parent.width
        height: root.cardHeight - 76
        focus: true
        Keys.onLeftPressed: root.go(root.index - 1)
        Keys.onRightPressed: root.go(root.index + 1)
        Keys.onUpPressed: root.go(root.index - 1)
        Keys.onDownPressed: root.go(root.index + 1)
        Keys.onReturnPressed: if (root.tip.action) root.tryIt()
        Keys.onEscapePressed: root.close()

        // --- the list of tips ------------------------------------------------
        // It scrolls once there are more tips than fit above the start-up
        // box (17 since P13-T10), and keeps the tip on screen in view.
        Flickable {
            id: listView
            width: list.width
            height: parent.height - (startRow.visible ? startRow.height + 16 : 0)
            contentHeight: list.height
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            interactive: contentHeight > height
            function reveal() {
                const top = root.index * 31, bottom = top + 30
                if (top < contentY) contentY = top
                else if (bottom > contentY + height) contentY = bottom - height
            }
            Connections { target: root; function onIndexChanged() { listView.reveal() } }
        Column {
            id: list
            width: 210
            spacing: 1
            Accessible.role: Accessible.List
            Accessible.name: p.t("All tips")
            Repeater {
                model: root.tips
                delegate: Rectangle {
                    id: row
                    required property var modelData
                    required property int index
                    readonly property bool current: index === root.index
                    readonly property var words: root.textOf(modelData.id)
                    width: list.width; height: 30; radius: 10
                    color: current ? Theme.alpha(Theme.accent, 0.14) : (rowHover.hovered ? Theme.hover : "transparent")
                    Behavior on color { ColorAnimation { duration: 120 } }
                    Accessible.role: Accessible.ListItem
                    Accessible.name: row.words.eyebrow
                    Accessible.selected: current
                    Accessible.onPressAction: root.go(index)
                    Rectangle {
                        x: 8; anchors.verticalCenter: parent.verticalCenter
                        width: 26; height: 26; radius: 8
                        color: row.current ? Theme.accentFill : Theme.sunken
                        Icon { anchors.centerIn: parent; name: row.words.icon; size: 14
                               color: row.current ? Theme.accentInk : Theme.muted }
                    }
                    Text {
                        x: 44; width: parent.width - 52
                        anchors.verticalCenter: parent.verticalCenter
                        text: row.words.eyebrow
                        elide: Text.ElideRight
                        color: row.current ? Theme.accentText : Theme.ink
                        font.pixelSize: 14
                        font.weight: row.current ? Font.DemiBold : Font.Normal
                    }
                    HoverHandler { id: rowHover }
                    TapHandler { onTapped: root.go(row.index) }
                }
            }
        }
        }

        // Only when Tips opened by itself at start-up (P11-T42), not from
        // the menu: the way to stop it.
        Row {
            id: startRow
            anchors.bottom: parent.bottom; anchors.bottomMargin: 8
            width: list.width
            spacing: 10
            visible: !!root.info.atStart
            function flip() { p.activate("win.tips-at-start", root.info.showAtStart ? "false" : "true") }
            TickBox {
                id: notAtStart
                anchors.verticalCenter: parent.verticalCenter
                checked: !root.info.showAtStart
                label: p.t("Don’t show Tips at start-up")
                onToggled: parent.flip()
            }
            Text {
                width: parent.width - notAtStart.width - 10
                anchors.verticalCenter: parent.verticalCenter
                wrapMode: Text.WordWrap
                text: notAtStart.label
                color: Theme.muted; font.pixelSize: 13
                TapHandler { onTapped: parent.parent.flip() }
            }
        }

        // --- the tip ------------------------------------------------------------
        Item {
            id: page
            x: list.width + 20
            width: parent.width - x
            height: parent.height

            // The scene, on a soft wash of the accent.
            Rectangle {
                id: hero
                width: parent.width; height: 268
                radius: 16
                clip: true
                border.color: Theme.line
                gradient: Gradient {
                    GradientStop { position: 0; color: Theme.alpha(Theme.accent, Theme.dark ? 0.26 : 0.16) }
                    GradientStop { position: 1; color: Theme.alpha(Theme.accent, Theme.dark ? 0.06 : 0.03) }
                }
                Accessible.role: Accessible.Animation
                Accessible.name: p.t("Animation: ") + root.words.title
                TipScene {
                    id: scene
                    anchors.fill: parent
                    anchors.margins: 8
                    tip: root.tip.id || "tabs"
                    visible: root.visible
                }
                // Moving pictures can be stopped (WCAG 2.2.2).
                IconButton {
                    visible: Theme.motion
                    anchors.right: parent.right; anchors.bottom: parent.bottom; anchors.margins: 10
                    width: 30; height: 30; iconSize: 13
                    icon: scene.playing ? "pause" : "play"
                    label: scene.playing ? p.t("Pause the animation") : p.t("Play the animation")
                    onClicked: scene.playing = !scene.playing
                }
            }

            Flickable {
                id: wordsView
                anchors.top: hero.bottom; anchors.topMargin: 18
                anchors.bottom: bar.top; anchors.bottomMargin: 10
                width: parent.width
                contentHeight: copy.implicitHeight
                clip: true
                boundsBehavior: Flickable.StopAtBounds
                Column {
                    id: copy
                    width: parent.width
                    spacing: 6
                    // Each tip's words fade in when it changes.
                    opacity: 1
                    Text {
                        text: root.words.eyebrow.toUpperCase()
                        color: Theme.accentText
                        font.pixelSize: 12; font.weight: Font.Bold; font.letterSpacing: 1.2
                    }
                    Text {
                        width: parent.width
                        wrapMode: Text.WordWrap
                        text: root.words.title
                        color: Theme.ink
                        font.pixelSize: 22; font.weight: Font.Bold
                        Accessible.role: Accessible.Heading
                        Accessible.name: text
                    }
                    Text {
                        width: parent.width
                        wrapMode: Text.WordWrap
                        text: root.words.body
                        color: Theme.muted
                        font.pixelSize: 14
                        lineHeight: 1.15
                        Accessible.role: Accessible.StaticText
                        Accessible.name: text
                    }
                    Item { width: 1; height: 4 }
                    Repeater {
                        model: root.words.steps
                        delegate: Row {
                            required property string modelData
                            required property int index
                            width: copy.width
                            spacing: 10
                            Rectangle {
                                width: 20; height: 20; radius: 10
                                color: Theme.alpha(Theme.accent, 0.16)
                                Text { anchors.centerIn: parent; text: index + 1; color: Theme.accentText
                                       font.pixelSize: 11; font.weight: Font.Bold }
                            }
                            Text {
                                width: parent.width - 30
                                anchors.verticalCenter: parent.verticalCenter
                                wrapMode: Text.WordWrap
                                text: parent.modelData
                                color: Theme.ink
                                font.pixelSize: 14
                                Accessible.role: Accessible.StaticText
                                Accessible.name: (parent.index + 1) + ". " + text
                            }
                        }
                    }
                }
            }

            // Keys, where we are, and the buttons.
            Item {
                id: bar
                anchors.bottom: parent.bottom
                width: parent.width; height: 40
                Row {
                    anchors.left: parent.left; anchors.verticalCenter: parent.verticalCenter
                    spacing: 8
                    Repeater {
                        model: root.words.keys
                        delegate: Row {
                            required property string modelData
                            spacing: 3
                            Accessible.role: Accessible.StaticText
                            Accessible.name: p.t("Shortcut: ") + modelData
                            Repeater {
                                model: parent.modelData.split(/\+(?!$)/)
                                delegate: Rectangle {
                                    required property string modelData
                                    width: Math.max(26, cap.implicitWidth + 14); height: 24; radius: 6
                                    color: Theme.track; border.color: Theme.line
                                    Text { id: cap; anchors.centerIn: parent; text: parent.modelData
                                           color: Theme.ink; font.pixelSize: 12 }
                                }
                            }
                        }
                    }
                }
                Row {
                    anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter
                    spacing: 8
                    Text {
                        anchors.verticalCenter: parent.verticalCenter
                        text: (root.index + 1) + " / " + root.tips.length
                        color: Theme.faint; font.pixelSize: 13
                        rightPadding: 4
                    }
                    IconButton {
                        width: 34; height: 34; iconSize: 15
                        icon: "back"; label: p.t("Previous tip")
                        enabled: root.index > 0
                        onClicked: root.go(root.index - 1)
                    }
                    IconButton {
                        width: 34; height: 34; iconSize: 15
                        icon: "forward"; label: p.t("Next tip")
                        enabled: root.index < root.tips.length - 1
                        onClicked: root.go(root.index + 1)
                    }
                    PillButton {
                        visible: root.words.tryLabel !== "" && root.tip.action !== ""
                        primary: true
                        text: root.words.tryLabel
                        onClicked: root.tryIt()
                    }
                }
            }
        }
    }
}
