// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick

// One of our own line icons (qml/icons), recoloured. With QtQuick.Effects
// (Qt 6.5+) the GPU tints it; on Qt 6.4 the SVG itself is recoloured
// (p.svgicon), which looks the same.
Item {
    id: root
    property string name: "folder"
    property color color: Theme.ink
    property int size: 18
    readonly property real raster: Math.max(2, Screen.devicePixelRatio)

    implicitWidth: size
    implicitHeight: size

    // Arrows that point along the reading direction turn round in a
    // right-to-left language (UX_GUIDELINES T32; Apple HIG, Right to left).
    readonly property bool mirrored: LayoutMirroring.enabled
        && ["back", "forward", "chevron", "undo", "redo"].indexOf(root.name) >= 0
    transform: Scale { origin.x: root.width / 2; xScale: root.mirrored ? -1 : 1 }

    // Qt 6.4: the recoloured SVG. A new colour (a theme or palette change
    // recolours every icon at once) is drawn off the main thread by `next`,
    // and shown when ready, so the window does not stall and nothing
    // flickers. The first picture is drawn at once, so icons do not pop in.
    // No bindings between the two images, and the swap waits until `next`
    // has finished signalling: changing an image's source from inside its
    // own status signal crashes Qt 6.4.
    // `next` is made only for a new colour on Qt 6.4: with QtQuick.Effects
    // the GPU recolours, and most icons never change colour (P14-T84).
    readonly property string want: !root.name ? ""
        : (Theme.effects ? "qrc:/icons/" + root.name + ".svg" : p.svgicon(root.name, root.color.toString()))
    onWantChanged: {
        if (want === "" || Theme.effects || image.source.toString() === "") {
            if (nextLoader.item) nextLoader.item.source = ""
            image.source = want
        } else {
            nextLoader.active = true
            nextLoader.item.source = want
        }
    }
    function swap() {
        const next = nextLoader.item
        if (next && next.status === Image.Ready && next.source.toString() === want) {
            image.source = want   // already drawn: from the cache, at once
            next.source = ""
        }
    }
    Image {
        id: image
        anchors.fill: parent
        // Drawn at the screen's pixel ratio, at least twice the size (P11-T22),
        // so line icons stay crisp on very high-DPI screens too.
        sourceSize: Qt.size(Math.ceil(root.size * root.raster), Math.ceil(root.size * root.raster))
        visible: !Theme.effects
        smooth: true
        Component.onCompleted: source = root.want
    }
    Loader {
        id: nextLoader
        active: false
        sourceComponent: Image {
            visible: false
            asynchronous: true
            sourceSize: image.sourceSize
            onStatusChanged: if (status === Image.Ready) Qt.callLater(root.swap)
        }
    }
    // The tint, from one component the whole window shares (Theme.tintEffect),
    // rather than each icon loading the file again.
    Loader {
        anchors.fill: parent
        active: Theme.effects
        sourceComponent: Theme.tintEffect
        onLoaded: {
            item.source = image
            item.colorizationColor = Qt.binding(() => root.color)
        }
    }
}
