// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

// Pivot inside Steward (PV3): the conversion wheel over the window.
// - Convert… (menu, palette, win.pivot-convert) opens it for the selection.
// - While files are dragged in Steward, a "Convert…" pill shows at the
//   bottom: holding the drag on it opens the wheel above it, and dropping on
//   a format converts. No key is needed, so it works on Wayland, where the
//   compositor keeps key presses during a drag to itself.
// - Where Shift does reach the app during a drag (X11), a Shift tap opens
//   the wheel too: Qt keeps key presses during a drag to itself, so the
//   tap is seen by polling the Shift state while the drag lasts.
// - Tools… (menu, palette, win.pivot-tools) opens the tools wheel: a petal
//   opens that tool's window (PV5), with its options, progress and results.
// - Other programs reach it over D-Bus (Pivot1 at …/steward/Pivot).
// Results are put in place by Steward's ops engine, so Undo removes them.
import QtQuick
import Pivot.Ui
import dev.steward.files

Item {
    id: layer
    anchors.fill: parent

    property var prefs: ({})
    // The URIs being dragged in Steward, "" when no drag runs (Main.qml).
    property string dragging: ""
    readonly property bool enabled_: prefs.pivotEnabled !== false

    // Steward's look under Pivot's token names (appearance.schema.json), so
    // the wheel follows Appearance at once: dark, accent, Stronger contrast,
    // text size, motion.
    QtObject {
        id: stewardTheme
        property bool dark: Theme.dark
        property bool highContrast: Theme.strictContrast
        property color accent: Theme.accentFill
        property color accentInk: Theme.accentInk
        property color surface: Theme.sunken
        property color surfaceRaised: Theme.card
        property color ink: Theme.ink
        property color muted: Theme.muted
        property color outline: Theme.controlEdge
        property color focus: Theme.focusRing
        property color danger: Theme.dangerText
        property color scrim: Theme.dark ? "#99000000" : "#59000000"
        property real textScale: Theme.textScale
        property real bodyPx: Theme.textBody
        property real smallPx: Theme.textCaption
        property string family: Qt.application.font.family
        property real radius: Theme.radiusCard
        property real radiusSmall: Theme.radiusMedium
        property bool motion: Theme.motion
        property int duration: Theme.motion ? 120 : 0
    }

    // Pivot's own colours, light or dark with Steward, for someone who chose
    // them in Preferences › Extensions (PX-T06); else Steward's.
    PivotTheme {
        id: pivotOwn
        dark: Theme.dark
        highContrast: Theme.strictContrast
        textScale: Theme.textScale
        motion: Theme.motion
    }
    readonly property QtObject theme_: prefs.pivotColours === "own" ? pivotOwn : stewardTheme

    function hex(c) {
        const h = v => ("0" + Math.round(v * 255).toString(16)).slice(-2)
        return "#" + h(c.r) + h(c.g) + h(c.b) + (c.a < 1 ? h(c.a) : "")
    }
    // The same look as JSON, for Pivot1 clients and the file other
    // programs read; re-made whenever a token changes.
    readonly property string look: JSON.stringify({
        schema: "pivot.appearance/1", source: "steward",
        dark: stewardTheme.dark, high_contrast: stewardTheme.highContrast,
        colors: {
            accent: hex(stewardTheme.accent), on_accent: hex(stewardTheme.accentInk),
            surface: hex(stewardTheme.surface), surface_raised: hex(stewardTheme.surfaceRaised),
            on_surface: hex(stewardTheme.ink), muted: hex(stewardTheme.muted),
            outline: hex(stewardTheme.outline), focus: hex(stewardTheme.focus),
            danger: hex(stewardTheme.danger), scrim: hex(stewardTheme.scrim)
        },
        text: { family: stewardTheme.family, scale: stewardTheme.textScale,
                body_px: stewardTheme.bodyPx, small_px: stewardTheme.smallPx },
        shape: { radius_px: stewardTheme.radius, radius_small_px: stewardTheme.radiusSmall },
        motion: { enabled: stewardTheme.motion, duration_ms: stewardTheme.duration }
    })
    onLookChanged: host.setHostAppearance(look)
    Component.onCompleted: host.setHostAppearance(look)

    property int token: -1           // a request waiting for an answer
    property string folder: ""
    property var pending: []
    property bool fromDrag: false
    property string wheelMode: "convert"   // or "tools"
    property var toolsModel: null

    PivotHost {
        id: host
        onWheelRequested: (token, uris, x, y, outputFolder) => {
            const w = layer.Window.window
            if (w) { w.raise(); w.requestActivate() }
            layer.token = token
            layer.folder = outputFolder
            layer.open(JSON.parse(uris), x, y, false)
        }
        onToolsRequested: (uris) => {
            const w = layer.Window.window
            if (w) { w.raise(); w.requestActivate() }
            layer.openTools(JSON.parse(uris), -1, -1)
        }
        onPresentRequested: {
            const w = layer.Window.window
            if (w) { w.raise(); w.requestActivate() }
        }
        // Another program ran a tool and wants the person to see its options.
        onToolRequested: (token, uris, operation, outputFolder, options) => {
            const w = layer.Window.window
            if (w) { w.raise(); w.requestActivate() }
            const m = JSON.parse(host.tools(uris, wheel.rtl))
            const op = (m.operations || []).find(o => o.id === operation)
            if (!op)
                return host.wheelClosed(token, -1)
            toolWindow.open(m, op, outputFolder, JSON.parse(options), token)
        }
        onAllowRequested: (token, app) => {
            allow.token = token
            allow.app = app
            allowYes.forceActiveFocus()
        }
        onJobFinished: (id, result) => {
            const r = JSON.parse(result)
            if (r.state === "failed")
                layer.say(r.error && r.error.message ? r.error.message : p.t("The conversion failed."))
        }
    }

    function open(uris, x, y, drag) {
        pending = uris
        fromDrag = drag
        wheelMode = "convert"
        const m = JSON.parse(host.wheel(JSON.stringify(uris), wheel.rtl))
        if (m.error) {
            say(p.t("Pivot cannot convert “%1”.").arg(decodeURIComponent(m.error.split("/").pop())))
            finish(-1)
            return
        }
        if (!m.petals || !m.petals.length) {
            say(uris.length > 1 ? p.t("Nothing converts all of these files.")
                                : p.t("Nothing to convert this file to."))
            finish(-1)
            return
        }
        wheel.open(m, x < 0 ? width / 2 : x, y < 0 ? height / 2 : y)
    }
    // The tools wheel for these files; a petal opens the tool's window.
    function openTools(uris, x, y) {
        pending = uris
        fromDrag = false
        const m = JSON.parse(host.tools(JSON.stringify(uris), wheel.rtl))
        if (m.error) {
            say(p.t("Pivot cannot work with “%1”.").arg(decodeURIComponent(m.error.split("/").pop())))
            return
        }
        if (!m.petals || !m.petals.length) {
            say(uris.length > 1 ? p.t("No tool works on all of these files.")
                                : p.t("No tool works on this file yet."))
            return
        }
        toolsModel = m
        wheelMode = "tools"
        wheel.open(m, x < 0 ? width / 2 : x, y < 0 ? height / 2 : y)
    }
    function openTool(id, model) {
        const op = (model.operations || []).find(o => o.id === id)
        if (op)
            toolWindow.open(model, op, folder)
    }
    function finish(job) {
        if (token >= 0) {
            host.wheelClosed(token, job)
            token = -1
        }
        folder = ""
        fromDrag = false
    }
    function say(text) {
        note.text = text
        noteTimer.restart()
    }

    // A Shift tap during a drag: pressed and released within a moment, with
    // the drag still running.
    property bool shiftWas: false
    property double shiftAt: 0
    Timer {
        interval: 40
        repeat: true
        running: layer.dragging !== "" && layer.enabled_ && layer.prefs.pivotDragWheel !== false
                 && !wheel.visible
        onRunningChanged: layer.shiftWas = false
        onTriggered: {
            const down = host.shiftHeld()
            if (down && !layer.shiftWas)
                layer.shiftAt = Date.now()
            else if (!down && layer.shiftWas && Date.now() - layer.shiftAt < 450)
                layer.open(layer.dragging.split("\n").filter(u => u && !u.startsWith("#")), -1, -1, true)
            layer.shiftWas = down
        }
    }
    // The drop pill: shown while a drag runs; holding there opens the wheel.
    Rectangle {
        id: pill
        objectName: "pivotDropPill"
        visible: layer.dragging !== "" && layer.enabled_ && !wheel.visible
        anchors { horizontalCenter: parent.horizontalCenter; bottom: parent.bottom; bottomMargin: 40 }
        width: pillRow.implicitWidth + 32
        height: Math.max(44, pillRow.implicitHeight + 20)
        radius: height / 2
        color: pillDrop.containsDrag ? Theme.accentFill : Theme.card
        border.color: pillDrop.containsDrag ? Theme.ink : Theme.accentText
        border.width: pillDrop.containsDrag ? 2 : 1
        Behavior on color { enabled: Theme.motion; ColorAnimation { duration: 120 } }
        Accessible.role: Accessible.Button
        Accessible.name: p.t("Convert…")
        Accessible.description: p.t("Hold the files here to choose a format")
        Row {
            id: pillRow
            anchors.centerIn: parent
            spacing: 8
            layoutDirection: Qt.application.layoutDirection
            Icon {
                anchors.verticalCenter: parent.verticalCenter
                name: "convert"
                color: pillDrop.containsDrag ? Theme.accentInk : Theme.accentText
            }
            Text {
                anchors.verticalCenter: parent.verticalCenter
                text: p.t("Hold here to convert")
                color: pillDrop.containsDrag ? Theme.accentInk : Theme.ink
                font.pixelSize: Theme.textBody
                font.weight: Font.DemiBold
            }
        }
        DropArea {
            id: pillDrop
            anchors.fill: parent
            keys: ["text/uri-list"]
            onEntered: pillHold.restart()
            onExited: pillHold.stop()
            // Let go on the pill before the wheel opened: open it for those files.
            onDropped: (drop) => {
                pillHold.stop()
                drop.accept(Qt.CopyAction)
                layer.open(wheel.urisOf(drop), pill.x + pill.width / 2, pill.y - wheel.outerRadius, false)
            }
        }
        Timer {
            id: pillHold
            interval: 500
            onTriggered: layer.open(layer.dragging.split("\n").filter(u => u && !u.startsWith("#")),
                                    pill.x + pill.width / 2, pill.y - wheel.outerRadius + 8, true)
        }
    }

    // The drag ended somewhere else (or Escape): the wheel it opened goes.
    onDraggingChanged: if (dragging === "" && fromDrag && wheel.visible) wheel.cancel()

    Wheel {
        id: wheel
        objectName: "pivotWheel"
        anchors.fill: parent
        theme: layer.theme_
        iconsShown: layer.wheelMode === "tools"
        title: layer.wheelMode === "tools" ? p.t("File tools") : p.t("Convert and edit")
        onChosen: (id) => {
            if (layer.wheelMode === "tools")
                layer.openTool(id, layer.toolsModel)
            else
                layer.finish(host.run(id, JSON.stringify(layer.pending), layer.folder))
        }
        onDropped: (id, uris) => {
            if (layer.wheelMode === "tools")
                layer.openTool(id, JSON.parse(host.tools(JSON.stringify(uris), wheel.rtl)))
            else
                layer.finish(host.run(id, JSON.stringify(uris), layer.folder))
        }
        onCancelled: layer.finish(-1)
    }

    // One tool's window (PV5). Results are placed by Steward's ops engine,
    // so Undo removes them; Show selects the first in its folder.
    ToolWindow {
        id: toolWindow
        objectName: "pivotTool"
        theme: layer.theme_
        host: host
        onShow: (uri) => {
            p.activate("win.files-reveal", decodeURIComponent(String(uri).replace(/^file:\/\//, "")))
            close()
        }
    }

    // One line for what did not work; it goes by itself.
    Rectangle {
        visible: note.text !== ""
        anchors { horizontalCenter: parent.horizontalCenter; bottom: parent.bottom; bottomMargin: 24 }
        width: Math.min(parent.width - 48, note.implicitWidth + 32)
        height: note.implicitHeight + 20
        radius: Theme.radiusLarge
        color: Theme.card
        border.color: Theme.controlEdge
        Accessible.role: Accessible.AlertMessage
        Accessible.name: note.text
        Text {
            id: note
            objectName: "pivotNote"
            anchors.centerIn: parent
            width: Math.min(implicitWidth, layer.width - 80)
            wrapMode: Text.Wrap
            color: Theme.ink
            font.pixelSize: Theme.textBody
        }
        Timer { id: noteTimer; interval: 5000; onTriggered: note.text = "" }
    }

    // Asked once per program that wants to convert without showing a window
    // (Pivot1 Run with interactive false).
    Rectangle {
        id: allow
        objectName: "pivotAllow"
        property int token: -1
        property string app: ""
        visible: token >= 0
        anchors.fill: parent
        color: stewardTheme.scrim
        MouseArea { anchors.fill: parent }
        function answer(yes) {
            host.allowAnswered(token, yes)
            token = -1
        }
        Keys.onEscapePressed: answer(false)
        Rectangle {
            anchors.centerIn: parent
            width: Math.min(parent.width - 48, 440)
            height: allowColumn.implicitHeight + 40
            radius: Theme.radiusDialog
            color: Theme.card
            Accessible.role: Accessible.Dialog
            Accessible.name: allowTitle.text
            Column {
                id: allowColumn
                anchors { left: parent.left; right: parent.right; top: parent.top; margins: 20 }
                spacing: 12
                Text {
                    id: allowTitle
                    width: parent.width
                    wrapMode: Text.Wrap
                    text: p.t("Let “%1” convert files without asking?").arg(allow.app)
                    color: Theme.ink
                    font.pixelSize: Theme.textTitle
                    font.weight: Font.DemiBold
                }
                Text {
                    width: parent.width
                    wrapMode: Text.Wrap
                    text: p.t("It will be able to convert files it names, without showing this window. You can take this back by removing it from ~/.config/pivot/allowed-apps.json.")
                    color: Theme.muted
                    font.pixelSize: Theme.textBody
                }
                Row {
                    anchors.right: parent.right
                    spacing: 8
                    layoutDirection: Qt.application.layoutDirection
                    PivotButton {
                        theme: layer.theme_
                        text: p.t("Don’t Allow")
                        objectName: "pivotDeny"
                        onClicked: allow.answer(false)
                    }
                    PivotButton {
                        id: allowYes
                        theme: layer.theme_
                        primary: true
                        text: p.t("Allow")
                        objectName: "pivotAllowYes"
                        onClicked: allow.answer(true)
                    }
                }
            }
        }
    }
}
