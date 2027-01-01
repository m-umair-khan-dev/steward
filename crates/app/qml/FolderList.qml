// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import QtQuick.Controls.Basic

// The list view (DESIGN.md §3.3): Name, Kind, Size, Modified columns with a
// section label when grouping.
//
// Columns (P11-T45): drag a divider in the heading to size them (kept in
// list-columns), or turn on Size Columns to Fit (list-fit, also a double
// click on a divider): Name takes the width of the longest name shown, Kind
// and Size the width of theirs, and Modified the rest.
Item {
    id: root
    property var items: []
    property var selection: ({})
    property string renaming: ""
    property int anchor: -1
    property bool fit: false
    property string columns: ""
    signal itemMenu(int pos)
    onAnchorChanged: if (anchor >= 0 && anchor < items.length) list.positionViewAtIndex(anchor, ListView.Contain)

    Accessible.role: Accessible.List
    Accessible.name: p.t("Folder contents")

    function modes(modifiers) {
        if (modifiers & Qt.ControlModifier) return 1
        if (modifiers & Qt.ShiftModifier) return 2
        return 0
    }

    // Where Kind, Size and Modified start, as fractions: dragged, or the default.
    readonly property var saved: {
        const parts = columns.split(",").map(Number)
        const ok = parts.length === 3 && parts.every(v => v > 0.1 && v < 0.95)
                   && parts[0] < parts[1] && parts[1] < parts[2]
        return ok ? parts : [0.50, 0.68, 0.80]
    }
    // While a divider is dragged: the starts it gives, else null.
    property var dragging: null
    // The widest name, kind and size shown (for fitting), measured when the
    // items change; at most the first 3000 rows are measured.
    property real nameNeed: 0
    property real kindNeed: 0
    property real sizeNeed: 0
    TextMetrics { id: metrics; font.pixelSize: Theme.px(13) }
    function widest(key) {
        let most = 0
        const n = Math.min(items.length, 3000)
        for (let i = 0; i < n; i++) {
            metrics.text = items[i][key] || ""
            most = Math.max(most, metrics.advanceWidth)
        }
        return most
    }
    function measure() {
        if (!fit || !visible)
            return
        nameNeed = widest("name") + (items.some(i => !!i.cloud) ? 22 : 0)
        kindNeed = widest("kindText")
        sizeNeed = widest("sizeText")
    }
    onItemsChanged: measure()
    onFitChanged: measure()
    onVisibleChanged: measure()
    // Made the first time the list is chosen (LazyPage, P14-T84).
    Component.onCompleted: measure()
    readonly property var fitted: {
        const kind = Math.max(width * 0.3, Math.min(54 + nameNeed + 24, width - 330))
        const size = kind + Math.max(90, Math.min(kindNeed + 24, 220))
        const date = size + Math.max(70, Math.min(sizeNeed + 24, 130))
        return [kind, size, Math.min(date, width - 140)]
    }
    readonly property var starts: dragging ? dragging
                                  : fit ? fitted
                                  : [width * saved[0], width * saved[1], width * saved[2]]
    readonly property real kindX: starts[0]
    // Right to left (T31) the columns run from the right: a cell placed at x
    // with width w inside a row of width total sits at total - x - w.
    readonly property bool rtl: LayoutMirroring.enabled
    function flip(x, w, total) { return root.rtl ? total - x - w : x }
    readonly property real sizeX: starts[1]
    readonly property real dateX: starts[2]

    Item {
        id: heading
        width: parent.width
        height: 34
        Repeater {
            model: [[p.t("Name"), 54], [p.t("Kind"), root.kindX], [p.t("Size"), root.sizeX], [p.t("Modified"), root.dateX]]
            delegate: Text {
                required property var modelData
                x: root.flip(modelData[1], implicitWidth, parent.width)
                anchors.verticalCenter: parent.verticalCenter
                text: modelData[0]
                color: Theme.faint
                font.pixelSize: Theme.px(12)
                font.weight: Font.DemiBold
                Accessible.role: Accessible.ColumnHeader
                Accessible.name: text
            }
        }
        // The dividers before Kind, Size and Modified.
        Repeater {
            model: [p.t("Resize the Name column"), p.t("Resize the Kind column"), p.t("Resize the Size column")]
            delegate: Item {
                id: divider
                required property string modelData
                required property int index
                x: root.flip(root.starts[index] - 16, width, parent.width)
                width: 12; height: parent.height
                Accessible.role: Accessible.Separator
                Accessible.name: modelData
                Rectangle {
                    anchors.centerIn: parent
                    width: 1; height: 16
                    color: drag.containsMouse || drag.pressed ? Theme.accent : Theme.line
                }
                MouseArea {
                    id: drag
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.SplitHCursor
                    preventStealing: true
                    onPressed: root.dragging = root.starts.slice()
                    onPositionChanged: mouse => {
                        if (!pressed || !root.dragging)
                            return
                        const at = mapToItem(root, mouse.x, 0).x + 16 - width / 2
                        const next = root.dragging.slice()
                        const low = divider.index === 0 ? 160 : next[divider.index - 1] + 70
                        const high = divider.index === 2 ? root.width - 120 : next[divider.index + 1] - 70
                        next[divider.index] = Math.max(low, Math.min(high, at))
                        root.dragging = next
                    }
                    onReleased: {
                        if (root.dragging) {
                            const w = Math.max(1, root.width)
                            p.activate("win.list-columns", root.dragging.map(v => (v / w).toFixed(4)).join(","))
                        }
                        root.dragging = null
                    }
                    onDoubleClicked: if (!root.fit) p.activate("win.list-fit", "")
                }
            }
        }
        Rectangle { anchors.bottom: parent.bottom; x: 22; width: parent.width - 44; height: 1; color: Theme.line }
    }

    ListView {
        id: list
        anchors.top: heading.bottom
        anchors.left: parent.left; anchors.right: parent.right; anchors.bottom: parent.bottom
        clip: true
        model: root.items
        boundsBehavior: Flickable.StopAtBounds
        ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }
        delegate: Item {
            id: slot
            required property var modelData
            required property int index
            // A new item in an open folder fades in (T25).
            NumberAnimation { id: fadeIn; target: slot; property: "opacity"; from: 0; to: 1; duration: 150 }
            Component.onCompleted: if (modelData.fresh && Theme.motion) fadeIn.start()
            readonly property bool opensSection: !!modelData.section
                && (index === 0 || root.items[index - 1].section !== modelData.section)
            width: list.width
            height: line.height + (opensSection ? 36 : 0)
            Text {
                visible: slot.opensSection
                anchors.left: parent.left; anchors.leftMargin: 24
                y: 12
                text: slot.modelData.section
                color: Theme.ink
                font.pixelSize: Theme.px(13); font.weight: Font.Bold
                Accessible.role: Accessible.Heading
                Accessible.name: text
            }
        Rectangle {
            id: line
            readonly property var modelData: slot.modelData
            readonly property int index: slot.index
            readonly property bool selected: !!root.selection[modelData.pos]
            x: 12
            y: slot.opensSection ? 36 : 0
            width: list.width - 24
            height: 36
            radius: 9
            color: selected ? Theme.alpha(Theme.accent, 0.22) : (hover.hovered ? Theme.hover : (index % 2 ? Theme.alpha(Theme.ink, 0.025) : "transparent"))
            Accessible.role: Accessible.ListItem
            Accessible.name: modelData.label || modelData.name
            Accessible.description: modelData.meta || ""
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
            Rectangle {
                anchors.left: parent.left; anchors.leftMargin: 12; anchors.verticalCenter: parent.verticalCenter
                width: 22; height: 22; radius: 6
                color: Theme.alpha(Theme.deep(line.modelData.kind), 0.16)
                Icon {
                    anchors.centerIn: parent; size: 14
                    name: line.modelData.dir ? "folder" : ({ images: "pictures", videos: "videos", audio: "music", pdfs: "pdf",
                          archives: "box", installers: "package", code: "code" })[line.modelData.kind] || "document"
                    color: Theme.deep(line.modelData.kind)
                }
            }
            CloudBadge { x: root.flip(root.kindX - 34, width, line.width); anchors.verticalCenter: parent.verticalCenter; state: line.modelData.cloud || "" }
            Text { id: nameText
                   x: root.flip(42, width, line.width); width: root.kindX - 54 - (line.modelData.cloud ? 22 : 0) - (rowTags.visible ? rowTags.width + 8 : 0)
                   anchors.verticalCenter: parent.verticalCenter; text: line.modelData.label || line.modelData.name
                   elide: Text.ElideMiddle; font.pixelSize: Theme.px(13); color: Theme.ink
                   visible: root.renaming !== line.modelData.uri }
            TagDots {
                id: rowTags
                // Just after the name: to its right, or right to left to its left.
                readonly property real shown: Math.min(nameText.implicitWidth, nameText.width)
                x: root.rtl ? nameText.x + nameText.width - shown - 8 - width : nameText.x + shown + 8
                anchors.verticalCenter: parent.verticalCenter
                tags: line.modelData.tags || []
                ring: line.color.a > 0.05 ? Theme.solid(line.color) : Theme.pane
            }
            Loader {
                active: root.renaming === line.modelData.uri
                x: root.flip(38, width, line.width); width: root.kindX - 46; height: 28
                anchors.verticalCenter: parent.verticalCenter
                sourceComponent: RenameField {
                    uri: line.modelData.uri; original: line.modelData.name; isFolder: line.modelData.dir
                    horizontalAlignment: TextInput.AlignLeft
                }
            }
            Text { x: root.flip(root.kindX - 12, width, line.width); width: root.sizeX - root.kindX - 8; anchors.verticalCenter: parent.verticalCenter
                   text: line.modelData.kindText; elide: Text.ElideRight; font.pixelSize: Theme.px(13)
                   color: Theme.muted }
            Text { x: root.flip(root.sizeX - 12, width, line.width); width: root.dateX - root.sizeX - 8; anchors.verticalCenter: parent.verticalCenter
                   text: line.modelData.sizeText; font.pixelSize: Theme.px(13); color: Theme.muted }
            Text { x: root.flip(root.dateX - 12, width, line.width); width: line.width - root.dateX; anchors.verticalCenter: parent.verticalCenter
                   text: line.modelData.modified; elide: Text.ElideRight; font.pixelSize: Theme.px(13)
                   color: Theme.muted }
        }
        }
    }
}
