// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import QtQuick.Controls.Basic

// Column view (P11-T50), as in Finder. Left to right: the folders above
// this one (the way down marked), this folder (the column you work in:
// selection, the item menu, renaming, the keys), and what the one selected
// folder holds. A click in another column selects that item in its folder;
// a double click opens it. Left goes up a column, Right into the folder.
Item {
    id: root
    property var columns: ({ before: [], title: "", peek: null })
    property var items: []
    property var selection: ({})
    property string renaming: ""
    property int anchor: -1
    signal itemMenu(int pos)

    readonly property int columnWidth: 250
    readonly property var before: columns.before || []
    readonly property var peek: columns.peek || null

    function modes(modifiers) {
        if (modifiers & Qt.ControlModifier) return 1
        if (modifiers & Qt.ShiftModifier) return 2
        return 0
    }
    function symbolFor(item) {
        return item.dir ? "folder" : ({ images: "pictures", videos: "videos", audio: "music", pdfs: "pdf",
                                        archives: "box", installers: "package", code: "code" })[item.kind] || "document"
    }

    Accessible.role: Accessible.Grouping
    Accessible.name: p.t("Columns")

    Flickable {
        id: strip
        anchors.fill: parent
        contentWidth: row.width
        contentHeight: height
        flickableDirection: Flickable.HorizontalFlick
        boundsBehavior: Flickable.StopAtBounds
        clip: true
        ScrollBar.horizontal: ScrollBar { policy: ScrollBar.AsNeeded }
        // The column you work in, and the one after it, stay in view.
        function showEnd() {
            contentX = Math.max(0, contentWidth - width)
        }
        onContentWidthChanged: Qt.callLater(showEnd)
        onWidthChanged: Qt.callLater(showEnd)

        Row {
            id: row
            height: strip.height

            // The folders above: read-only lists, the way down marked.
            Repeater {
                model: root.before
                delegate: Rectangle {
                    id: above
                    required property var modelData
                    width: root.columnWidth
                    height: row.height
                    color: Theme.alpha(Theme.ink, 0.02)
                    SideColumn { anchors.fill: parent; column: above.modelData }
                    Rectangle { anchors.right: parent.right; width: 1; height: parent.height; color: Theme.line }
                }
            }

            // This folder.
            Rectangle {
                width: root.columnWidth
                height: row.height
                color: "transparent"
                ListView {
                    id: list
                    anchors.fill: parent
                    anchors.topMargin: 6
                    clip: true
                    spacing: 1
                    model: root.items
                    boundsBehavior: Flickable.StopAtBounds
                    Accessible.role: Accessible.List
                    Accessible.name: root.columns.title || p.t("Folder contents")
                    ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }
                    delegate: Rectangle {
                        id: line
                        required property var modelData
                        readonly property bool selected: !!root.selection[modelData.pos]
                        x: 6
                        width: list.width - 12
                        height: 30
                        radius: 7
                        color: selected ? Theme.alpha(Theme.accent, 0.24) : (hover.hovered ? Theme.hover : "transparent")
                        Accessible.role: Accessible.ListItem
                        Accessible.name: modelData.name
                        Accessible.selectable: true
                        Accessible.selected: selected
                        Accessible.onPressAction: p.open(modelData.pos)
                        HoverHandler { id: hover }
                        // Dragging a row carries it (and the rest of the selection) to a
                        // folder, the sidebar or another app, as the cards do (P14-T18).
                        DragSource {
                            uri: line.modelData.uri
                            onClicked: mouse => {
                                if (mouse.button === Qt.RightButton) root.itemMenu(line.modelData.pos)
                                else p.pick(line.modelData.pos, root.modes(mouse.modifiers))
                            }
                            onDoubleClicked: mouse => { if (mouse.button === Qt.LeftButton) p.open(line.modelData.pos) }
                        }
                        // A folder's row takes drops (Ctrl copies).
                        FolderDrop {
                            id: rowDrop
                            anchors.fill: parent
                            enabled: !!line.modelData.dir
                            target: line.modelData.uri
                        }
                        Rectangle {
                            anchors.fill: parent; radius: parent.radius; color: "transparent"
                            border.color: Theme.accent; border.width: 2; visible: rowDrop.containsDrag
                        }
                        Icon {
                            id: lineIcon
                            x: 8; anchors.verticalCenter: parent.verticalCenter
                            size: 16
                            name: root.symbolFor(line.modelData)
                            color: Theme.deep(line.modelData.kind)
                        }
                        Text {
                            id: lineName
                            x: 32
                            width: parent.width - 32 - 10 - (lineTags.visible ? lineTags.width + 6 : 0) - (line.modelData.dir ? 16 : 0)
                            anchors.verticalCenter: parent.verticalCenter
                            text: line.modelData.name
                            elide: Text.ElideMiddle
                            font.pixelSize: Theme.px(13)
                            color: Theme.ink
                            visible: root.renaming !== line.modelData.uri
                        }
                        Loader {
                            active: root.renaming === line.modelData.uri
                            x: 28; width: parent.width - 34; height: 26
                            anchors.verticalCenter: parent.verticalCenter
                            sourceComponent: RenameField {
                                uri: line.modelData.uri; original: line.modelData.name; isFolder: line.modelData.dir
                                horizontalAlignment: TextInput.AlignLeft
                            }
                        }
                        TagDots {
                            id: lineTags
                            x: lineName.x + Math.min(lineName.implicitWidth, lineName.width) + 6
                            anchors.verticalCenter: parent.verticalCenter
                            tags: line.modelData.tags || []
                            ring: line.selected ? Theme.solid(line.color) : Theme.pane
                        }
                        Icon {
                            visible: line.modelData.dir
                            anchors.right: parent.right; anchors.rightMargin: 8
                            anchors.verticalCenter: parent.verticalCenter
                            name: "chevron"; size: 11
                            color: Theme.muted
                        }
                    }
                }
                Connections {
                    target: root
                    function onAnchorChanged() {
                        if (root.anchor >= 0 && root.anchor < root.items.length)
                            list.positionViewAtIndex(root.anchor, ListView.Contain)
                    }
                }
                Rectangle { anchors.right: parent.right; width: 1; height: parent.height; color: Theme.line }
            }

            // What the one selected folder holds.
            Rectangle {
                visible: !!root.peek
                width: visible ? root.columnWidth : 0
                height: row.height
                color: "transparent"
                SideColumn { anchors.fill: parent; column: root.peek || ({ items: [] }); peek: true }
            }
        }
    }

    // A read-only column: a folder above, or the selected folder's contents.
    component SideColumn: Item {
        id: side
        property var column: ({ items: [] })
        property bool peek: false
        Accessible.role: Accessible.List
        Accessible.name: (peek ? p.t("Inside ") : "") + (column.title || "")
        ListView {
            id: sideList
            anchors.fill: parent
            anchors.topMargin: 6
            clip: true
            spacing: 1
            boundsBehavior: Flickable.StopAtBounds
            model: side.column.items || []
            ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }
            // The marked item (the way down) stays in view.
            function positionOn() {
                const at = (side.column.items || []).findIndex(i => i.on)
                if (at >= 0) positionViewAtIndex(at, ListView.Center)
            }
            onModelChanged: Qt.callLater(positionOn)
            delegate: Rectangle {
                id: sideLine
                required property var modelData
                x: 6
                width: sideList.width - 12
                height: 30
                radius: 7
                color: modelData.on ? Theme.alpha(Theme.accent, 0.12) : (sideHover.hovered ? Theme.hover : "transparent")
                Accessible.role: Accessible.ListItem
                Accessible.name: modelData.name
                Accessible.selected: !!modelData.on
                Accessible.onPressAction: p.activate("win.column-pick", sideLine.modelData.path)
                HoverHandler { id: sideHover }
                TapHandler {
                    onTapped: p.activate("win.column-pick", sideLine.modelData.path)
                    onDoubleTapped: p.activate("win.column-open", sideLine.modelData.path)
                }
                Icon {
                    x: 8; anchors.verticalCenter: parent.verticalCenter
                    size: 16
                    name: sideLine.modelData.dir ? "folder" : "document"
                    color: sideLine.modelData.dir ? Theme.deep("folders") : Theme.muted
                }
                Text {
                    x: 32
                    width: parent.width - 32 - 10 - (sideLine.modelData.dir ? 16 : 0)
                    anchors.verticalCenter: parent.verticalCenter
                    text: sideLine.modelData.name
                    elide: Text.ElideMiddle
                    font.pixelSize: Theme.px(13)
                    font.weight: sideLine.modelData.on ? Font.DemiBold : Font.Normal
                    color: Theme.ink
                }
                Icon {
                    visible: sideLine.modelData.dir
                    anchors.right: parent.right; anchors.rightMargin: 8
                    anchors.verticalCenter: parent.verticalCenter
                    name: "chevron"; size: 11
                    color: Theme.muted
                }
            }
        }
    }
}
