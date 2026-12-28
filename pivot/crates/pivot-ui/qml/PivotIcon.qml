// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

// Pivot's own line icons for tools, drawn with QtQuick Shapes so they take
// any colour (light, dark, Stronger contrast) and stay sharp at any text
// size. Keyed by operation id ("tool:compress"), plus a few for Pivot's
// windows ("close", "check", "undo"); `known` is false for names
// without a drawing, so a host can fall back to its own icon. Paths are on
// a 24-unit grid with round ends, drawn here for Pivot.
import QtQuick
import QtQuick.Shapes

Item {
    id: icon

    property string name: ""
    property color color: "black"
    property real size: 24
    property real stroke: 1.75

    readonly property var drawings: ({
        // Two arrows pressing in on a line: smaller, same kind.
        "tool:compress": "M12 2.5v6.5 M8.5 5.5l3.5 3.5 3.5-3.5 "
                         + "M12 21.5v-6.5 M8.5 18.5l3.5-3.5 3.5 3.5 M4 12h16",
        // A tag with its hole: details attached to a file.
        "tool:metadata": "M3.5 4.5v6.3l9.7 9.7 7.3-7.3-9.7-9.7H4.5a1 1 0 0 0-1 1z "
                         + "M8 7.5a.5.5 0 1 0 0 .01",
        // Arrows out to two corners of a frame: the same picture, a new size.
        "tool:resize": "M4 10V4h6 M4 4l6.5 6.5 M20 14v6h-6 M20 20l-6.5-6.5 "
                       + "M14 4h4a2 2 0 0 1 2 2v4 M10 20H6a2 2 0 0 1-2-2v-4",
        // Two crossing corners: cut a part out.
        "tool:crop": "M7 3v14h14 M3 7h14v14",
        // Scissors: keep one stretch.
        "tool:trim": "M8.5 8.5L20 18 M8.5 15.5L20 6 M9 6a3 3 0 1 1-6 0a3 3 0 1 1 6 0z "
                     + "M9 18a3 3 0 1 1-6 0a3 3 0 1 1 6 0z",
        // Two arrowheads forward: faster or slower.
        "tool:speed": "M4 6l7 6-7 6z M13 6l7 6-7 6z",
        // A speaker, crossed out.
        "tool:mute": "M4 9.5h3.5L12 5.5v13l-4.5-4H4z M16 9.5l5 5 M21 9.5l-5 5",
        // A camera: save frames.
        "tool:snapshots": "M3 8a2 2 0 0 1 2-2h2.5l1.5-2h6l1.5 2H19a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z "
                          + "M15.5 13a3.5 3.5 0 1 1-7 0a3.5 3.5 0 1 1 7 0z",
        "step-back": "M15 6l-6 6 6 6",
        "step-forward": "M9 6l6 6-6 6",
        // A strip parted in two: split.
        "tool:split": "M3 7h7v10H3z M14 7h7v10h-7z M12 4v16",
        // Two clips becoming one.
        "tool:join": "M3 7h7v10H3z M14 7h7v10h-7z M10 12h4",
        "move-up": "M6 15l6-6 6 6",
        "move-down": "M6 9l6 6 6-6",
        // Bars brought to one level.
        "tool:normalize": "M4 18V9 M8 18V5 M12 18v-7 M16 18V7 M20 18v-5 M3 8h18",
        // Two speakers: left and right.
        "tool:channels": "M3 9h3l4-3v12l-4-3H3z M21 9h-3l-4-3v12l4-3h3z",
        // A speech bubble with a bar over it: bleep.
        "tool:bleep": "M4 5h16v10H9l-5 4z M8 10h8",
        // A wave inside a screen.
        "tool:visualizer": "M3 5h18v14H3z M6 12c1.5-4 3-4 4.5 0s3 4 4.5 0 2.5-3 3 0",
        // A page with a folded corner and a picture on it.
        "tool:create-pdf": "M6 3h8l4 4v14H6z M14 3v4h4 M8.5 17l2.5-3 2 2 1.5-1.5L16 17z",
        "tool:collage": "M4 4h7v7H4z M13 4h7v7h-7z M4 13h7v7H4z M13 13h7v7h-7z",
        "tool:merge-pdfs": "M4 3h7l3 3v9H4z M10 9h7l3 3v9H10z",
        "tool:ocr": "M4 8V4h4 M16 4h4v4 M20 16v4h-4 M8 20H4v-4 M8 9h8 M8 12h8 M8 15h5",
        "tool:archive-pdf": "M4 4h16v4H4z M5 8h14v12H5z M10 12h4",
        "tool:redact": "M3 5h18v14H3z M6 10h12v4H6z",
        "tool:organize-pdf": "M4 4h7v9H4z M13 4h7v9h-7z M7 17h10 M14 14.5l3 2.5-3 2.5",
        "tool:split-pdf": "M5 3h8l4 4v5H5z M5 15h12v6H5z M3 13.5h18",
        "turn-left": "M4 8h11a5 5 0 0 1 5 5v7 M8 4L4 8l4 4",
        "turn-right": "M20 8H9a5 5 0 0 0-5 5v7 M16 4l4 4-4 4",
        "flip-horizontal": "M12 3v18 M9 6L3 18h6z M15 6l6 12h-6z",
        "flip-vertical": "M3 12h18 M6 9l12-6v6z M6 15l12 6v-6z",
        "close": "M6 6l12 12 M18 6L6 18",
        "check": "M5 12.5l4.5 4.5L19 7",
        // A curved arrow back: keep what was going to be removed.
        "undo": "M9 14L4 9l5-5 M4 9h10.5a5.5 5.5 0 0 1 0 11H11"
    })
    readonly property string path: drawings[name] || ""
    readonly property bool known: path !== ""

    implicitWidth: size
    implicitHeight: size
    width: size
    height: size
    visible: known
    Accessible.ignored: true

    Item {
        // Multisampled, so diagonals are smooth on Qt 6.4 too.
        anchors.fill: parent
        layer.enabled: icon.known
        layer.samples: 4
        layer.smooth: true
        Shape {
            width: 24
            height: 24
            scale: icon.size / 24
            transformOrigin: Item.TopLeft
            ShapePath {
                strokeColor: icon.color
                strokeWidth: icon.stroke
                fillColor: "transparent"
                capStyle: ShapePath.RoundCap
                joinStyle: ShapePath.RoundJoin
                PathSvg { path: icon.path }
            }
        }
    }
}
