// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick

// The looping scene above a tip (P11-T41): a small Steward window acting
// the feature out, like a short GIF. One clock, t from 0 to 1, drives every
// scene, so each is a timeline of what happens when. With animations off
// (Preferences) or paused, the scene stops on the frame that shows the result.
Item {
    id: root
    property string tip: "tabs"
    property bool playing: true
    property real t: 0
    readonly property bool moving: Theme.motion && root.visible
    // The frame that says it all, for a still scene.
    readonly property var stills: ({ "tabs": 0.42, "dual-pane": 0.7, "find": 0.5, "tidy": 0.66,
                                     "peek": 0.56, "undo": 0.44, "starred": 0.78, "clean": 0.8,
                                     "palette": 0.42, "columns": 0.7, "select": 0.56, "archives": 0.66,
                                     "tags": 0.8, "shelf": 0.7, "versions": 0.7,
                                     "plain-search": 0.76, "assistants": 0.8, "kinds": 0.6,
                                     "keyboard": 0.66, "readable": 0.72, "default-app": 0.82 })

    // --- timing helpers ------------------------------------------------------
    function seg(a, b) { return Math.max(0, Math.min(1, (t - a) / (b - a))) }
    function ease(x) { return x < 0.5 ? 4 * x * x * x : 1 - Math.pow(-2 * x + 2, 3) / 2 }
    function e(a, b) { return ease(seg(a, b)) }
    // In from a to b, out from c to d.
    function pulse(a, b, c, d) { return e(a, b) * (1 - e(c, d)) }
    function mix(a, b, k) { return a + (b - a) * k }
    // A little overshoot, for things that pop in.
    function pop(a, b) {
        const x = seg(a, b)
        const c1 = 1.9, c3 = c1 + 1
        return x <= 0 ? 0 : 1 + c3 * Math.pow(x - 1, 3) + c1 * Math.pow(x - 1, 2)
    }

    NumberAnimation {
        id: clock
        target: root; property: "t"
        from: 0; to: 1; duration: 7200
        loops: Animation.Infinite
        running: root.moving
        paused: running && !root.playing
    }
    function still() { root.t = root.stills[root.tip] || 0.5 }
    onTipChanged: moving ? clock.restart() : still()
    onMovingChanged: if (!moving) still()
    Component.onCompleted: if (!moving) still()

    // --- pieces ----------------------------------------------------------------
    // A folder or a file as Steward draws it: a folder with its papers
    // showing and the kind's symbol on the front, or a card with a coloured
    // tile, the type's badge and the name under it.
    component Tile: Item {
        id: tile
        property color tint: Theme.kindBase.documents
        property bool folder: false
        property bool selected: false
        property real lift: 0
        property string label: ""
        readonly property string kind: root.kindOf(tint)
        readonly property string shown: label !== "" ? label : (folder ? "" : root.nameFor(kind))
        width: 40; height: 48
        Rectangle {
            anchors.fill: parent; anchors.margins: -4
            radius: 9
            color: Theme.alpha(Theme.accent, 0.18)
            border.color: Theme.alpha(Theme.accent, 0.5)
            visible: tile.selected
        }
        Item {
            visible: tile.folder
            anchors.fill: parent
            Rectangle { x: 3; y: 5; width: 15; height: 8; radius: 3; color: Qt.darker(tile.tint, 1.18) }
            Rectangle { x: 3; y: 8; width: 34; height: 27; radius: 5; color: Qt.darker(tile.tint, 1.1) }
            Rectangle { x: 7; y: 10; width: 25; height: 14; radius: 2; color: Theme.tipPage; rotation: -4 }
            Rectangle { x: 9; y: 11; width: 24; height: 14; radius: 2; color: Theme.tipPage; rotation: 3; opacity: 0.92 }
            Rectangle {
                x: 3; y: 15; width: 34; height: 20; radius: 5
                border.color: Theme.fillInk(0.35); border.width: 0.6
                gradient: Gradient {
                    GradientStop { position: 0; color: Theme.alpha(Qt.lighter(tile.tint, 1.25), 0.92) }
                    GradientStop { position: 1; color: tile.tint }
                }
                Icon { anchors.centerIn: parent; name: root.folderIcon(tile.label); size: 10; color: Theme.fillInk(1); opacity: 0.9 }
            }
        }
        Rectangle {
            visible: !tile.folder
            x: 4; y: 1; width: 32; height: 35; radius: 5
            color: Theme.card
            border.color: Theme.alpha(Theme.ink, 0.14)
            Rectangle {
                x: 2; y: 2; width: 28; height: 20; radius: 3.5
                gradient: Gradient {
                    GradientStop { position: 0; color: Qt.lighter(tile.tint, 1.35) }
                    GradientStop { position: 1; color: tile.tint }
                }
                Icon { anchors.centerIn: parent; name: root.kindIcon(tile.kind); size: 10; color: Theme.fillInk(1) }
            }
            Rectangle { x: 3; y: 25; width: 8; height: 7; radius: 2; color: tile.tint }
            Rectangle { x: 13; y: 25.5; width: 15; height: 2; radius: 1; color: Theme.alpha(Theme.ink, 0.38) }
            Rectangle { x: 13; y: 29.5; width: 10; height: 2; radius: 1; color: Theme.alpha(Theme.ink, 0.2) }
        }
        Text {
            visible: tile.shown !== ""
            x: -6; y: 37; width: 52
            horizontalAlignment: Text.AlignHCenter
            text: tile.shown
            elide: Text.ElideMiddle
            color: Theme.ink
            font.pixelSize: 7
        }
        Rectangle { visible: tile.shown === ""; x: 6; y: 40; width: 28; height: 4; radius: 2; color: Theme.alpha(Theme.ink, 0.16) }
    }

    // The pointer, drawn: a white arrow with a dark edge. `press` dips it.
    component Pointer: Canvas {
        property real press: 0
        width: 16; height: 22
        scale: 1 - 0.18 * press
        transformOrigin: Item.TopLeft
        onPaint: {
            const g = getContext("2d")
            g.reset()
            g.beginPath()
            g.moveTo(1.5, 1.5); g.lineTo(1.5, 17); g.lineTo(5.6, 13.4); g.lineTo(8.6, 20)
            g.lineTo(11.2, 18.8); g.lineTo(8.3, 12.4); g.lineTo(13.8, 12.2); g.closePath()
            g.fillStyle = Theme.tipPointer; g.fill()
            g.lineWidth = 1.3; g.strokeStyle = Theme.tipPointerEdge; g.stroke()
        }
    }

    // Keys being pressed, shown as caps under the window.
    component KeyHint: Rectangle {
        property var keys: []
        property real show: 0
        width: caps.implicitWidth + 16; height: 34; radius: 11
        color: Theme.toastBg
        opacity: show
        scale: 0.86 + 0.14 * show
        visible: show > 0.01
        Row {
            id: caps
            anchors.centerIn: parent
            spacing: 5
            Repeater {
                model: parent.parent.keys
                delegate: Rectangle {
                    required property string modelData
                    width: Math.max(24, cap.implicitWidth + 14); height: 22; radius: 6
                    color: Theme.fillInk(0.14); border.color: Theme.fillInk(0.22)
                    Text { id: cap; anchors.centerIn: parent; text: parent.modelData; color: Theme.fillInk(1)
                           font.pixelSize: 12; font.weight: Font.DemiBold }
                }
            }
        }
    }

    // Grid places inside the content area: five columns, two rows.
    function gx(i) { return 16 + (i % 5) * 56 }
    function gy(i) { return 14 + Math.floor(i / 5) * 62 }
    // Made-up file names; they stay as they are in every language.
    readonly property var names: ["notes.odt", "beach.jpg", "report.pdf", "photos.zip", "song.ogg",
                                  "main.rs", "sunset.png", "letter.odt", "trip.mp4", "invoice.pdf"]
    readonly property var folderNames: [p.t("Desktop"), p.t("Documents"), p.t("Downloads"), p.t("Music"),
                                        p.t("Pictures"), p.t("Projects"), p.t("Videos")]
    function kindOf(c) {
        const keys = Object.keys(Theme.kindBase)
        for (let i = 0; i < keys.length; i++)
            if (String(c) === String(Theme.kindBase[keys[i]])) return keys[i]
        return "other"
    }
    function nameFor(kind) {
        const i = ["documents", "images", "pdfs", "archives", "audio", "code", "x", "x", "videos"].indexOf(kind)
        return i < 0 ? "" : names[i]
    }
    function kindIcon(kind) {
        return ({ images: "pictures", videos: "videos", audio: "music", pdfs: "pdf", documents: "document",
                  archives: "package", installers: "package", code: "code", folders: "folder" })[kind] || "document"
    }
    function folderIcon(name) {
        const at = folderNames.indexOf(name)
        return ["desktop", "documents", "downloads", "music", "pictures", "folder", "videos"][at] || "folder"
    }
    // The folder each scene happens in: its title and its place in the sidebar.
    readonly property var places: [p.t("Home"), p.t("Desktop"), p.t("Documents"), p.t("Downloads"),
                                   p.t("Pictures"), p.t("Music")]
    readonly property int place: ({ "dual-pane": 2, "tidy": 3, "kinds": 3, "peek": 4, "undo": 2, "starred": 2,
                                    "shelf": 3, "columns": 2, "select": 4, "archives": 3, "tags": 2,
                                    "versions": 2 })[tip] || 0
    // The file the keyboard scene's focus is on.
    readonly property int keyAt: t < 0.62 ? 0 : t < 0.74 ? 1 : 2
    readonly property var kinds: [Theme.kindBase.documents, Theme.kindBase.images, Theme.kindBase.pdfs,
                                  Theme.kindBase.archives, Theme.kindBase.audio, Theme.kindBase.code,
                                  Theme.kindBase.images, Theme.kindBase.documents, Theme.kindBase.videos,
                                  Theme.kindBase.pdfs]

    // --- the window ------------------------------------------------------------
    Item {
        id: stage
        width: 380; height: 210
        anchors.centerIn: parent
        // A picture of the window, drawn left to right in every language
        // (as before): its pieces are placed by x, not laid out.
        LayoutMirroring.enabled: false
        LayoutMirroring.childrenInherit: true
        anchors.verticalCenterOffset: -10
        scale: Math.min(root.width / 430, (root.height - 30) / 225)

        Rectangle {
            id: frame
            anchors.fill: parent
            radius: 12
            color: Theme.pane
            border.color: Theme.alpha(Theme.ink, 0.12)
            clip: true

            // Sidebar
            Rectangle {
                id: side
                x: 0; y: 0; width: 78; height: parent.height
                color: Theme.sidebar
                Repeater {
                    model: root.places
                    delegate: Rectangle {
                        required property int index
                        required property string modelData
                        readonly property bool here: index === root.place
                        x: 6; y: 40 + index * 22; width: 66; height: 17; radius: 5
                        color: here ? Theme.alpha(Theme.accent, 0.16) : "transparent"
                        Icon { x: 5; anchors.verticalCenter: parent.verticalCenter; size: 9
                               name: ["home", "desktop", "documents", "downloads", "pictures", "music"][parent.index]
                               color: parent.here ? Theme.accent : Theme.faint }
                        Text { x: 18; width: parent.width - 20; anchors.verticalCenter: parent.verticalCenter
                               text: parent.modelData; elide: Text.ElideRight
                               color: Theme.ink; font.pixelSize: 8; font.weight: parent.here ? Font.DemiBold : Font.Normal }
                    }
                }
                // The Favourites heading's Starred button (the Starred scene).
                Rectangle {
                    id: starButton
                    x: 52; y: 22; width: 16; height: 14; radius: 4
                    color: root.tip === "starred" ? Theme.alpha(Theme.accent, 0.22 * root.pulse(0.6, 0.64, 0.9, 0.96)) : "transparent"
                    Icon { anchors.centerIn: parent; name: "star"; size: 10; color: Theme.faint }
                }
                Text { x: 10; y: 23; width: 41; text: p.t("Favourites"); elide: Text.ElideRight
                       color: Theme.faint; font.pixelSize: 6; font.weight: Font.DemiBold }
                // The Trash (the Undo scene).
                Icon {
                    id: trashIcon
                    x: 16; y: 182; name: "trash"; size: 13; color: Theme.faint
                    scale: 1 + 0.35 * root.pulse(0.38, 0.41, 0.42, 0.47) * (root.tip === "undo" ? 1 : 0)
                }
                Text { x: 34; y: 183; width: 38; text: p.t("Trash"); elide: Text.ElideRight
                       color: Theme.ink; font.pixelSize: 8 }
            }
            // Header bar
            // Header bar: Back and Forward, the folder's name, the views and the menu.
            Rectangle {
                id: header
                x: 78; y: 0; width: parent.width - 78; height: 30
                color: Theme.pane
                Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: 1; color: Theme.line }
                Row {
                    id: nav
                    x: 8; anchors.verticalCenter: parent.verticalCenter; spacing: 4
                    Icon { name: "back"; size: 10; color: Theme.ink }
                    Icon { name: "forward"; size: 10; color: Theme.faint }
                }
                Text {
                    x: nav.x + nav.width + 8; anchors.verticalCenter: parent.verticalCenter
                    width: views.x - x - 8
                    text: root.places[root.place]; elide: Text.ElideRight
                    color: Theme.ink; font.pixelSize: 9; font.weight: Font.DemiBold
                }
                Row {
                    id: views
                    anchors.right: more.left; anchors.rightMargin: 8
                    anchors.verticalCenter: parent.verticalCenter; spacing: 2
                    Repeater {
                        model: ["list", "columns", "grid"]
                        delegate: Rectangle {
                            required property string modelData
                            readonly property bool on: modelData === (root.tip === "columns" && root.t > 0.12 ? "columns" : "grid")
                            width: 16; height: 14; radius: 4
                            color: on ? Theme.sunken : "transparent"
                            Icon { anchors.centerIn: parent; name: parent.modelData; size: 9
                                   color: parent.on ? Theme.ink : Theme.faint }
                        }
                    }
                }
                Rectangle {
                    id: more
                    anchors.right: parent.right; anchors.rightMargin: 8
                    anchors.verticalCenter: parent.verticalCenter
                    width: 16; height: 16; radius: 8; color: Theme.sunken
                    Icon { anchors.centerIn: parent; name: "more"; size: 9; color: Theme.ink }
                }
            }

            // Content area: every scene draws here.
            Item {
                id: content
                x: 78; y: 30; width: parent.width - 78; height: parent.height - 30
                clip: true

                // ---- Tabs ----------------------------------------------------
                Loader {
                    anchors.fill: parent
                    active: root.tip === "tabs"
                    sourceComponent: Item {
                        anchors.fill: parent
                        readonly property real bar: root.e(0.14, 0.22) * (1 - root.e(0.86, 0.94))
                        readonly property real second: root.e(0.18, 0.28) * (1 - root.e(0.86, 0.94))
                        // 0 = first tab on screen, 1 = second.
                        readonly property real onSecond: root.e(0.28, 0.34) * (1 - root.e(0.6, 0.66))
                        Rectangle {
                            width: parent.width; height: 22 * parent.bar
                            color: Theme.sidebar; clip: true
                            Rectangle {
                                x: 6; y: 3; height: 16; radius: 5
                                width: parent.parent.second > 0.01 ? 118 : 0
                                color: parent.parent.onSecond < 0.5 ? Theme.pane : "transparent"
                                Rectangle { x: 10; y: 6; width: 50; height: 4; radius: 2; color: Theme.alpha(Theme.ink, 0.35) }
                            }
                            Rectangle {
                                x: 128; y: 3; height: 16; radius: 5
                                width: 118 * parent.parent.second
                                opacity: parent.parent.second
                                color: parent.parent.onSecond >= 0.5 ? Theme.pane : "transparent"
                                border.color: parent.parent.onSecond >= 0.5 ? Theme.alpha(Theme.accent, 0.5) : "transparent"
                                clip: true
                                Rectangle { x: 10; y: 6; width: 64; height: 4; radius: 2; color: Theme.alpha(Theme.ink, 0.35) }
                            }
                        }
                        // First folder: files.
                        Item {
                            y: 22 * parent.bar; width: parent.width; height: parent.height
                            opacity: 1 - parent.onSecond
                            Repeater {
                                model: 10
                                delegate: Tile { required property int index; x: root.gx(index); y: root.gy(index); tint: root.kinds[index]; label: root.names[index] }
                            }
                        }
                        // Second folder: folders, sliding in.
                        Item {
                            y: 22 * parent.bar; width: parent.width; height: parent.height
                            opacity: parent.onSecond
                            x: 20 * (1 - parent.onSecond)
                            Repeater {
                                model: 7
                                delegate: Tile { required property int index; x: root.gx(index); y: root.gy(index)
                                                 folder: true; tint: Theme.folderDeep; label: root.folderNames[index] }
                            }
                        }
                    }
                }

                // ---- Dual pane ------------------------------------------------
                Loader {
                    anchors.fill: parent
                    active: root.tip === "dual-pane"
                    sourceComponent: Item {
                        id: dual
                        anchors.fill: parent
                        readonly property real split: root.e(0.12, 0.24) * (1 - root.e(0.84, 0.94))
                        readonly property real half: width / 2
                        Item {
                            width: dual.width - dual.half * dual.split; height: parent.height
                            clip: true
                            Repeater {
                                model: 10
                                delegate: Tile { required property int index
                                                 x: dual.split > 0.5 ? 16 + (index % 2) * 60 : root.gx(index)
                                                 y: dual.split > 0.5 ? 14 + Math.floor(index / 2) * 58 : root.gy(index)
                                                 Behavior on x { enabled: Theme.motion; NumberAnimation { duration: 260; easing.type: Easing.OutCubic } }
                                                 Behavior on y { enabled: Theme.motion; NumberAnimation { duration: 260; easing.type: Easing.OutCubic } }
                                                 tint: root.kinds[index]; label: root.names[index]
                                                 selected: index === 0 && root.t > 0.33 && root.t < 0.8 }
                            }
                        }
                        Rectangle {
                            x: dual.width - dual.half * dual.split; width: dual.half; height: parent.height
                            color: Theme.paneSide
                            Rectangle { width: 1; height: parent.height; color: Theme.line }
                            Repeater {
                                model: 2
                                delegate: Tile { required property int index; x: 16 + index * 60; y: 14
                                                 folder: true; tint: Theme.folderDeep; label: root.folderNames[index] }
                            }
                            Tile { x: 16; y: 72; tint: root.kinds[0]; label: root.names[0]; opacity: root.t > 0.62 ? 1 : 0; selected: root.t > 0.62 && root.t < 0.8 }
                        }
                        // The copy on its way across.
                        Tile {
                            readonly property real k: root.e(0.46, 0.62)
                            visible: k > 0 && k < 1
                            x: root.mix(16, dual.width - dual.half + 16, k)
                            y: root.mix(14, 72, k) - 40 * Math.sin(Math.PI * k)
                            tint: root.kinds[0]; label: root.names[0]; opacity: 0.9
                            scale: 1 + 0.12 * Math.sin(Math.PI * k)
                        }
                    }
                }

                // ---- Find anything -------------------------------------------
                Loader {
                    anchors.fill: parent
                    active: root.tip === "find"
                    sourceComponent: Item {
                        anchors.fill: parent
                        readonly property real open: root.e(0.1, 0.18) * (1 - root.e(0.72, 0.8))
                        Repeater {
                            model: 10
                            delegate: Tile { required property int index; x: root.gx(index); y: root.gy(index); tint: root.kinds[index]; label: root.names[index] }
                        }
                        Rectangle { anchors.fill: parent; color: Theme.scrim(0.25 * parent.open) }
                        Rectangle {
                            id: findPanel
                            width: 236; height: 128; radius: 10
                            anchors.horizontalCenter: parent.horizontalCenter
                            y: 14 - 8 * (1 - parent.open)
                            opacity: parent.open
                            scale: 0.94 + 0.06 * parent.open
                            color: Theme.card; border.color: Theme.line
                            Rectangle {
                                x: 10; y: 10; width: parent.width - 20; height: 24; radius: 7
                                color: Theme.sunken
                                Icon { x: 7; anchors.verticalCenter: parent.verticalCenter; name: "search"; size: 11; color: Theme.faint }
                                Text {
                                    id: typed
                                    x: 24; anchors.verticalCenter: parent.verticalCenter
                                    // A made-up name being typed, letter by letter.
                                    text: "invoice".substring(0, Math.round(root.seg(0.2, 0.36) * 7))
                                    color: Theme.ink; font.pixelSize: 11
                                }
                                Rectangle { x: typed.x + typed.implicitWidth + 1; anchors.verticalCenter: parent.verticalCenter
                                            width: 1.2; height: 12; color: Theme.accent
                                            visible: Math.floor(root.t * 40) % 2 === 0 }
                            }
                            Repeater {
                                model: 3
                                delegate: Rectangle {
                                    required property int index
                                    x: 10; y: 42 + index * 26; width: parent.width - 20; height: 22; radius: 6
                                    opacity: root.e(0.3 + index * 0.04, 0.36 + index * 0.04)
                                    color: index === 0 ? Theme.alpha(Theme.accent, root.t > 0.6 ? 0.32 : 0.16) : "transparent"
                                    Rectangle { x: 6; y: 5; width: 12; height: 12; radius: 3
                                                color: [Theme.kindBase.pdfs, Theme.kindBase.documents, Theme.kindBase.images][index] }
                                    Rectangle { x: 24; y: 6; width: [86, 70, 98][index]; height: 4; radius: 2; color: Theme.alpha(Theme.ink, 0.4) }
                                    Rectangle { x: 24; y: 13; width: [54, 64, 40][index]; height: 3; radius: 1.5; color: Theme.alpha(Theme.ink, 0.18) }
                                }
                            }
                        }
                    }
                }

                // ---- Tidy ------------------------------------------------------
                Loader {
                    anchors.fill: parent
                    active: root.tip === "tidy"
                    sourceComponent: Item {
                        id: tidy
                        anchors.fill: parent
                        readonly property real folders: root.pop(0.22, 0.32) * (1 - root.e(0.9, 0.97))
                        // Where each loose file starts (messy) and which folder it goes to.
                        readonly property var loose: [[118, 12, -12, 0], [176, 30, 8, 1], [232, 8, 14, 2], [140, 78, 18, 1],
                                                      [206, 92, -10, 0], [252, 70, -16, 2], [104, 120, 6, 0], [182, 132, 12, 1],
                                                      [238, 128, -6, 2]]
                        readonly property var tints: [Theme.kindBase.documents, Theme.kindBase.images, Theme.kindBase.archives]
                        Repeater {
                            model: 3
                            delegate: Tile {
                                required property int index
                                x: 14; y: 10 + index * 54
                                folder: true; tint: tidy.tints[index]
                                label: [p.t("Documents"), p.t("Pictures"), p.t("Archives")][index]
                                scale: tidy.folders
                            }
                        }
                        Repeater {
                            model: tidy.loose
                            delegate: Tile {
                                required property var modelData
                                required property int index
                                readonly property real go: root.e(0.36 + index * 0.025, 0.48 + index * 0.025)
                                                           * (1 - root.e(0.78 + index * 0.012, 0.88 + index * 0.012))
                                x: root.mix(modelData[0], 14, go)
                                y: root.mix(modelData[1], 10 + modelData[3] * 54, go)
                                rotation: modelData[2] * (1 - go)
                                scale: 1 - 0.7 * go
                                opacity: go > 0.97 ? 0 : 1
                                tint: tidy.tints[modelData[3]]
                            }
                        }
                    }
                }

                // ---- Group by Kind ---------------------------------------------
                // A click on a kind folder opens its files right below the row,
                // and the other kinds stay in view.
                Loader {
                    anchors.fill: parent
                    active: root.tip === "kinds"
                    sourceComponent: Item {
                        id: kindScene
                        anchors.fill: parent
                        readonly property var tints: [Theme.kindBase.images, Theme.kindBase.documents, Theme.kindBase.archives,
                                                      Theme.kindBase.pdfs]
                        readonly property real open: root.e(0.24, 0.3) * (1 - root.e(0.86, 0.92))
                        Repeater {
                            model: 4
                            delegate: Tile {
                                required property int index
                                x: root.gx(index); y: root.gy(0)
                                folder: true; tint: kindScene.tints[index]
                                label: [p.t("Images"), p.t("Documents"), p.t("Archives"), p.t("PDFs")][index]
                                selected: index === 0 && kindScene.open > 0.5
                            }
                        }
                        // The opened kind's heading and its files.
                        Rectangle {
                            x: root.gx(0); y: root.gy(5) - 8; width: 70; height: 4; radius: 2
                            color: Theme.alpha(Theme.ink, 0.38); opacity: kindScene.open
                        }
                        Repeater {
                            model: 4
                            delegate: Tile {
                                required property int index
                                x: root.gx(index); y: root.gy(5) + 6
                                tint: Theme.kindBase.images
                                label: ["beach.jpg", "sunset.png", "cat.webp", "hills.png"][index]
                                scale: root.pop(0.26 + index * 0.04, 0.36 + index * 0.04) * (1 - root.e(0.86, 0.92))
                            }
                        }
                        Pointer {
                            x: root.mix(250, root.gx(0) + 26, root.e(0.04, 0.18)); y: root.mix(160, root.gy(0) + 28, root.e(0.04, 0.18))
                            press: root.pulse(0.19, 0.21, 0.22, 0.25)
                            opacity: 1 - root.e(0.32, 0.36)
                        }
                    }
                }

                // ---- Keyboard ----------------------------------------------------
                // F6 moves between the sidebar, the toolbar and the files; the
                // arrows walk the files and Enter opens one. The focus ring
                // itself is drawn over the whole window, below.
                Loader {
                    anchors.fill: parent
                    active: root.tip === "keyboard"
                    sourceComponent: Item {
                        anchors.fill: parent
                        Repeater {
                            model: 10
                            delegate: Tile { required property int index; x: root.gx(index); y: root.gy(index)
                                             tint: root.kinds[index]; label: root.names[index]
                                             selected: index === root.keyAt
                                             scale: index === 2 ? 1 + 0.1 * root.pulse(0.84, 0.87, 0.9, 0.95) : 1 }
                        }
                    }
                }

                // ---- Easier to read -------------------------------------------
                // Stronger contrast deepens the faint text and lines; Card size
                // makes every card bigger. The switches are the real ones.
                Loader {
                    anchors.fill: parent
                    active: root.tip === "readable"
                    sourceComponent: Item {
                        id: readScene
                        anchors.fill: parent
                        readonly property real strong: root.e(0.3, 0.36) * (1 - root.e(0.9, 0.96))
                        readonly property real big: root.e(0.56, 0.64) * (1 - root.e(0.9, 0.96))
                        Repeater {
                            model: 6
                            delegate: Tile {
                                required property int index
                                readonly property real k: 1 + 0.18 * readScene.big
                                x: 12 + (index % 3) * 56 * k; y: 12 + Math.floor(index / 3) * 64 * k
                                scale: k; transformOrigin: Item.TopLeft
                                tint: root.kinds[index]; label: root.names[index]
                            }
                        }
                        Rectangle {
                            x: parent.width - 124; y: 12; width: 114; height: 96; radius: 9
                            color: Theme.card; border.color: Theme.alpha(Theme.ink, 0.12 + 0.3 * readScene.strong)
                            Text { x: 9; y: 8; text: p.t("Appearance"); color: Theme.ink; font.pixelSize: 8; font.weight: Font.DemiBold }
                            Repeater {
                                model: [p.t("Stronger contrast"), p.t("Card size")]
                                delegate: Item {
                                    required property int index
                                    required property string modelData
                                    x: 9; y: 26 + index * 30; width: 96; height: 24
                                    Text { width: 58; anchors.verticalCenter: parent.verticalCenter; text: parent.modelData
                                           wrapMode: Text.Wrap; maximumLineCount: 2; elide: Text.ElideRight
                                           color: readScene.strong > 0.5 ? Theme.ink : Theme.faint; font.pixelSize: 7 }
                                    // Stronger contrast: a switch. Card size: Medium, then Large.
                                    Rectangle {
                                        visible: parent.index === 0
                                        anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter
                                        width: 22; height: 12; radius: 6
                                        color: readScene.strong > 0.5 ? Theme.accent : Theme.sunken
                                        border.color: Theme.alpha(Theme.ink, 0.2)
                                        Rectangle { x: 1.5 + 10 * readScene.strong; y: 1.5; width: 9; height: 9; radius: 4.5; color: Theme.fillInk(1) }
                                    }
                                    Text {
                                        visible: parent.index === 1
                                        anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter
                                        text: readScene.big > 0.5 ? p.t("Large") : p.t("Medium")
                                        color: Theme.accent; font.pixelSize: 7; font.weight: Font.DemiBold
                                    }
                                }
                            }
                        }
                        Pointer {
                            x: root.t < 0.45 ? root.mix(200, 260, root.e(0.1, 0.26)) : root.mix(260, 262, root.e(0.42, 0.52))
                            y: root.t < 0.45 ? root.mix(160, 50, root.e(0.1, 0.26)) : root.mix(50, 80, root.e(0.42, 0.52))
                            press: root.pulse(0.27, 0.29, 0.3, 0.33) + root.pulse(0.53, 0.55, 0.56, 0.59)
                            opacity: 1 - root.e(0.66, 0.72)
                        }
                    }
                }

                // ---- Default file manager ---------------------------------------
                // One switch in Preferences, and a folder opened from another
                // app (here a finished download) opens in Steward.
                Loader {
                    anchors.fill: parent
                    active: root.tip === "default-app"
                    sourceComponent: Item {
                        id: defScene
                        anchors.fill: parent
                        readonly property real on: root.e(0.26, 0.32)
                        readonly property real prefs: 1 - root.e(0.4, 0.46)
                        readonly property real note: root.pulse(0.48, 0.54, 0.66, 0.7)
                        readonly property real opened: root.e(0.68, 0.76)
                        Repeater {
                            model: 10
                            delegate: Tile { required property int index; x: root.gx(index); y: root.gy(index)
                                             tint: root.kinds[index]; label: root.names[index]
                                             opacity: 0.35 + 0.65 * defScene.opened
                                             selected: index === 3 && defScene.opened > 0.5 }
                        }
                        Rectangle {
                            anchors.centerIn: parent; width: 196; height: 58; radius: 10
                            opacity: defScene.prefs; visible: opacity > 0.01
                            color: Theme.card; border.color: Theme.line
                            Text { x: 12; y: 10; text: p.t("General"); color: Theme.ink; font.pixelSize: 8; font.weight: Font.DemiBold }
                            Text { x: 12; y: 30; width: 140; text: p.t("Use as default file manager"); elide: Text.ElideRight
                                   color: Theme.ink; font.pixelSize: 8 }
                            Rectangle {
                                x: parent.width - 34; y: 29; width: 22; height: 12; radius: 6
                                color: defScene.on > 0.5 ? Theme.accent : Theme.sunken
                                border.color: Theme.alpha(Theme.ink, 0.2)
                                Rectangle { x: 1.5 + 10 * defScene.on; y: 1.5; width: 9; height: 9; radius: 4.5; color: Theme.fillInk(1) }
                            }
                        }
                        // Another app's notice: the download is done, show it in its folder.
                        Rectangle {
                            x: parent.width - 150; y: 10 - 8 * (1 - defScene.note); width: 140; height: 34; radius: 9
                            opacity: defScene.note; visible: opacity > 0.01
                            color: Theme.toastBg
                            Icon { x: 9; anchors.verticalCenter: parent.verticalCenter; name: "download"; size: 11; color: Theme.fillInk(1) }
                            Text { x: 26; y: 6; text: "photos.zip"; color: Theme.fillInk(1); font.pixelSize: 8; font.weight: Font.DemiBold }
                            Text { x: 26; y: 18; width: 106; text: p.t("Show in Folder"); elide: Text.ElideRight
                                   color: Theme.fillInk(0.8); font.pixelSize: 7 }
                        }
                        Pointer {
                            x: root.t < 0.4 ? root.mix(120, 262, root.e(0.08, 0.22)) : root.mix(262, 210, root.e(0.5, 0.6))
                            y: root.t < 0.4 ? root.mix(160, 106, root.e(0.08, 0.22)) : root.mix(106, 34, root.e(0.5, 0.6))
                            press: root.pulse(0.23, 0.25, 0.26, 0.29) + root.pulse(0.63, 0.65, 0.66, 0.69)
                            opacity: 1 - root.e(0.72, 0.78)
                        }
                    }
                }

                // ---- Peek ------------------------------------------------------
                Loader {
                    anchors.fill: parent
                    active: root.tip === "peek"
                    sourceComponent: Item {
                        anchors.fill: parent
                        readonly property real big: root.e(0.32, 0.42) * (1 - root.e(0.74, 0.84))
                        Repeater {
                            model: 10
                            delegate: Tile { required property int index; x: root.gx(index); y: root.gy(index); tint: root.kinds[index]; label: root.names[index]
                                             selected: index === 6 && root.t > 0.22 && root.t < 0.92 }
                        }
                        Rectangle { anchors.fill: parent; color: Theme.scrim(0.3 * parent.big) }
                        // The picture, growing out of its file.
                        Rectangle {
                            readonly property real k: parent.big
                            visible: k > 0.01
                            x: root.mix(root.gx(6) + 7, 41, k); y: root.mix(root.gy(6) + 2, 14, k)
                            width: root.mix(26, 220, k); height: root.mix(33, 152, k)
                            radius: root.mix(5, 10, k)
                            clip: true
                            gradient: Gradient {
                                GradientStop { position: 0; color: Theme.tipSky[0] }
                                GradientStop { position: 1; color: Theme.tipSky[1] }
                            }
                            Rectangle { x: parent.width * 0.66; y: parent.height * 0.18; width: parent.width * 0.14; height: width; radius: width / 2; color: Theme.tipSun }
                            Rectangle { x: parent.width * 0.08; y: parent.height * 0.62; width: parent.width * 0.6; height: width; rotation: 45; color: Theme.kindBase.archives }
                            Rectangle { x: parent.width * 0.46; y: parent.height * 0.7; width: parent.width * 0.6; height: width; rotation: 45; color: Qt.darker(Theme.kindBase.archives, 1.25) }
                        }
                        Pointer {
                            x: root.mix(270, root.gx(6) + 26, root.e(0.04, 0.18)); y: root.mix(160, root.gy(6) + 30, root.e(0.04, 0.18))
                            press: root.pulse(0.19, 0.21, 0.22, 0.25)
                            opacity: 1 - root.e(0.3, 0.34)
                        }
                    }
                }

                // ---- Undo ------------------------------------------------------
                Loader {
                    anchors.fill: parent
                    active: root.tip === "undo"
                    sourceComponent: Item {
                        anchors.fill: parent
                        Repeater {
                            model: 10
                            delegate: Tile { required property int index; x: root.gx(index); y: root.gy(index); tint: root.kinds[index]; label: root.names[index]
                                             visible: index !== 2 }
                        }
                        Pointer {
                            x: root.mix(250, root.gx(2) + 28, root.e(0.04, 0.14)); y: root.mix(160, root.gy(2) + 32, root.e(0.04, 0.14))
                            press: root.pulse(0.15, 0.17, 0.18, 0.21)
                            opacity: 1 - root.e(0.24, 0.28)
                        }
                    }
                }

                // ---- Starred and Recent --------------------------------------
                Loader {
                    anchors.fill: parent
                    active: root.tip === "starred"
                    sourceComponent: Item {
                        id: starred
                        anchors.fill: parent
                        readonly property real list: root.e(0.64, 0.72) * (1 - root.e(0.9, 0.97))
                        Item {
                            anchors.fill: parent
                            opacity: 1 - starred.list
                            Repeater {
                                model: 10
                                delegate: Tile { required property int index; x: root.gx(index); y: root.gy(index); tint: root.kinds[index]; label: root.names[index]
                                                 selected: index === 1 && root.t > 0.18 && root.t < 0.5 }
                            }
                            Icon {
                                x: root.gx(1) + 26; y: root.gy(1) - 4; name: "star"; size: 14; color: Theme.star
                                scale: root.pop(0.28, 0.36) * (1 - root.e(0.95, 0.99))
                            }
                        }
                        // The Starred page: a list.
                        Item {
                            anchors.fill: parent
                            opacity: starred.list
                            x: 16 * (1 - starred.list)
                            Repeater {
                                model: 4
                                delegate: Rectangle {
                                    required property int index
                                    x: 12; y: 12 + index * 30; width: parent.width - 24; height: 26; radius: 7
                                    color: index === 0 ? Theme.alpha(Theme.accent, 0.12) : "transparent"
                                    Icon { x: 8; anchors.verticalCenter: parent.verticalCenter; name: "star"; size: 11; color: Theme.star }
                                    Rectangle { x: 26; y: 8; width: 14; height: 11; radius: 3; color: [root.kinds[1], Theme.folderDeep, Theme.kindBase.pdfs, Theme.kindBase.documents][index] }
                                    Rectangle { x: 48; y: 9; width: [92, 70, 110, 80][index]; height: 4; radius: 2; color: Theme.alpha(Theme.ink, 0.38) }
                                    Rectangle { x: 48; y: 16; width: [50, 60, 44, 66][index]; height: 3; radius: 1.5; color: Theme.alpha(Theme.ink, 0.16) }
                                }
                            }
                        }
                    }
                }

                // ---- Free Up Space -------------------------------------------
                Loader {
                    anchors.fill: parent
                    active: root.tip === "clean"
                    sourceComponent: Item {
                        id: clean
                        anchors.fill: parent
                        readonly property real freed: root.e(0.5, 0.68) * (1 - root.e(0.9, 0.97))
                        Text { x: 16; y: 12; text: Math.round(root.mix(86, 54, clean.freed)) + "%"; color: Theme.ink
                               font.pixelSize: 18; font.weight: Font.Bold }
                        Rectangle {
                            x: 16; y: 40; width: parent.width - 32; height: 10; radius: 5; color: Theme.track
                            Rectangle {
                                width: parent.width * root.mix(0.86, 0.54, clean.freed); height: parent.height; radius: 5
                                color: clean.freed > 0.5 ? Theme.accent : Theme.warning
                                Behavior on color { ColorAnimation { duration: 300 } }
                            }
                        }
                        Repeater {
                            model: 3
                            delegate: Rectangle {
                                required property int index
                                readonly property real out: root.e(0.5 + index * 0.03, 0.6 + index * 0.03) * (1 - root.e(0.9, 0.97))
                                x: 16 + 30 * out; y: 62 + index * 30; width: parent.width - 32; height: 26; radius: 7
                                opacity: 1 - out
                                color: Theme.sunken
                                Rectangle { x: 8; y: 6; width: 14; height: 14; radius: 4
                                            color: [Theme.kindBase.installers, Theme.kindBase.archives, Theme.kindBase.videos][index] }
                                Rectangle { x: 30; y: 8; width: [96, 120, 84][index]; height: 4; radius: 2; color: Theme.alpha(Theme.ink, 0.38) }
                                Rectangle { x: 30; y: 15; width: [40, 52, 34][index]; height: 3; radius: 1.5; color: Theme.alpha(Theme.ink, 0.16) }
                                // The tick box, ticked one after the other.
                                Rectangle {
                                    readonly property bool on: root.t > 0.16 + index * 0.07 && root.t < 0.95
                                    anchors.right: parent.right; anchors.rightMargin: 8; anchors.verticalCenter: parent.verticalCenter
                                    width: 14; height: 14; radius: 4
                                    color: on ? Theme.accentFill : "transparent"
                                    border.color: on ? "transparent" : Theme.alpha(Theme.ink, 0.3)
                                    Icon { anchors.centerIn: parent; name: "check"; size: 10; color: Theme.accentInk; visible: parent.on }
                                }
                            }
                        }
                        Rectangle {
                            anchors.right: parent.right; anchors.rightMargin: 16; y: 156
                            width: 64; height: 18; radius: 6
                            color: Theme.accentFill
                            scale: 1 - 0.08 * root.pulse(0.43, 0.45, 0.46, 0.49)
                            opacity: 1 - clean.freed
                            Rectangle { anchors.centerIn: parent; width: 34; height: 4; radius: 2; color: Theme.fillInk(0.8) }
                        }
                        Pointer {
                            x: root.mix(190, 262, root.e(0.36, 0.43)); y: root.mix(120, 166, root.e(0.36, 0.43))
                            press: root.pulse(0.43, 0.45, 0.46, 0.49)
                            opacity: root.e(0.32, 0.36) * (1 - root.e(0.5, 0.54))
                        }
                    }
                }

                // ---- Shelf ---------------------------------------------------
                Loader {
                    anchors.fill: parent
                    active: root.tip === "shelf"
                    sourceComponent: Item {
                        id: shelfScene
                        anchors.fill: parent
                        readonly property real up: root.e(0.1, 0.2) * (1 - root.e(0.88, 0.95))
                        // The file dropped on pinned folder 2, and the one held.
                        readonly property real drop: root.e(0.3, 0.46)
                        readonly property real hold: root.e(0.54, 0.68)
                        readonly property real shelfX: parent.width - 116 * shelfScene.up
                        Repeater {
                            model: 10
                            delegate: Tile { required property int index; x: root.gx(index); y: root.gy(index); tint: root.kinds[index]; label: root.names[index]
                                             visible: !(index === 4 && shelfScene.drop > 0) && !(index === 9 && shelfScene.hold > 0)
                                             selected: (index === 4 && root.t > 0.22) || (index === 9 && root.t > 0.48) }
                        }
                        // The Shelf: numbered pinned folders, then Holding.
                        Rectangle {
                            x: shelfScene.shelfX; y: 6; width: 108; height: parent.height - 12; radius: 10
                            color: Theme.card; border.color: Theme.line
                            Repeater {
                                model: 3
                                delegate: Rectangle {
                                    required property int index
                                    readonly property bool target: index === 1 && root.t > 0.4 && root.t < 0.5
                                    x: 6; y: 8 + index * 26; width: 96; height: 22; radius: 6
                                    color: target ? Theme.alpha(Theme.accent, 0.28) : Theme.sunken
                                    Text { x: 6; anchors.verticalCenter: parent.verticalCenter; text: index + 1
                                           color: Theme.accentText; font.pixelSize: 10; font.weight: Font.Bold }
                                    Rectangle { x: 18; y: 6; width: 12; height: 10; radius: 2; color: Theme.folderDeep }
                                    Rectangle { x: 36; y: 9; width: [40, 32, 46][index]; height: 4; radius: 2; color: Theme.alpha(Theme.ink, 0.35) }
                                }
                            }
                            Rectangle { x: 10; y: 92; width: 40; height: 4; radius: 2; color: Theme.alpha(Theme.ink, 0.3) }
                            Rectangle {
                                x: 6; y: 102; width: 96; height: 60; radius: 7
                                color: "transparent"
                                border.color: Theme.alpha(Theme.accent, root.t > 0.6 && root.t < 0.7 ? 0.7 : 0.3)
                                Tile { x: 28; y: 8; scale: 0.8; tint: root.kinds[9]; label: root.names[9]; opacity: shelfScene.hold > 0.97 ? 1 : 0 }
                            }
                        }
                        // The two files on their way.
                        Tile {
                            visible: shelfScene.drop > 0 && shelfScene.drop < 1
                            x: root.mix(root.gx(4), shelfScene.shelfX + 20, shelfScene.drop)
                            y: root.mix(root.gy(4), 8 + 26, shelfScene.drop) - 30 * Math.sin(Math.PI * shelfScene.drop)
                            scale: 1 - 0.5 * shelfScene.drop
                            tint: root.kinds[4]; label: root.names[4]
                        }
                        Tile {
                            visible: shelfScene.hold > 0 && shelfScene.hold < 0.98
                            x: root.mix(root.gx(9), shelfScene.shelfX + 34, shelfScene.hold)
                            y: root.mix(root.gy(9), 110, shelfScene.hold) - 24 * Math.sin(Math.PI * shelfScene.hold)
                            scale: 1 - 0.2 * shelfScene.hold
                            tint: root.kinds[9]; label: root.names[9]
                        }
                        Pointer {
                            x: root.t < 0.5 ? root.mix(root.gx(4) + 26, shelfScene.shelfX + 40, shelfScene.drop)
                                            : root.mix(root.gx(9) + 26, shelfScene.shelfX + 50, shelfScene.hold)
                            y: root.t < 0.5 ? root.mix(root.gy(4) + 30, 8 + 26 + 14, shelfScene.drop)
                                            : root.mix(root.gy(9) + 30, 124, shelfScene.hold)
                            press: root.t > 0.26 && root.t < 0.46 || root.t > 0.52 && root.t < 0.68 ? 1 : 0
                            opacity: root.e(0.2, 0.24) * (1 - root.e(0.72, 0.78))
                        }
                    }
                }

                // ---- Command palette -----------------------------------------
                Loader {
                    anchors.fill: parent
                    active: root.tip === "palette"
                    sourceComponent: Item {
                        id: paletteScene
                        anchors.fill: parent
                        readonly property real open: root.e(0.1, 0.18) * (1 - root.e(0.62, 0.7))
                        // After Enter: the command runs (the window splits).
                        readonly property real split: root.e(0.66, 0.76) * (1 - root.e(0.9, 0.97))
                        Repeater {
                            model: 10
                            delegate: Tile { required property int index; x: root.gx(index); y: root.gy(index); tint: root.kinds[index]; label: root.names[index]
                                             opacity: index % 5 < 3 || paletteScene.split < 0.5 ? 1 : 0 }
                        }
                        Rectangle {
                            x: parent.width - parent.width / 2 * paletteScene.split; width: parent.width / 2; height: parent.height
                            visible: paletteScene.split > 0.01
                            color: Theme.paneSide
                            Rectangle { width: 1; height: parent.height; color: Theme.line }
                            Repeater {
                                model: 2
                                delegate: Tile { required property int index; x: 16 + index * 60; y: 14; folder: true; tint: Theme.folderDeep; label: root.folderNames[index] }
                            }
                        }
                        Rectangle { anchors.fill: parent; color: Theme.scrim(0.25 * paletteScene.open) }
                        Rectangle {
                            width: 236; height: 120; radius: 10
                            anchors.horizontalCenter: parent.horizontalCenter
                            y: 14 - 8 * (1 - paletteScene.open)
                            opacity: paletteScene.open
                            scale: 0.94 + 0.06 * paletteScene.open
                            color: Theme.card; border.color: Theme.line
                            Rectangle {
                                x: 10; y: 10; width: parent.width - 20; height: 22; radius: 7
                                color: Theme.sunken
                                Text {
                                    id: paletteTyped
                                    x: 9; anchors.verticalCenter: parent.verticalCenter
                                    text: "split".substring(0, Math.round(root.seg(0.2, 0.32) * 5))
                                    color: Theme.ink; font.pixelSize: 11
                                }
                                Rectangle { x: paletteTyped.x + paletteTyped.implicitWidth + 1; anchors.verticalCenter: parent.verticalCenter
                                            width: 1.2; height: 12; color: Theme.accent
                                            visible: Math.floor(root.t * 40) % 2 === 0 }
                            }
                            Repeater {
                                model: 3
                                delegate: Rectangle {
                                    required property int index
                                    // Typing narrows the list to one command.
                                    readonly property real stays: index === 0 ? 1 : 1 - root.e(0.3, 0.36)
                                    x: 10; y: 40 + index * 24; width: parent.width - 20; height: 20; radius: 6
                                    opacity: stays
                                    color: index === 0 ? Theme.alpha(Theme.accent, root.t > 0.4 ? 0.3 : 0.14) : "transparent"
                                    Rectangle { x: 8; y: 8; width: [70, 92, 60][index]; height: 4; radius: 2; color: Theme.alpha(Theme.ink, 0.4) }
                                    Rectangle {
                                        anchors.right: parent.right; anchors.rightMargin: 6; anchors.verticalCenter: parent.verticalCenter
                                        width: 22; height: 12; radius: 3
                                        color: Theme.track; border.color: Theme.line
                                    }
                                }
                            }
                        }
                    }
                }

                // ---- Column view --------------------------------------------
                Loader {
                    anchors.fill: parent
                    active: root.tip === "columns"
                    sourceComponent: Item {
                        id: colsScene
                        anchors.fill: parent
                        readonly property real on: root.e(0.12, 0.2) * (1 - root.e(0.9, 0.97))
                        // The third column, once a folder is picked in the second.
                        readonly property real third: root.e(0.4, 0.48) * (1 - root.e(0.9, 0.97))
                        readonly property real colWidth: width / 3
                        Repeater {
                            model: 10
                            delegate: Tile { required property int index; x: root.gx(index); y: root.gy(index); tint: root.kinds[index]; label: root.names[index]
                                             opacity: 1 - colsScene.on }
                        }
                        Repeater {
                            model: 3
                            delegate: Rectangle {
                                id: col
                                required property int index
                                readonly property real show: index < 2 ? colsScene.on : colsScene.third
                                x: index * colsScene.colWidth + 14 * (1 - show)
                                width: colsScene.colWidth; height: colsScene.height
                                opacity: show
                                color: index === 0 ? Theme.alpha(Theme.ink, 0.03) : "transparent"
                                Rectangle { anchors.right: parent.right; width: 1; height: parent.height; color: Theme.line }
                                Repeater {
                                    model: 6
                                    delegate: Rectangle {
                                        required property int index
                                        // The way down: one row marked in each column.
                                        readonly property bool marked: (col.index === 0 && index === 1)
                                                                       || (col.index === 1 && index === 2 && root.t > 0.38)
                                        x: 5; y: 8 + index * 22; width: col.width - 10; height: 18; radius: 5
                                        color: marked ? Theme.alpha(Theme.accent, col.index === 1 ? 0.3 : 0.14) : "transparent"
                                        Rectangle { x: 5; y: 5; width: 9; height: 8; radius: 2
                                                    color: index < 3 || col.index === 2 ? Theme.folderDeep : root.kinds[index] }
                                        Rectangle { x: 19; y: 7; width: [42, 30, 50, 36, 44, 28][index] * 0.8; height: 4; radius: 2
                                                    color: Theme.alpha(Theme.ink, 0.35) }
                                    }
                                }
                            }
                        }
                        Pointer {
                            x: root.mix(250, colsScene.colWidth + 40, root.e(0.26, 0.36)); y: root.mix(150, 8 + 2 * 22 + 10, root.e(0.26, 0.36))
                            press: root.pulse(0.36, 0.38, 0.39, 0.42)
                            opacity: root.e(0.24, 0.27) * (1 - root.e(0.5, 0.54))
                        }
                    }
                }

                // ---- Select Matching ----------------------------------------
                Loader {
                    anchors.fill: parent
                    active: root.tip === "select"
                    sourceComponent: Item {
                        id: matchScene
                        anchors.fill: parent
                        readonly property real ask: root.e(0.1, 0.16) * (1 - root.e(0.36, 0.42))
                        // The pictures (images) are picked; Invert then flips it.
                        readonly property bool picked: root.t > 0.4 && root.t < 0.95
                        readonly property bool flipped: root.t > 0.68 && root.t < 0.95
                        Repeater {
                            model: 10
                            delegate: Tile {
                                required property int index
                                readonly property bool picture: index === 1 || index === 6
                                x: root.gx(index); y: root.gy(index); tint: root.kinds[index]; label: root.names[index]
                                selected: matchScene.picked && (picture !== matchScene.flipped)
                            }
                        }
                        Rectangle { anchors.fill: parent; color: Theme.scrim(0.25 * matchScene.ask) }
                        Rectangle {
                            width: 200; height: 64; radius: 10
                            anchors.horizontalCenter: parent.horizontalCenter
                            y: 40 - 8 * (1 - matchScene.ask)
                            opacity: matchScene.ask
                            color: Theme.card; border.color: Theme.line
                            Rectangle { x: 12; y: 10; width: 80; height: 5; radius: 2; color: Theme.alpha(Theme.ink, 0.4) }
                            Rectangle {
                                x: 12; y: 26; width: parent.width - 24; height: 24; radius: 7
                                color: Theme.sunken; border.color: Theme.alpha(Theme.accent, 0.5)
                                Text {
                                    x: 8; anchors.verticalCenter: parent.verticalCenter
                                    text: "*.jpg".substring(0, Math.round(root.seg(0.18, 0.3) * 5))
                                    color: Theme.ink; font.pixelSize: 11
                                }
                            }
                        }
                    }
                }

                // ---- Look Inside an archive ----------------------------------
                Loader {
                    anchors.fill: parent
                    active: root.tip === "archives"
                    sourceComponent: Item {
                        id: insideScene
                        anchors.fill: parent
                        readonly property real menu: root.e(0.2, 0.24) * (1 - root.e(0.32, 0.36))
                        readonly property real page: root.e(0.34, 0.42) * (1 - root.e(0.9, 0.97))
                        Item {
                            anchors.fill: parent
                            opacity: 1 - insideScene.page
                            Repeater {
                                model: 10
                                delegate: Tile { required property int index; x: root.gx(index); y: root.gy(index); tint: root.kinds[index]; label: root.names[index]
                                                 selected: index === 3 && root.t > 0.14 }
                            }
                            // The item menu, Look Inside highlighted.
                            Rectangle {
                                x: root.gx(3) + 30; y: root.gy(3) + 24; width: 96; height: 70; radius: 8
                                opacity: insideScene.menu
                                color: Theme.card; border.color: Theme.line
                                Repeater {
                                    model: 4
                                    delegate: Rectangle {
                                        required property int index
                                        x: 4; y: 4 + index * 16; width: 88; height: 14; radius: 4
                                        color: index === 2 && root.t > 0.27 ? Theme.alpha(Theme.accent, 0.25) : "transparent"
                                        Rectangle { x: 6; y: 5; width: [50, 40, 58, 44][index]; height: 4; radius: 2; color: Theme.alpha(Theme.ink, 0.35) }
                                    }
                                }
                            }
                        }
                        // The archive's page: its name, the path inside, its items.
                        Item {
                            anchors.fill: parent
                            opacity: insideScene.page
                            x: 16 * (1 - insideScene.page)
                            Rectangle { x: 14; y: 12; width: 16; height: 16; radius: 4; color: Theme.kindBase.archives }
                            Rectangle { x: 36; y: 17; width: 84; height: 6; radius: 3; color: Theme.alpha(Theme.ink, 0.45) }
                            // Extract All, pressed at the end.
                            Rectangle {
                                anchors.right: parent.right; anchors.rightMargin: 14; y: 11
                                width: 58; height: 18; radius: 6
                                color: Theme.alpha(Theme.ink, root.pulse(0.76, 0.78, 0.8, 0.84) * 0.12)
                                border.color: Theme.line
                                Rectangle { anchors.centerIn: parent; width: 32; height: 4; radius: 2; color: Theme.alpha(Theme.ink, 0.4) }
                            }
                            Repeater {
                                model: 5
                                delegate: Rectangle {
                                    required property int index
                                    x: 12; y: 40 + index * 24; width: parent.width - 24; height: 20; radius: 6
                                    opacity: root.e(0.42 + index * 0.03, 0.48 + index * 0.03)
                                    color: index === 0 && root.t > 0.6 && root.t < 0.7 ? Theme.alpha(Theme.accent, 0.2) : "transparent"
                                    Rectangle { x: 6; y: 5; width: 11; height: 10; radius: 2
                                                color: index < 2 ? Theme.folderDeep : [root.kinds[0], root.kinds[1], root.kinds[5]][index - 2] }
                                    Rectangle { x: 24; y: 8; width: [60, 48, 90, 72, 66][index]; height: 4; radius: 2; color: Theme.alpha(Theme.ink, 0.38) }
                                    Rectangle { anchors.right: parent.right; anchors.rightMargin: 8; y: 8
                                                width: index < 2 ? 0 : 24; height: 4; radius: 2; color: Theme.alpha(Theme.ink, 0.18) }
                                }
                            }
                        }
                        Pointer {
                            x: root.mix(260, root.gx(3) + 26, root.e(0.04, 0.14)); y: root.mix(150, root.gy(3) + 30, root.e(0.04, 0.14))
                            press: root.pulse(0.15, 0.17, 0.18, 0.2) + root.pulse(0.28, 0.3, 0.31, 0.33)
                            opacity: 1 - root.e(0.34, 0.38)
                        }
                    }
                }

                // ---- Colour tags ----------------------------------------------
                Loader {
                    anchors.fill: parent
                    active: root.tip === "tags"
                    sourceComponent: Item {
                        id: tagScene
                        anchors.fill: parent
                        readonly property real menu: root.e(0.18, 0.22) * (1 - root.e(0.34, 0.38))
                        readonly property real blue: root.pop(0.34, 0.42) * (1 - root.e(0.92, 0.97))
                        readonly property real red: root.pop(0.56, 0.64) * (1 - root.e(0.92, 0.97))
                        Repeater {
                            model: 10
                            delegate: Tile { required property int index; x: root.gx(index); y: root.gy(index); tint: root.kinds[index]; label: root.names[index]
                                             selected: (index === 2 || index === 7) && root.t > 0.12 && root.t < 0.5 }
                        }
                        // The dots on the tagged files.
                        Repeater {
                            model: [2, 7]
                            delegate: Row {
                                required property int modelData
                                x: root.gx(modelData) + 2; y: root.gy(modelData) - 2
                                spacing: -3
                                Rectangle { width: 10; height: 10; radius: 5; color: Theme.tag("red"); border.width: 1.5; border.color: Theme.pane
                                            visible: tagScene.red > 0.01 && parent.modelData === 2; scale: tagScene.red }
                                Rectangle { width: 10; height: 10; radius: 5; color: Theme.tag("blue"); border.width: 1.5; border.color: Theme.pane
                                            visible: tagScene.blue > 0.01; scale: tagScene.blue }
                            }
                        }
                        // The item menu's row of colour dots.
                        Rectangle {
                            x: root.gx(7) + 24; y: root.gy(7) - 30; width: 124; height: 26; radius: 8
                            opacity: tagScene.menu
                            color: Theme.card; border.color: Theme.line
                            Row {
                                anchors.centerIn: parent
                                spacing: 4
                                Repeater {
                                    model: ["red", "orange", "yellow", "green", "blue", "purple", "grey"]
                                    delegate: Rectangle {
                                        required property string modelData
                                        width: 13; height: 13; radius: 6.5
                                        color: Theme.tag(modelData)
                                        border.width: modelData === "blue" && root.t > 0.28 ? 2 : 0
                                        border.color: Theme.alpha(Theme.ink, 0.3)
                                    }
                                }
                            }
                        }
                        Pointer {
                            x: root.t < 0.4 ? root.mix(250, root.gx(7) + 26, root.e(0.04, 0.14)) : root.mix(root.gx(7) + 100, root.gx(2) + 26, root.e(0.44, 0.52))
                            y: root.t < 0.4 ? root.mix(150, root.gy(7) + 30, root.e(0.04, 0.14)) : root.mix(root.gy(7) - 18, root.gy(2) + 30, root.e(0.44, 0.52))
                            press: root.pulse(0.15, 0.17, 0.18, 0.2) + root.pulse(0.3, 0.32, 0.33, 0.35) + root.pulse(0.54, 0.56, 0.57, 0.59)
                            opacity: 1 - root.e(0.7, 0.76)
                        }
                    }
                }

                // ---- Previous versions (P13) ----------------------------------
                Loader {
                    anchors.fill: parent
                    active: root.tip === "versions"
                    sourceComponent: Item {
                        id: verScene
                        anchors.fill: parent
                        readonly property real open: root.e(0.1, 0.18) * (1 - root.e(0.9, 0.96))
                        // 0 on General, 1 on Versions.
                        readonly property real tab: root.e(0.24, 0.28)
                        readonly property real restored: root.e(0.54, 0.6)
                        Repeater {
                            model: 10
                            delegate: Tile { required property int index; x: root.gx(index); y: root.gy(index); tint: root.kinds[index]; label: root.names[index]
                                             selected: index === 7 && root.t > 0.04 }
                        }
                        Rectangle { anchors.fill: parent; color: Theme.scrim(0.25 * verScene.open) }
                        Rectangle {
                            width: 226; height: 150; radius: 10
                            anchors.horizontalCenter: parent.horizontalCenter
                            y: 14 - 8 * (1 - verScene.open)
                            opacity: verScene.open
                            scale: 0.94 + 0.06 * verScene.open
                            color: Theme.card; border.color: Theme.line
                            // General | Versions
                            Rectangle {
                                x: 48; y: 10; width: 130; height: 18; radius: 6; color: Theme.sunken
                                Rectangle { x: 2 + 63 * verScene.tab; y: 2; width: 63; height: 14; radius: 5; color: Theme.card
                                            border.color: Theme.alpha(Theme.accent, 0.4 * verScene.tab) }
                                Rectangle { x: 18; y: 7; width: 30; height: 4; radius: 2; color: Theme.alpha(Theme.ink, 0.3) }
                                Rectangle { x: 82; y: 7; width: 32; height: 4; radius: 2; color: Theme.alpha(Theme.ink, 0.3 + 0.2 * verScene.tab) }
                            }
                            // The earlier copies, newest first.
                            Repeater {
                                model: 3
                                delegate: Rectangle {
                                    required property int index
                                    x: 10; y: 38 + index * 34; width: parent.width - 20; height: 28; radius: 7
                                    opacity: root.e(0.3 + index * 0.04, 0.36 + index * 0.04)
                                    color: index === 1 ? Theme.alpha(Theme.accent, 0.18 * verScene.restored) : Theme.sunken
                                    Icon { x: 7; anchors.verticalCenter: parent.verticalCenter; name: "history"; size: 11; color: Theme.faint }
                                    Rectangle { x: 26; y: 8; width: [74, 62, 80][index]; height: 4; radius: 2; color: Theme.alpha(Theme.ink, 0.4) }
                                    Rectangle { x: 26; y: 16; width: [40, 46, 36][index]; height: 3; radius: 1.5; color: Theme.alpha(Theme.ink, 0.18) }
                                    // Restore
                                    Rectangle {
                                        anchors.right: parent.right; anchors.rightMargin: 6; anchors.verticalCenter: parent.verticalCenter
                                        width: 44; height: 16; radius: 8
                                        color: index === 1 && verScene.restored > 0 ? Theme.alpha(Theme.accent, 0.3 + 0.5 * verScene.restored) : Theme.alpha(Theme.ink, 0.08)
                                        Icon { anchors.centerIn: parent; name: index === 1 && verScene.restored > 0.5 ? "check" : "undo"; size: 9
                                               color: index === 1 && verScene.restored > 0.5 ? Theme.accentText : Theme.faint }
                                    }
                                }
                            }
                        }
                        Pointer {
                            x: root.t < 0.3 ? root.mix(260, 182, root.e(0.18, 0.24)) : root.mix(182, 236, root.e(0.42, 0.5))
                            y: root.t < 0.3 ? root.mix(150, 30, root.e(0.18, 0.24)) : root.mix(30, 92, root.e(0.42, 0.5))
                            press: root.pulse(0.24, 0.26, 0.27, 0.29) + root.pulse(0.52, 0.54, 0.55, 0.57)
                            opacity: root.e(0.14, 0.18) * (1 - root.e(0.72, 0.78))
                        }
                    }
                }

                // ---- Plain-language search (P13) -------------------------------
                Loader {
                    anchors.fill: parent
                    active: root.tip === "plain-search"
                    sourceComponent: Item {
                        id: plainScene
                        anchors.fill: parent
                        readonly property real open: root.e(0.08, 0.16) * (1 - root.e(0.86, 0.94))
                        readonly property string query: p.t("pdf from last week over 1 MB")
                        Repeater {
                            model: 10
                            delegate: Tile { required property int index; x: root.gx(index); y: root.gy(index); tint: root.kinds[index]; label: root.names[index] }
                        }
                        Rectangle { anchors.fill: parent; color: Theme.scrim(0.25 * plainScene.open) }
                        Rectangle {
                            width: 250; height: 146; radius: 10
                            anchors.horizontalCenter: parent.horizontalCenter
                            y: 12 - 8 * (1 - plainScene.open)
                            opacity: plainScene.open
                            scale: 0.94 + 0.06 * plainScene.open
                            color: Theme.card; border.color: Theme.line
                            Rectangle {
                                x: 10; y: 10; width: parent.width - 20; height: 24; radius: 7
                                color: Theme.sunken; clip: true
                                Icon { x: 7; anchors.verticalCenter: parent.verticalCenter; name: "search"; size: 11; color: Theme.faint }
                                Text {
                                    id: plainTyped
                                    x: 24; anchors.verticalCenter: parent.verticalCenter
                                    text: plainScene.query.substring(0, Math.round(root.seg(0.18, 0.42) * plainScene.query.length))
                                    color: Theme.ink; font.pixelSize: 11
                                }
                                Rectangle { x: plainTyped.x + plainTyped.implicitWidth + 1; anchors.verticalCenter: parent.verticalCenter
                                            width: 1.2; height: 12; color: Theme.accent
                                            visible: Math.floor(root.t * 40) % 2 === 0 }
                            }
                            // What was understood: kind, date, size.
                            Row {
                                x: 10; y: 42; spacing: 6
                                Repeater {
                                    model: ["pdf", "history", "gauge"]
                                    delegate: Rectangle {
                                        required property string modelData
                                        required property int index
                                        width: 46; height: 18; radius: 9
                                        color: Theme.alpha(Theme.accent, 0.2); border.color: Theme.alpha(Theme.accent, 0.45)
                                        scale: root.pop(0.46 + index * 0.05, 0.54 + index * 0.05)
                                        Icon { x: 6; anchors.verticalCenter: parent.verticalCenter; name: parent.modelData; size: 9; color: Theme.accentText }
                                        Rectangle { x: 19; y: 7; width: 20; height: 4; radius: 2; color: Theme.alpha(Theme.ink, 0.35) }
                                    }
                                }
                            }
                            Repeater {
                                model: 3
                                delegate: Rectangle {
                                    required property int index
                                    x: 10; y: 68 + index * 24; width: parent.width - 20; height: 20; radius: 6
                                    opacity: root.e(0.62 + index * 0.04, 0.68 + index * 0.04)
                                    color: index === 0 ? Theme.alpha(Theme.accent, 0.16) : "transparent"
                                    Rectangle { x: 6; y: 4; width: 12; height: 12; radius: 3; color: Theme.kindBase.pdfs }
                                    Rectangle { x: 24; y: 5; width: [96, 78, 88][index]; height: 4; radius: 2; color: Theme.alpha(Theme.ink, 0.4) }
                                    Rectangle { x: 24; y: 12; width: [50, 58, 44][index]; height: 3; radius: 1.5; color: Theme.alpha(Theme.ink, 0.18) }
                                }
                            }
                        }
                    }
                }

                // ---- AI assistant gate (P13) -----------------------------------
                Loader {
                    anchors.fill: parent
                    active: root.tip === "assistants"
                    sourceComponent: Item {
                        id: gateScene
                        anchors.fill: parent
                        readonly property real reach: root.e(0.08, 0.2)
                        readonly property real refused: root.pulse(0.22, 0.25, 0.3, 0.34)
                        readonly property real plan: root.e(0.36, 0.42) * (1 - root.e(0.58, 0.62))
                        readonly property real moved: root.e(0.64, 0.76) * (1 - root.e(0.92, 0.97))
                        // The assistant, outside the folders.
                        Rectangle {
                            x: 14; y: 64; width: 38; height: 38; radius: 19
                            color: Theme.alpha(Theme.accent, 0.18); border.color: Theme.alpha(Theme.accent, 0.5)
                            scale: 1 + 0.08 * root.pulse(0.04, 0.08, 0.1, 0.14)
                            Icon { anchors.centerIn: parent; name: "agent"; size: 18; color: Theme.accentText }
                        }
                        // Its one door: a line to the shared folder.
                        Rectangle { x: 54; y: 82; height: 2; radius: 1; width: 86 * gateScene.reach; color: Theme.alpha(Theme.accent, 0.6) }
                        // The shared folder, with an accent ring.
                        Rectangle { x: 136; y: 46; width: 64; height: 70; radius: 10; color: "transparent"
                                    border.color: Theme.alpha(Theme.accent, 0.6 * gateScene.reach); border.width: 2 }
                        Tile { x: 148; y: 58; folder: true; tint: Theme.folderDeep; label: root.folderNames[5]; scale: 1 + 0.12 * root.pulse(0.72, 0.75, 0.78, 0.82) }
                        // A secret folder: locked, and it shakes when asked for.
                        Tile { x: 230; y: 20; folder: true; tint: Theme.alpha(Theme.ink, 0.25)
                               transform: Translate { x: 3 * Math.sin(root.t * 260) * gateScene.refused } }
                        Icon { x: 244; y: 36; name: "lock"; size: 12; color: Theme.faint }
                        Tile { x: 230; y: 100; tint: root.kinds[0]; label: root.names[0]; opacity: 1 - gateScene.moved
                               visible: gateScene.moved < 0.99 }
                        // The file on its way into the shared folder.
                        Tile { x: root.mix(230, 150, gateScene.moved); y: root.mix(100, 62, gateScene.moved)
                               scale: 1 - 0.5 * gateScene.moved; tint: root.kinds[0]; label: root.names[0]
                               visible: gateScene.moved > 0.01 && gateScene.moved < 0.97 }
                        // The plan, waiting for Approve.
                        Rectangle { anchors.fill: parent; color: Theme.scrim(0.25 * gateScene.plan) }
                        Rectangle {
                            width: 190; height: 104; radius: 10
                            anchors.horizontalCenter: parent.horizontalCenter
                            y: 34 - 8 * (1 - gateScene.plan)
                            opacity: gateScene.plan
                            scale: 0.94 + 0.06 * gateScene.plan
                            visible: gateScene.plan > 0.01
                            color: Theme.card; border.color: Theme.line
                            Icon { x: 12; y: 12; name: "shield"; size: 12; color: Theme.accentText }
                            Rectangle { x: 30; y: 15; width: 90; height: 5; radius: 2.5; color: Theme.alpha(Theme.ink, 0.45) }
                            Repeater {
                                model: 2
                                delegate: Rectangle {
                                    required property int index
                                    x: 12; y: 34 + index * 16; width: [130, 110][index]; height: 4; radius: 2; color: Theme.alpha(Theme.ink, 0.25)
                                }
                            }
                            Rectangle { x: 54; y: 74; width: 56; height: 20; radius: 10; color: Theme.alpha(Theme.ink, 0.08) }
                            Rectangle {
                                x: 118; y: 74; width: 60; height: 20; radius: 10
                                color: Theme.alpha(Theme.accent, 0.5 + 0.4 * root.pulse(0.54, 0.55, 0.57, 0.6))
                                Icon { anchors.centerIn: parent; name: "check"; size: 10; color: Theme.accentText }
                            }
                        }
                        Pointer {
                            x: root.mix(280, 200, root.e(0.42, 0.52)); y: root.mix(170, 118, root.e(0.42, 0.52))
                            press: root.pulse(0.53, 0.55, 0.56, 0.58)
                            opacity: root.e(0.4, 0.43) * (1 - root.e(0.62, 0.66))
                        }
                    }
                }
            }

            // The Undo scene's file, on its way to the Trash and back (it
            // leaves the content area, so it is drawn over the whole window).
            Tile {
                // 0 at its place, 1 in the Trash.
                readonly property real k: root.e(0.26, 0.4) * (1 - root.e(0.56, 0.7))
                visible: root.tip === "undo"
                x: root.mix(78 + root.gx(2), 2, k)
                y: root.mix(30 + root.gy(2), 166, k) - 46 * Math.sin(Math.PI * k)
                scale: 1 - 0.75 * k
                opacity: k > 0.95 ? 0 : 1
                tint: root.kinds[2]; label: root.names[2]
                selected: root.t > 0.16 && root.t < 0.27 || root.t > 0.7 && root.t < 0.92
            }

            // The keyboard scene's focus ring: the sidebar, then the toolbar,
            // then the files, one arrow press at a time.
            Rectangle {
                readonly property var at: root.t < 0.3 ? [6, 40, 66, 17]
                                        : root.t < 0.46 ? [86, 8, 34, 14]
                                        : [78 + root.gx(root.keyAt) - 4, 30 + root.gy(root.keyAt) - 4, 48, 56]
                visible: root.tip === "keyboard" && root.t > 0.08 && root.t < 0.96
                x: at[0] - 2; y: at[1] - 2; width: at[2] + 4; height: at[3] + 4; radius: 7
                color: "transparent"; border.color: Theme.accent; border.width: 2
                Behavior on x { enabled: Theme.motion; NumberAnimation { duration: 180; easing.type: Easing.OutCubic } }
                Behavior on y { enabled: Theme.motion; NumberAnimation { duration: 180; easing.type: Easing.OutCubic } }
                Behavior on width { enabled: Theme.motion; NumberAnimation { duration: 180; easing.type: Easing.OutCubic } }
                Behavior on height { enabled: Theme.motion; NumberAnimation { duration: 180; easing.type: Easing.OutCubic } }
            }

            // Pointers that cross from the content to the sidebar.
            Pointer {
                visible: root.tip === "starred"
                x: root.t < 0.4 ? root.mix(330, 78 + root.gx(1) + 26, root.e(0.04, 0.16)) : root.mix(78 + root.gx(1) + 26, 60, root.e(0.48, 0.6))
                y: root.t < 0.4 ? root.mix(190, 30 + root.gy(1) + 30, root.e(0.04, 0.16)) : root.mix(30 + root.gy(1) + 30, 30, root.e(0.48, 0.6))
                press: root.pulse(0.17, 0.19, 0.2, 0.23) + root.pulse(0.6, 0.62, 0.63, 0.66)
                opacity: 1 - root.e(0.74, 0.8)
            }
            Pointer {
                visible: root.tip === "dual-pane"
                x: root.mix(300, 78 + 16 + 28, root.e(0.26, 0.32)); y: root.mix(190, 30 + 14 + 32, root.e(0.26, 0.32))
                press: root.pulse(0.32, 0.34, 0.35, 0.38)
                opacity: root.e(0.24, 0.27) * (1 - root.e(0.4, 0.44))
            }
        }
    }

    // The keys of the moment, under the window.
    Item {
        anchors.horizontalCenter: stage.horizontalCenter
        y: stage.y + stage.height * (1 + stage.scale) / 2 - 17
        width: 1; height: 34
        KeyHint { anchors.horizontalCenter: parent.horizontalCenter
                  visible: root.tip === "tabs" && show > 0.01; keys: ["Ctrl", "T"]; show: root.pulse(0.08, 0.12, 0.26, 0.3) }
        KeyHint { anchors.horizontalCenter: parent.horizontalCenter
                  visible: root.tip === "tabs" && show > 0.01; keys: ["Ctrl", "Tab"]; show: root.pulse(0.54, 0.58, 0.68, 0.72) }
        KeyHint { anchors.horizontalCenter: parent.horizontalCenter
                  visible: root.tip === "tabs" && show > 0.01; keys: ["Ctrl", "W"]; show: root.pulse(0.8, 0.84, 0.94, 0.98) }
        KeyHint { anchors.horizontalCenter: parent.horizontalCenter
                  visible: root.tip === "dual-pane" && show > 0.01; keys: ["F3"]; show: root.pulse(0.06, 0.1, 0.2, 0.24) }
        KeyHint { anchors.horizontalCenter: parent.horizontalCenter
                  visible: root.tip === "dual-pane" && show > 0.01; keys: ["F5"]; show: root.pulse(0.4, 0.44, 0.58, 0.62) }
        KeyHint { anchors.horizontalCenter: parent.horizontalCenter
                  visible: root.tip === "find" && show > 0.01; keys: ["Ctrl", "K"]; show: root.pulse(0.04, 0.08, 0.16, 0.2) }
        KeyHint { anchors.horizontalCenter: parent.horizontalCenter
                  visible: root.tip === "find" && show > 0.01; keys: ["Enter"]; show: root.pulse(0.58, 0.62, 0.7, 0.74) }
        KeyHint { anchors.horizontalCenter: parent.horizontalCenter
                  visible: root.tip === "tidy" && show > 0.01; keys: ["Ctrl", "Shift", "O"]; show: root.pulse(0.08, 0.12, 0.24, 0.28) }
        KeyHint { anchors.horizontalCenter: parent.horizontalCenter
                  visible: root.tip === "tidy" && show > 0.01; keys: ["Ctrl", "Z"]; show: root.pulse(0.7, 0.74, 0.84, 0.88) }
        KeyHint { anchors.horizontalCenter: parent.horizontalCenter
                  visible: root.tip === "peek" && show > 0.01; keys: ["Space"]; show: root.pulse(0.26, 0.3, 0.36, 0.4) + root.pulse(0.68, 0.72, 0.78, 0.82) }
        KeyHint { anchors.horizontalCenter: parent.horizontalCenter
                  visible: root.tip === "undo" && show > 0.01; keys: ["Delete"]; show: root.pulse(0.2, 0.24, 0.32, 0.36) }
        KeyHint { anchors.horizontalCenter: parent.horizontalCenter
                  visible: root.tip === "undo" && show > 0.01; keys: ["Ctrl", "Z"]; show: root.pulse(0.5, 0.54, 0.66, 0.7) }
        KeyHint { anchors.horizontalCenter: parent.horizontalCenter
                  visible: root.tip === "starred" && show > 0.01; keys: ["Ctrl", "D"]; show: root.pulse(0.22, 0.26, 0.36, 0.4) }
        KeyHint { anchors.horizontalCenter: parent.horizontalCenter
                  visible: root.tip === "clean" && show > 0.01; keys: ["Ctrl", "Shift", "K"]; show: root.pulse(0.02, 0.06, 0.12, 0.16) }
        KeyHint { anchors.horizontalCenter: parent.horizontalCenter
                  visible: root.tip === "shelf" && show > 0.01; keys: ["Ctrl", "Alt", "Space"]; show: root.pulse(0.02, 0.06, 0.14, 0.18) }
        KeyHint { anchors.horizontalCenter: parent.horizontalCenter
                  visible: root.tip === "palette" && show > 0.01; keys: ["Ctrl", "P"]; show: root.pulse(0.04, 0.08, 0.16, 0.2) }
        KeyHint { anchors.horizontalCenter: parent.horizontalCenter
                  visible: root.tip === "palette" && show > 0.01; keys: ["Enter"]; show: root.pulse(0.54, 0.58, 0.66, 0.7) }
        KeyHint { anchors.horizontalCenter: parent.horizontalCenter
                  visible: root.tip === "columns" && show > 0.01; keys: ["Ctrl", "3"]; show: root.pulse(0.04, 0.08, 0.16, 0.2) }
        KeyHint { anchors.horizontalCenter: parent.horizontalCenter
                  visible: root.tip === "columns" && show > 0.01; keys: ["→"]; show: root.pulse(0.6, 0.64, 0.74, 0.78) }
        KeyHint { anchors.horizontalCenter: parent.horizontalCenter
                  visible: root.tip === "select" && show > 0.01; keys: ["Ctrl", "Shift", "S"]; show: root.pulse(0.02, 0.06, 0.12, 0.16) }
        KeyHint { anchors.horizontalCenter: parent.horizontalCenter
                  visible: root.tip === "select" && show > 0.01; keys: ["Ctrl", "Shift", "I"]; show: root.pulse(0.62, 0.66, 0.76, 0.8) }
        KeyHint { anchors.horizontalCenter: parent.horizontalCenter
                  visible: root.tip === "versions" && show > 0.01; keys: ["Alt", "Enter"]; show: root.pulse(0.02, 0.06, 0.12, 0.16) }
        KeyHint { anchors.horizontalCenter: parent.horizontalCenter
                  visible: root.tip === "plain-search" && show > 0.01; keys: ["Ctrl", "K"]; show: root.pulse(0.02, 0.06, 0.12, 0.16) }
        KeyHint { anchors.horizontalCenter: parent.horizontalCenter
                  visible: root.tip === "keyboard" && show > 0.01; keys: ["F6"]; show: root.pulse(0.08, 0.11, 0.2, 0.24) + root.pulse(0.3, 0.33, 0.4, 0.44) }
        KeyHint { anchors.horizontalCenter: parent.horizontalCenter
                  visible: root.tip === "keyboard" && show > 0.01; keys: ["F6"]; show: root.pulse(0.46, 0.49, 0.54, 0.57) }
        KeyHint { anchors.horizontalCenter: parent.horizontalCenter
                  visible: root.tip === "keyboard" && show > 0.01; keys: ["→"]; show: root.pulse(0.62, 0.64, 0.68, 0.7) + root.pulse(0.74, 0.76, 0.79, 0.81) }
        KeyHint { anchors.horizontalCenter: parent.horizontalCenter
                  visible: root.tip === "keyboard" && show > 0.01; keys: ["Enter"]; show: root.pulse(0.83, 0.86, 0.92, 0.95) }
    }
}
