// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

// Pivot's own line icons for tools, drawn with QtQuick Shapes so they take
// any colour (light, dark, Stronger contrast) and stay sharp at any text
// size. Keyed by operation id ("tool:compress"), plus a few for Pivot's
// windows ("close", "check"); `known` is false for names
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
        "close": "M6 6l12 12 M18 6L6 18",
        "check": "M5 12.5l4.5 4.5L19 7"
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
