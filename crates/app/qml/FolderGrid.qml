// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import QtQuick.Controls.Basic

// The grid (DESIGN.md §3.3, §3.5): section headers, rows of glass folders and
// file cards, and kind folders when grouping by kind. Rows are built only near
// the screen. Switching to "Kind" flies the visible file cards into their
// kind folders, which spring in; opening a folder that is already grouped by
// kind shows it at once (P11-T34).
Item {
    id: root
    property var rows: []
    property var selection: ({})
    property var thumbs: ({})
    property var counts: ({})
    property var metrics: ({ folder: 168, file: 240, gap: 18 })
    property string groupBy: "none"
    /// The folder shown (its URI): grouping animates only within one folder.
    property string location: ""
    property string renaming: ""
    property int anchor: -1
    property bool previewShown: false
    signal itemMenu(int pos)

    // Keep the item the keyboard is on (and one being renamed) on screen.
    function reveal(pos) {
        if (pos < 0) return
        const index = shown.findIndex(r => r.t === "c" && r.items.some(i => i.pos === pos))
        if (index >= 0) list.positionViewAtIndex(index, ListView.Contain)
    }
    onAnchorChanged: reveal(anchor)
    onRenamingChanged: reveal(anchor)

    readonly property int margin: 22
    readonly property int gap: metrics.gap || 18
    property var shown: []
    // Rows fade in and out, and the rows below glide, only for a change
    // inside the folder on screen (a kind opening in place, files arriving),
    // never for a new folder or grouping, and not with animations off.
    property bool rowMotion: false
    // The kind open in place, and whether it has just opened: its files
    // then come in one after another (a short cascade), with animations on.
    property string openKind: ""
    property bool opening: false
    property int cascaded: 0
    Timer { id: openingOff; interval: 700; onTriggered: root.opening = false }
    property string shownGroup: "none"
    property string shownLocation: ""
    property bool springKinds: false
    property var liveCards: ({})
    property var liveKinds: ({})
    property int inFlight: 0
    // Cards in flight and kind folders springing in, for the tests.
    readonly property int moving: inFlight + (springKinds ? 1 : 0)
    onMovingChanged: p.flying(moving)

    Accessible.role: Accessible.List
    Accessible.name: p.t("Folder contents")

    function modes(modifiers) {
        if (modifiers & Qt.ControlModifier) return 1
        if (modifiers & Qt.ShiftModifier) return 2
        return 0
    }

    onRowsChanged: {
        let ghosts = []
        // Only the switch to Kind in the folder on screen animates, once its
        // rows are there (the presenter sends the folder before its rows).
        const switched = Theme.motion && groupBy === "kind" && shownGroup !== "kind"
                         && location === shownLocation && rows.length > 0
        if (switched)
            ghosts = captureGhosts()
        springKinds = switched
        // A new folder or grouping starts afresh at the top; anything else
        // (a kind opening in place, files arriving) changes only the rows
        // that differ, so the view stays where it is.
        const fresh = location !== shownLocation || groupBy !== shownGroup || switched
        rowMotion = !fresh && Theme.motion
        const kindRow = rows.find(r => r.t === "k" && r.kinds.some(k => k.expanded === true))
        const nowOpen = kindRow ? kindRow.kinds.find(k => k.expanded === true).kind : ""
        opening = rowMotion && nowOpen !== "" && nowOpen !== openKind
        openKind = nowOpen
        if (opening) {
            cascaded = 0
            openingOff.restart()
        }
        shownGroup = groupBy
        shownLocation = location
        syncRows(rows, fresh)
        shown = rows
        if (fresh)
            list.positionViewAtBeginning()
        Qt.callLater(reveal, anchor)
        if (ghosts.length)
            Qt.callLater(launchGhosts, ghosts)
        if (springKinds)
            springOff.restart()
    }
    onWidthChanged: p.resize(width - 2 * margin)
    Timer { id: springOff; interval: 1400; onTriggered: root.springKinds = false }

    function syncRows(next, fresh) {
        // The list holds each row as its JSON text, so a change touches only
        // the rows that differ; the old texts are read back from the list
        // rather than kept twice.
        const keys = next.map(r => JSON.stringify(r))
        const count = fresh ? 0 : rowModel.count
        const old = i => rowModel.get(i).json
        if (fresh) {
            rowModel.clear()
            for (let i = 0; i < keys.length; i++) rowModel.append({ json: keys[i] })
        } else {
            // Keep the rows that are the same at the start and the end;
            // change, take out or put in only what lies between.
            let a = 0
            while (a < count && a < keys.length && old(a) === keys[a]) a++
            let b = 0
            while (b < count - a && b < keys.length - a
                   && old(count - 1 - b) === keys[keys.length - 1 - b]) b++
            const was = count - a - b, now = keys.length - a - b
            const both = Math.min(was, now)
            for (let i = 0; i < both; i++) {
                const at = a + i
                // A row keeps its delegate only while it stays the same
                // kind of row. A header that becomes a row of cards gets a
                // new one: set() would run the header's bindings once on the
                // cards' data before the Loader swaps, and log a QML error.
                if (JSON.parse(old(at)).t === next[at].t) {
                    rowModel.set(at, { json: keys[at] })
                } else {
                    rowModel.remove(at)
                    rowModel.insert(at, { json: keys[at] })
                }
            }
            if (was > both) rowModel.remove(a + both, was - both)
            for (let i = both; i < now; i++) rowModel.insert(a + i, { json: keys[a + i] })
        }
    }

    ListModel { id: rowModel }

    function captureGhosts() {
        const out = []
        for (const key in liveCards) {
            const card = liveCards[key]
            if (!card || card.isFolder) continue
            const at = card.mapToItem(root, 0, 0)
            if (at.y + card.height < 0 || at.y > root.height) continue
            out.push({ name: card.name, meta: card.meta, badge: card.badge, kind: card.kind, symbol: card.symbol,
                       thumb: card.thumb, x: at.x, y: at.y, w: card.width })
            if (out.length >= 60) break
        }
        out.sort((a, b) => a.y - b.y || a.x - b.x)
        return out
    }

    function launchGhosts(ghosts) {
        list.forceLayout()
        ghosts.forEach((g, i) => {
            const target = liveKinds[g.kind]
            let tx = g.x, ty = root.height
            if (target) {
                const at = target.mapToItem(root, target.width / 2, target.width * 0.4)
                tx = at.x - g.w / 2
                ty = at.y - g.w * 0.4
            }
            ghost.createObject(root, { ghost: g, x: g.x, y: g.y, width: g.w, tx: tx, ty: ty, delay: Math.min(i * 22, 420) })
        })
    }

    Component {
        id: ghost
        FileCard {
            id: flyer
            property var ghost
            property real tx
            property real ty
            property int delay
            z: 10
            name: ghost.name; meta: ghost.meta; badge: ghost.badge; kind: ghost.kind
            symbol: ghost.symbol; thumb: ghost.thumb
            Accessible.ignored: true
            enabled: false
            Component.onCompleted: root.inFlight += 1
            Component.onDestruction: root.inFlight -= 1
            SequentialAnimation {
                running: true
                PauseAnimation { duration: flyer.delay }
                ParallelAnimation {
                    NumberAnimation { target: flyer; property: "x"; to: flyer.tx; duration: 560; easing.type: Easing.InOutCubic }
                    NumberAnimation { target: flyer; property: "y"; to: flyer.ty; duration: 560; easing.type: Easing.InOutCubic }
                    NumberAnimation { target: flyer; property: "scale"; to: 0.18; duration: 560; easing.type: Easing.InOutCubic }
                    SequentialAnimation {
                        PauseAnimation { duration: 380 }
                        NumberAnimation { target: flyer; property: "opacity"; to: 0; duration: 180 }
                    }
                }
                ScriptAction { script: flyer.destroy() }
            }
        }
    }

    ListView {
        id: list
        anchors.fill: parent
        clip: true
        model: rowModel
        cacheBuffer: 400
        boundsBehavior: Flickable.StopAtBounds
        topMargin: 4
        bottomMargin: 24
        ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }

        add: Transition {
            enabled: root.rowMotion
            NumberAnimation { property: "opacity"; from: 0; to: 1; duration: 180; easing.type: Easing.OutCubic }
        }
        remove: Transition {
            enabled: root.rowMotion
            NumberAnimation { property: "opacity"; to: 0; duration: 120; easing.type: Easing.InCubic }
        }
        displaced: Transition {
            enabled: root.rowMotion
            NumberAnimation { property: "y"; duration: 200; easing.type: Easing.OutCubic }
            // A row caught mid-fade by the next change still ends fully shown.
            NumberAnimation { property: "opacity"; to: 1; duration: 120 }
        }

        delegate: Item {
            id: row
            required property string json
            required property int index
            readonly property var modelData: JSON.parse(json)
            width: list.width
            height: modelData.t === "h" ? 46 : (loader.item ? loader.item.height + root.gap : 0)
            Component.onCompleted: p.rowbound(1)
            Component.onDestruction: p.rowbound(-1)

            Loader {
                id: loader
                x: root.margin
                width: parent.width - 2 * root.margin
                sourceComponent: row.modelData.t === "h" ? header : (row.modelData.t === "k" ? kinds : cards)
                property var rowData: row.modelData
            }
        }
    }

    Component {
        id: header
        Item {
            height: 46
            Text {
                anchors.bottom: parent.bottom
                anchors.bottomMargin: 12
                textFormat: Text.StyledText
                text: "<b>" + parent.parent.rowData.title + "</b>&nbsp;&nbsp;<font color='" + Theme.faint + "'>"
                      + parent.parent.rowData.count + "</font>"
                color: Theme.ink
                font.pixelSize: Theme.px(15)
                Accessible.role: Accessible.Heading
                Accessible.name: parent.parent.rowData.title
            }
        }
    }

    Component {
        id: cards
        Row {
            id: cardRow
            readonly property var rowData: parent.rowData
            spacing: root.gap
            Repeater {
                model: cardRow.rowData.items
                delegate: Loader {
                    id: slot
                    required property var modelData
                    sourceComponent: modelData.dir ? folderCard : fileCard
                    readonly property bool isFolder: modelData.dir
                    readonly property string name: modelData.name
                    readonly property string meta: modelData.meta
                    readonly property string badge: modelData.badge
                    readonly property string kind: modelData.kind
                    readonly property string symbol: modelData.symbol
                    readonly property string thumb: root.thumbs[modelData.uri] || ""
                    // Folders: "N items" and the size from the index ("—" while unknown).
                    readonly property string count: (root.counts[modelData.uri] || {}).count || ""
                    readonly property string size: (root.counts[modelData.uri] || {}).size || ""
                    readonly property bool empty: (root.counts[modelData.uri] || {}).items === 0
                    readonly property bool selected: !!root.selection[modelData.pos]
                    onThumbChanged: p.card(name, thumb !== "", count, 0)
                    onCountChanged: p.card(name, thumb !== "", count, 0)
                    // A new item in an open folder fades in (T25); a folder's
                    // first listing and scrolling don't.
                    NumberAnimation { id: fadeIn; target: slot; property: "opacity"; from: 0; to: 1; duration: 150 }
                    // The files of a kind that has just opened in place come
                    // in one after another, rising a little.
                    property int turn: 0
                    SequentialAnimation {
                        id: cascade
                        PauseAnimation { duration: Math.min(slot.turn, 12) * 28 }
                        ParallelAnimation {
                            NumberAnimation { target: slot; property: "opacity"; to: 1; duration: 200; easing.type: Easing.OutCubic }
                            NumberAnimation { target: slot; property: "scale"; to: 1; duration: 260; easing.type: Easing.OutBack }
                        }
                    }
                    Component.onCompleted: {
                        if (root.opening && slot.modelData.kind === root.openKind) {
                            turn = root.cascaded++
                            opacity = 0; scale = 0.92; cascade.start()
                        } else if (modelData.fresh && Theme.motion) fadeIn.start()
                        root.liveCards[modelData.pos] = slot
                        p.card(name, thumb !== "", count, 1)
                        p.seen(modelData.uri, true)
                    }
                    Component.onDestruction: {
                        if (root.liveCards[modelData.pos] === slot) delete root.liveCards[modelData.pos]
                        p.card(name, false, "", -1)
                        p.seen(modelData.uri, false)
                    }
                    // Colour tags (P11-T49), top left of the card.
                    TagDots {
                        z: 5
                        anchors.left: parent.left; anchors.leftMargin: 12; y: 12
                        size: 11
                        tags: slot.modelData.tags || []
                        ring: Theme.card
                    }
                    // OneDrive state (ADR 0017), top right of the card.
                    CloudBadge {
                        z: 5
                        x: slot.width - width - 10; y: 10
                        state: slot.modelData.cloud || ""
                    }
                }
            }
        }
    }

    Component {
        id: folderCard
        GlassFolder {
            width: root.metrics.folder || 168
            kind: parent.modelData.color || "folders"
            label: parent.name
            count: parent.count
            size: parent.size
            symbol: parent.symbol
            empty: parent.empty
            selected: parent.selected
            uri: parent.modelData.uri
            renaming: root.renaming === parent.modelData.uri
            onTapped: modifiers => p.pick(parent.modelData.pos, root.modes(modifiers))
            onDoubleTapped: p.open(parent.modelData.pos)
            onMenuRequested: root.itemMenu(parent.modelData.pos)
            onInfoRequested: {
                p.pick(parent.modelData.pos, 0)
                if (!root.previewShown) p.activate("win.toggle-preview", "")
            }
        }
    }

    Component {
        id: fileCard
        FileCard {
            width: root.metrics.file || 240
            name: parent.name
            meta: parent.meta
            badge: parent.badge
            kind: parent.kind
            symbol: parent.symbol
            thumb: parent.thumb
            selected: parent.selected
            uri: parent.modelData.uri
            renaming: root.renaming === parent.modelData.uri
            onTapped: modifiers => p.pick(parent.modelData.pos, root.modes(modifiers))
            onDoubleTapped: p.open(parent.modelData.pos)
            onMenuRequested: root.itemMenu(parent.modelData.pos)
        }
    }

    Component {
        id: kinds
        Row {
            id: kindRow
            readonly property var rowData: parent.rowData
            spacing: root.gap
            // By count, not by the list itself: when a kind opens or closes,
            // the same folders stay and only what they show changes.
            Repeater {
                model: kindRow.rowData.kinds.length
                delegate: GlassFolder {
                    id: kindFolder
                    required property int index
                    readonly property var modelData: kindRow.rowData.kinds[index] || ({})
                    width: root.metrics.folder || 168
                    kind: modelData.kind
                    label: modelData.label
                    count: modelData.countText
                    size: modelData.sizeText
                    symbol: ({ images: "pictures", videos: "videos", audio: "music", pdfs: "pdf", documents: "document",
                               archives: "box", installers: "package", code: "code" })[modelData.kind] || "more"
                    // Opens in place or filters, as Appearance says (ui-expand-kinds).
                    selected: modelData.expanded === true
                    stateNote: modelData.expandable === true
                               ? (modelData.expanded === true ? p.t("Expanded") : p.t("Collapsed")) : ""
                    pressTaps: true
                    onTapped: {
                        if (Theme.motion && modelData.expandable === true) press.restart()
                        p.activate("win.open-kind", modelData.kind)
                    }
                    transformOrigin: Item.Center
                    // A small give under the click when the kind opens or
                    // closes in place.
                    SequentialAnimation {
                        id: press
                        NumberAnimation { target: kindFolder; property: "scale"; to: 0.94; duration: 90; easing.type: Easing.OutQuad }
                        NumberAnimation { target: kindFolder; property: "scale"; to: 1; duration: 260; easing.type: Easing.OutBack }
                    }
                    Component.onCompleted: {
                        root.liveKinds[modelData.kind] = kindFolder
                        if (root.springKinds) { scale = 0.55; opacity = 0; spring.start() }
                    }
                    onModelDataChanged: if (modelData.kind) root.liveKinds[modelData.kind] = kindFolder
                    Component.onDestruction: if (root.liveKinds[modelData.kind] === kindFolder) delete root.liveKinds[modelData.kind]
                    SequentialAnimation {
                        id: spring
                        PauseAnimation { duration: 260 + kindFolder.index * 60 }
                        ParallelAnimation {
                            NumberAnimation { target: kindFolder; property: "opacity"; to: 1; duration: 220 }
                            SpringAnimation { target: kindFolder; property: "scale"; to: 1; spring: 3.2; damping: 0.22; epsilon: 0.005 }
                        }
                    }
                }
            }
        }
    }
}
