// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

// The wheel: a ring of petals around a centre, opened at a point over its
// parent. The petals and their angles come from PivotHost.wheel() (Rust,
// wheel.rs); this file draws them and handles pointer and keys.
//
//   wheel.open(host.wheel(urisJson, rtl), x, y)
//   onChosen: (id) => …    onCancelled: …
//
// Rules: docs/tangerine-integration/ui-ux-integration.md, "The wheel".
import QtQuick
import QtQuick.Shapes

Item {
    id: wheel

    required property QtObject theme
    property var model: ({ petals: [], more: [], centre: "" })
    property int current: 0
    property bool showingMore: false
    readonly property var petals: model.petals || []
    readonly property var moreList: model.more || []
    readonly property bool shown: visible && opacity > 0

    signal chosen(string id)
    signal cancelled()
    // Files dragged onto a petal (the wheel opened during a drag): run `id`
    // on them. A drop anywhere else on the wheel cancels.
    signal dropped(string id, var uris)

    function urisOf(drop) {
        const out = []
        for (let i = 0; i < drop.urls.length; i++)
            out.push(String(drop.urls[i]))
        return out
    }
    function dropOn(id, drop) {
        if (!drop.hasUrls)
            return
        drop.accept(Qt.CopyAction)
        close()
        dropped(id, urisOf(drop))
    }

    // Icons above the labels, for the tools wheel (P5). The host turns an
    // icon name from the model into a URL; the conversion wheel shows text.
    property bool iconsShown: false
    // What screen readers call the wheel.
    property string title: qsTr("Convert and edit")
    property var iconSource: (name) => ""
    // The centre is a hole: what lies under the wheel (often the file
    // itself) shows through. Its pill reads the size, or the file count, and
    // the choice's name while a wedge is pointed at or picked by key.
    property bool engaged: false

    // Sizes grow with the text, so labels never clip: each wedge is at least
    // as wide as the longest label, and as deep as its icon and label. The
    // outer radius is about 160 px at text scale 1 with eight petals.
    // Labels are capitals, bold and spaced out: large on the conversion
    // wheel, smaller under an icon on the tools wheel.
    readonly property real labelPx: iconsShown ? theme.smallPx : theme.bodyPx * 1.2
    readonly property real labelSpacing: 0.6
    FontMetrics {
        id: labelMetrics
        font.family: wheel.theme.family
        font.pixelSize: wheel.labelPx
        font.weight: Font.Bold
    }
    readonly property real labelWidth: {
        let w = 0
        for (let i = 0; i < petals.length; i++) {
            const t = String(petals[i].label).toUpperCase()
            w = Math.max(w, labelMetrics.advanceWidth(t) + t.length * labelSpacing)
        }
        return w
    }
    readonly property real iconSize: 24 * theme.textScale
    readonly property real gutter: 8
    readonly property real rim: 12
    readonly property real span: 2 * Math.PI / Math.max(1, petals.length)
    readonly property real depth: Math.max(66 * theme.textScale,
        labelMetrics.height + (iconsShown ? iconSize + 6 : 0) + 32)
    readonly property real hubRadius: {
        const base = 60 * theme.textScale
        if (petals.length < 2)
            return base
        // The middle of the wedge must hold the label and its padding.
        const chord = labelWidth + 24 + gutter
        const middle = chord / (2 * Math.sin(Math.min(span, Math.PI) / 2))
        return Math.max(base, middle - depth / 2 - gutter)
    }
    readonly property real innerRadius: hubRadius + gutter
    readonly property real ringRadius: innerRadius + depth / 2
    readonly property real petalRadius: innerRadius + depth
    readonly property real outerRadius: petalRadius + rim
    // The height of a row in the "More" list.
    readonly property real petalHeight: Math.max(44, 40 * theme.textScale)

    // The petal under a point of the ring, or -1 (the hole, the rim, outside).
    function petalAt(x, y) {
        const c = ring.width / 2
        const r = Math.hypot(x - c, y - c)
        if (r < innerRadius || r > petalRadius || !petals.length)
            return -1
        const a = Math.atan2(y - c, x - c)
        let best = -1, bestGap = 7
        for (let i = 0; i < petals.length; i++) {
            let gap = Math.abs(a - petals[i].angle * Math.PI / 180) % (2 * Math.PI)
            gap = Math.min(gap, 2 * Math.PI - gap)
            if (gap < bestGap) { best = i; bestGap = gap }
        }
        return best
    }
    // A wedge with rounded corners, as SVG path data, centred on `mid`
    // (radians). The gutter between wedges keeps the same width all along.
    function wedge(mid) {
        const c = ring.width / 2, ri = innerRadius, ro = petalRadius
        const half = span / 2
        // Corners as round as the wedge allows, like soft petals.
        const rc = Math.min(18, depth / 3.2)
        const pt = (r, a) => (c + r * Math.cos(a)).toFixed(2) + " " + (c + r * Math.sin(a)).toFixed(2)
        if (petals.length < 2)
            return "M " + pt(ro, 0) + " A " + ro + " " + ro + " 0 1 1 " + pt(ro, Math.PI)
                 + " A " + ro + " " + ro + " 0 1 1 " + pt(ro, 0) + " Z M " + pt(ri, 0)
                 + " A " + ri + " " + ri + " 0 1 0 " + pt(ri, Math.PI)
                 + " A " + ri + " " + ri + " 0 1 0 " + pt(ri, 0) + " Z"
        const edge = (r, side) => mid + side * (half - Math.asin(Math.min(1, gutter / 2 / r)))
        const dOut = rc / ro, dIn = rc / ri
        const bigOut = edge(ro, 1) - edge(ro, -1) - 2 * dOut > Math.PI ? 1 : 0
        const bigIn = edge(ri, 1) - edge(ri, -1) - 2 * dIn > Math.PI ? 1 : 0
        return "M " + pt(ro - rc, edge(ro - rc, -1))
             + " Q " + pt(ro, edge(ro, -1)) + " " + pt(ro, edge(ro, -1) + dOut)
             + " A " + ro + " " + ro + " 0 " + bigOut + " 1 " + pt(ro, edge(ro, 1) - dOut)
             + " Q " + pt(ro, edge(ro, 1)) + " " + pt(ro - rc, edge(ro - rc, 1))
             + " L " + pt(ri + rc, edge(ri + rc, 1))
             + " Q " + pt(ri, edge(ri, 1)) + " " + pt(ri, edge(ri, 1) - dIn)
             + " A " + ri + " " + ri + " 0 " + bigIn + " 0 " + pt(ri, edge(ri, -1) + dIn)
             + " Q " + pt(ri, edge(ri, -1)) + " " + pt(ri + rc, edge(ri + rc, -1))
             + " Z"
    }

    // The wheel's centre, kept so the whole ring stays inside the parent.
    property real cx: 0
    property real cy: 0

    anchors.fill: parent
    visible: false
    opacity: 0
    focus: visible

    Accessible.role: Accessible.PopupMenu
    Accessible.name: title

    function open(json, x, y) {
        const m = typeof json === "string" ? JSON.parse(json) : json
        if (!m || m.error || !(m.petals && m.petals.length))
            return false
        model = m
        current = 0
        showingMore = false
        engaged = false
        cx = Math.max(outerRadius, Math.min(width - outerRadius, x))
        cy = Math.max(outerRadius, Math.min(height - outerRadius, y))
        visible = true
        opener.restart()
        forceActiveFocus()
        return true
    }

    function close() {
        closer.restart()
    }

    function choose(index) {
        const p = petals[index]
        if (!p)
            return
        if (p.id === "more") {
            showingMore = true
            current = 0
            return
        }
        close()
        chosen(p.id)
    }

    function chooseMore(index) {
        const p = moreList[index]
        if (!p)
            return
        close()
        chosen(p.id)
    }

    function cancel() {
        if (showingMore) {
            showingMore = false
            current = petals.length - 1
            return
        }
        close()
        cancelled()
    }

    function step(delta) {
        const n = showingMore ? moreList.length : petals.length
        if (n > 0)
            current = (current + delta + n) % n
        engaged = true
    }

    // In right-to-left layouts the petals run counter-clockwise, so the key
    // that moves "forward" swaps too.
    readonly property bool rtl: Qt.application.layoutDirection === Qt.RightToLeft
    Keys.onPressed: (event) => {
        const forward = rtl ? Qt.Key_Left : Qt.Key_Right
        const back = rtl ? Qt.Key_Right : Qt.Key_Left
        if (event.key === forward || event.key === Qt.Key_Down || event.key === Qt.Key_Tab) step(1)
        else if (event.key === back || event.key === Qt.Key_Up || event.key === Qt.Key_Backtab) step(-1)
        else if (event.key === Qt.Key_Home) { current = 0; engaged = true }
        else if (event.key === Qt.Key_End) { current = (showingMore ? moreList.length : petals.length) - 1; engaged = true }
        else if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter || event.key === Qt.Key_Space)
            showingMore ? chooseMore(current) : choose(current)
        else if (event.key === Qt.Key_Escape) cancel()
        else return
        event.accepted = true
    }

    // Open: scale and fade; with motion off, fade only and quicker.
    ParallelAnimation {
        id: opener
        NumberAnimation { target: wheel; property: "opacity"; from: 0; to: 1
                          duration: wheel.theme.motion ? wheel.theme.duration : 80 }
        NumberAnimation { target: ring; property: "scale"; from: wheel.theme.motion ? 0.85 : 1; to: 1
                          duration: wheel.theme.motion ? wheel.theme.duration : 0; easing.type: Easing.OutCubic }
    }
    SequentialAnimation {
        id: closer
        NumberAnimation { target: wheel; property: "opacity"; to: 0
                          duration: wheel.theme.motion ? 90 : 60 }
        ScriptAction { script: wheel.visible = false }
    }

    // A click outside the ring, in the gap or in the hole, cancels.
    MouseArea {
        anchors.fill: parent
        onClicked: wheel.cancel()
    }
    // So does a drop there: the files stay where they were.
    DropArea {
        anchors.fill: parent
        keys: ["text/uri-list"]
        onDropped: (drop) => { drop.accept(Qt.IgnoreAction); wheel.cancel() }
    }
    // Dragging onto "More" and holding opens the list, so its entries can
    // take the drop too.
    Timer {
        id: moreHold
        interval: 600
        onTriggered: { wheel.showingMore = true; wheel.current = 0 }
    }

    Item {
        id: ring
        x: wheel.cx - width / 2
        y: wheel.cy - height / 2
        width: wheel.outerRadius * 2
        height: width


        // The wedges: drawn first, so the labels and the hub sit above them.
        // One multisampled layer smooths their edges (Qt 6.4 has no curve
        // renderer for shapes).
        Item {
            anchors.fill: parent
            layer.enabled: true
            layer.samples: 4
            // The rim: a ring, so the hole stays open.
            Shape {
                anchors.fill: parent
                ShapePath {
                    fillColor: wheel.theme.surfaceRaised
                    strokeColor: wheel.theme.outline
                    strokeWidth: 1
                    fillRule: ShapePath.OddEvenFill
                    PathSvg {
                        path: {
                            const c = ring.width / 2, ro = wheel.outerRadius - 0.5, ri = wheel.hubRadius
                            const circle = (r) => "M " + (c + r) + " " + c + " A " + r + " " + r + " 0 1 1 "
                                + (c - r) + " " + c + " A " + r + " " + r + " 0 1 1 " + (c + r) + " " + c + " Z "
                            return circle(ro) + circle(ri)
                        }
                    }
                }
            }
            Repeater {
                model: wheel.showingMore ? [] : wheel.petals
                delegate: Shape {
                    id: shape
                    required property var modelData
                    required property int index
                    readonly property bool lit: index === wheel.current
                    anchors.fill: parent
                    ShapePath {
                        fillColor: shape.lit ? wheel.theme.accent : wheel.theme.surface
                        // Never colour alone: the lit wedge also gets a heavier outline.
                        strokeColor: shape.lit ? wheel.theme.ink : wheel.theme.outline
                        strokeWidth: shape.lit ? 2 : 1
                        fillRule: ShapePath.OddEvenFill
                        Behavior on fillColor { enabled: wheel.theme.motion; ColorAnimation { duration: 100 } }
                        PathSvg { path: wheel.wedge(shape.modelData.angle * Math.PI / 180) }
                    }
                }
            }
        }

        // One area finds the wedge under the pointer or a drag, since wedges
        // are not rectangles. The hole and the rim cancel.
        MouseArea {
            anchors.fill: parent
            enabled: !wheel.showingMore
            hoverEnabled: true
            onPositionChanged: (mouse) => {
                const i = wheel.petalAt(mouse.x, mouse.y)
                if (i >= 0) wheel.current = i
                wheel.engaged = i >= 0
            }
            onExited: wheel.engaged = false
            onClicked: (mouse) => {
                const i = wheel.petalAt(mouse.x, mouse.y)
                if (i >= 0) wheel.choose(i)
                else wheel.cancel()
            }
        }
        DropArea {
            anchors.fill: parent
            enabled: !wheel.showingMore
            keys: ["text/uri-list"]
            property int over: -1
            onPositionChanged: (drag) => {
                const i = wheel.petalAt(drag.x, drag.y)
                if (i === over)
                    return
                over = i
                moreHold.stop()
                wheel.engaged = i >= 0
                if (i < 0)
                    return
                wheel.current = i
                if (wheel.petals[i].id === "more") moreHold.restart()
            }
            onExited: { over = -1; moreHold.stop() }
            onDropped: (drop) => {
                moreHold.stop()
                const i = wheel.petalAt(drop.x, drop.y)
                over = -1
                if (i < 0) {
                    drop.accept(Qt.IgnoreAction)
                    wheel.cancel()
                } else if (wheel.petals[i].id === "more") {
                    drop.accept(Qt.IgnoreAction)
                    wheel.choose(i)
                } else {
                    wheel.dropOn(wheel.petals[i].id, drop)
                }
            }
        }

        // Each petal's label (and icon), and its entry for screen readers.
        Repeater {
            model: wheel.showingMore ? [] : wheel.petals
            delegate: Item {
                id: petal
                required property var modelData
                required property int index
                readonly property bool lit: index === wheel.current
                readonly property real rad: modelData.angle * Math.PI / 180
                width: Math.max(label.implicitWidth, icon.visible ? icon.width : 0) + 16
                // As deep as the wedge allows, so it grows with the text size.
                height: Math.max(content.implicitHeight + 12, wheel.depth - 12)
                x: ring.width / 2 + Math.cos(rad) * wheel.ringRadius - width / 2
                y: ring.height / 2 + Math.sin(rad) * wheel.ringRadius - height / 2

                Accessible.role: Accessible.MenuItem
                Accessible.name: modelData.name
                Accessible.focusable: true
                Accessible.focused: lit
                Accessible.onPressAction: wheel.choose(index)

                Column {
                    id: content
                    anchors.centerIn: parent
                    spacing: 4
                    // Pivot's own drawing for the operation, else the host's
                    // image for the icon name.
                    Item {
                        id: icon
                        anchors.horizontalCenter: parent.horizontalCenter
                        visible: wheel.iconsShown && (drawn.known || picture.status === Image.Ready)
                        width: wheel.iconSize
                        height: wheel.iconSize
                        PivotIcon {
                            id: drawn
                            name: petal.modelData.id
                            size: wheel.iconSize
                            color: petal.lit ? wheel.theme.accentInk : wheel.theme.ink
                        }
                        Image {
                            id: picture
                            anchors.fill: parent
                            visible: !drawn.known
                            source: wheel.iconsShown && !drawn.known && petal.modelData.icon
                                    ? wheel.iconSource(petal.modelData.icon) : ""
                            sourceSize: Qt.size(wheel.iconSize * 2, wheel.iconSize * 2)
                        }
                    }
                    Text {
                        id: label
                        anchors.horizontalCenter: parent.horizontalCenter
                        text: petal.modelData.label
                        color: petal.lit ? wheel.theme.accentInk : wheel.theme.ink
                        font.pixelSize: wheel.labelPx
                        font.weight: Font.Bold
                        font.capitalization: Font.AllUppercase
                        font.letterSpacing: wheel.labelSpacing
                        font.family: wheel.theme.family
                    }
                }
            }
        }

        // The centre: a hole with one pill across it.
        Rectangle {
            id: pill
            anchors.centerIn: parent
            visible: !wheel.showingMore
            width: Math.min(wheel.hubRadius * 2 - 10,
                            Math.max(wheel.hubRadius * 1.45, pillText.implicitWidth + 32))
            height: pillText.implicitHeight + 18
            radius: height / 2
            color: wheel.theme.surfaceRaised
            border.color: wheel.theme.outline
            Text {
                id: pillText
                objectName: "wheelCentre"
                anchors.centerIn: parent
                width: Math.min(implicitWidth, pill.width - 20)
                horizontalAlignment: Text.AlignHCenter
                elide: Text.ElideRight
                // While a wedge is active, its short label in small capitals
                // ("OPUS"); screen readers hear its full name.
                readonly property var lit: wheel.engaged ? wheel.petals[wheel.current] : null
                text: lit ? lit.label : (wheel.model.centre || "")
                color: wheel.theme.ink
                font.pixelSize: lit ? wheel.theme.smallPx : wheel.theme.bodyPx
                font.weight: lit ? Font.Bold : Font.DemiBold
                font.capitalization: lit ? Font.AllUppercase : Font.MixedCase
                font.letterSpacing: lit ? wheel.labelSpacing : 0
                font.family: wheel.theme.family
                Accessible.role: Accessible.StaticText
                Accessible.name: lit ? lit.name : text
            }
        }

        // "More": the rest as a list in the ring.
        Rectangle {
            visible: wheel.showingMore
            anchors.centerIn: parent
            width: Math.min(ring.width - 24, 260 * wheel.theme.textScale)
            height: Math.min(ring.height - 40, moreColumn.implicitHeight + 16)
            radius: wheel.theme.radius
            color: wheel.theme.surface
            border.color: wheel.theme.outline
            clip: true
            Accessible.role: Accessible.List
            Accessible.name: qsTr("More choices")
            Flickable {
                anchors.fill: parent
                anchors.margins: 8
                contentHeight: moreColumn.implicitHeight
                Column {
                    id: moreColumn
                    width: parent.width
                    spacing: 4
                    Repeater {
                        model: wheel.showingMore ? wheel.moreList : []
                        delegate: Rectangle {
                            required property var modelData
                            required property int index
                            readonly property bool lit: index === wheel.current
                            width: moreColumn.width
                            height: wheel.petalHeight
                            radius: wheel.theme.radiusSmall
                            color: lit ? wheel.theme.accent : "transparent"
                            border.color: lit ? wheel.theme.ink : "transparent"
                            border.width: lit ? 2 : 0
                            Accessible.role: Accessible.MenuItem
                            Accessible.name: modelData.name
                            Accessible.focused: lit
                            Accessible.onPressAction: wheel.chooseMore(index)
                            Text {
                                anchors.verticalCenter: parent.verticalCenter
                                x: 12
                                text: parent.modelData.name
                                color: parent.lit ? wheel.theme.accentInk : wheel.theme.ink
                                font.pixelSize: wheel.theme.bodyPx
                                font.weight: parent.lit ? Font.Bold : Font.Normal
                                font.family: wheel.theme.family
                            }
                            MouseArea {
                                anchors.fill: parent
                                hoverEnabled: true
                                onEntered: wheel.current = parent.index
                                onClicked: wheel.chooseMore(parent.index)
                            }
                            DropArea {
                                anchors.fill: parent
                                keys: ["text/uri-list"]
                                onEntered: wheel.current = parent.index
                                onDropped: (drop) => wheel.dropOn(parent.modelData.id, drop)
                            }
                        }
                    }
                }
            }
        }
    }
}
