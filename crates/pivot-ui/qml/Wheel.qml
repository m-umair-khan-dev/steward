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

    // Sizes grow with the text, so labels never clip (the outer radius is
    // about 150 px at text scale 1).
    readonly property real ringRadius: 108 * theme.textScale
    readonly property real petalHeight: Math.max(44, 40 * theme.textScale)
    readonly property real outerRadius: ringRadius + petalHeight / 2 + 12

    // The wheel's centre, kept so the whole ring stays inside the parent.
    property real cx: 0
    property real cy: 0

    anchors.fill: parent
    visible: false
    opacity: 0
    focus: visible

    Accessible.role: Accessible.PopupMenu
    Accessible.name: qsTr("Convert and edit")

    function open(json, x, y) {
        const m = typeof json === "string" ? JSON.parse(json) : json
        if (!m || m.error || !(m.petals && m.petals.length))
            return false
        model = m
        current = 0
        showingMore = false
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
    }

    // In right-to-left layouts the petals run counter-clockwise, so the key
    // that moves "forward" swaps too.
    readonly property bool rtl: Qt.application.layoutDirection === Qt.RightToLeft
    Keys.onPressed: (event) => {
        const forward = rtl ? Qt.Key_Left : Qt.Key_Right
        const back = rtl ? Qt.Key_Right : Qt.Key_Left
        if (event.key === forward || event.key === Qt.Key_Down || event.key === Qt.Key_Tab) step(1)
        else if (event.key === back || event.key === Qt.Key_Up || event.key === Qt.Key_Backtab) step(-1)
        else if (event.key === Qt.Key_Home) current = 0
        else if (event.key === Qt.Key_End) current = (showingMore ? moreList.length : petals.length) - 1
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

        Rectangle {
            anchors.fill: parent
            radius: width / 2
            color: wheel.theme.surfaceRaised
            border.color: wheel.theme.outline
            border.width: 1
            opacity: 0.97
        }

        // The centre: the size or file count, then the highlighted choice.
        Rectangle {
            id: hub
            anchors.centerIn: parent
            width: (wheel.ringRadius - wheel.petalHeight / 2 - 8) * 2
            height: width
            radius: width / 2
            color: wheel.theme.surface
            border.color: wheel.theme.outline
            Column {
                anchors.centerIn: parent
                width: parent.width - 16
                spacing: 2
                Text {
                    width: parent.width
                    horizontalAlignment: Text.AlignHCenter
                    text: wheel.model.centre || ""
                    color: wheel.theme.muted
                    font.pixelSize: wheel.theme.smallPx
                    font.family: wheel.theme.family
                    elide: Text.ElideRight
                }
                Text {
                    objectName: "wheelCentre"
                    width: parent.width
                    horizontalAlignment: Text.AlignHCenter
                    wrapMode: Text.Wrap
                    maximumLineCount: 2
                    text: {
                        const list = wheel.showingMore ? wheel.moreList : wheel.petals
                        const p = list[wheel.current]
                        return p ? p.name : ""
                    }
                    color: wheel.theme.onSurface
                    font.pixelSize: wheel.theme.bodyPx
                    font.weight: Font.DemiBold
                    font.family: wheel.theme.family
                    Accessible.role: Accessible.StaticText
                    Accessible.name: text
                }
            }
        }

        Repeater {
            model: wheel.showingMore ? [] : wheel.petals
            delegate: Rectangle {
                id: petal
                required property var modelData
                required property int index
                readonly property bool lit: index === wheel.current
                readonly property real rad: modelData.angle * Math.PI / 180
                width: Math.max(wheel.petalHeight, label.implicitWidth + 28)
                height: wheel.petalHeight
                radius: height / 2
                x: ring.width / 2 + Math.cos(rad) * wheel.ringRadius - width / 2
                y: ring.height / 2 + Math.sin(rad) * wheel.ringRadius - height / 2
                color: lit ? wheel.theme.accent : wheel.theme.surface
                // Never colour alone: the lit petal also gets an outline and weight.
                border.color: lit ? wheel.theme.onSurface : wheel.theme.outline
                border.width: lit ? 2 : 1
                Behavior on color { enabled: wheel.theme.motion; ColorAnimation { duration: 100 } }

                Accessible.role: Accessible.MenuItem
                Accessible.name: modelData.name
                Accessible.focusable: true
                Accessible.focused: lit
                Accessible.onPressAction: wheel.choose(index)

                Text {
                    id: label
                    anchors.centerIn: parent
                    text: petal.modelData.label
                    color: petal.lit ? wheel.theme.onAccent : wheel.theme.onSurface
                    font.pixelSize: Math.max(wheel.theme.bodyPx * 0.9, wheel.theme.bodyPx)
                    font.weight: petal.lit ? Font.Bold : Font.Medium
                    font.family: wheel.theme.family
                }
                MouseArea {
                    anchors.fill: parent
                    hoverEnabled: true
                    onEntered: wheel.current = petal.index
                    onClicked: wheel.choose(petal.index)
                }
                DropArea {
                    anchors.fill: parent
                    keys: ["text/uri-list"]
                    onEntered: {
                        wheel.current = petal.index
                        if (petal.modelData.id === "more") moreHold.restart()
                    }
                    onExited: moreHold.stop()
                    onDropped: (drop) => {
                        moreHold.stop()
                        if (petal.modelData.id === "more") {
                            drop.accept(Qt.IgnoreAction)
                            wheel.choose(petal.index)
                        } else {
                            wheel.dropOn(petal.modelData.id, drop)
                        }
                    }
                }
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
                            border.color: lit ? wheel.theme.onSurface : "transparent"
                            border.width: lit ? 2 : 0
                            Accessible.role: Accessible.MenuItem
                            Accessible.name: modelData.name
                            Accessible.focused: lit
                            Accessible.onPressAction: wheel.chooseMore(index)
                            Text {
                                anchors.verticalCenter: parent.verticalCenter
                                x: 12
                                text: parent.modelData.name
                                color: parent.lit ? wheel.theme.onAccent : wheel.theme.onSurface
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
