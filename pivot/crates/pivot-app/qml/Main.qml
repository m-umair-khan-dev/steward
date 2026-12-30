// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

// Pivot's window: drop files (or choose them) and pick what to make on the
// wheel, or choose files for a tool (Compress…) on the tools wheel; jobs are
// listed below. Other programs reach the same window over
// D-Bus (ShowWheel), and are asked about once before they may run jobs
// without showing it.
import QtQuick
import QtQuick.Dialogs
import Pivot.Ui

Window {
    id: win

    width: 560
    height: 600
    minimumWidth: 420
    minimumHeight: 420
    title: qsTr("Pivot")
    color: theme.surface
    // Started as a service (D-Bus activation), the window shows only when
    // something needs it.
    visible: false
    Component.onCompleted: if (!host.startsHidden()) show()
    onVisibleChanged: host.windowVisible(visible)
    // Closed while jobs run (or started for D-Bus), the window hides and the
    // app ends by itself once nothing needs it.
    onClosing: (close) => {
        if (host.busy > 0 || host.startsHidden()) {
            close.accepted = false
            hide()
        }
    }

    property string wheelFolder: ""   // output folder a ShowWheel asked for
    property var pending: []          // URIs waiting for the wheel
    property int wheelToken: -1       // a D-Bus ShowWheel waiting for an answer
    property int allowToken: -1
    property string allowApp: ""
    property string wheelMode: "convert"   // or "tools"
    property var toolsModel: null

    // Pivot's colours: its host's look while it follows one (Steward, with
    // "Steward's colours" chosen, PX-T06), else its own.
    readonly property var hostLook: host.hostLook ? JSON.parse(host.hostLook) : null
    readonly property QtObject theme: hostLook ? hostTheme : ownTheme

    PivotTheme {
        id: ownTheme
        // Follows the desktop's light or dark style where Qt can tell
        // (Qt 6.5+); Qt 6.4 keeps light (AGENTS rule 13: probe, don't compare versions).
        dark: Qt.styleHints.colorScheme !== undefined && Qt.styleHints.colorScheme === Qt.Dark
    }

    // The host's look (appearance.schema.json) under Pivot's token names.
    PivotTheme {
        id: hostTheme
        readonly property var c: win.hostLook ? (win.hostLook.colors || {}) : {}
        readonly property var t: win.hostLook ? (win.hostLook.text || {}) : {}
        readonly property var sh: win.hostLook ? (win.hostLook.shape || {}) : {}
        readonly property var mo: win.hostLook ? (win.hostLook.motion || {}) : {}
        dark: !!(win.hostLook && win.hostLook.dark)
        highContrast: !!(win.hostLook && win.hostLook.high_contrast)
        accent: c.accent || ownTheme.accent
        accentInk: c.on_accent || ownTheme.accentInk
        surface: c.surface || ownTheme.surface
        surfaceRaised: c.surface_raised || ownTheme.surfaceRaised
        ink: c.on_surface || ownTheme.ink
        muted: c.muted || ownTheme.muted
        outline: c.outline || ownTheme.outline
        focus: c.focus || accent
        danger: c.danger || ownTheme.danger
        scrim: c.scrim || ownTheme.scrim
        textScale: t.scale || 1.0
        bodyPx: t.body_px || 14 * textScale
        smallPx: t.small_px || 12.5 * textScale
        family: t.family || Qt.application.font.family
        radius: sh.radius_px || 14
        radiusSmall: sh.radius_small_px || 9
        motion: mo.enabled !== false
        duration: mo.duration_ms !== undefined ? mo.duration_ms : 120
    }

    PivotHost {
        id: host
        onWheelRequested: (token, uris, x, y, outputFolder) => {
            win.show(); win.raise(); win.requestActivate()
            win.wheelToken = token
            win.wheelFolder = outputFolder
            win.openWheel(JSON.parse(uris), win.width / 2, (win.height - jobs.height) / 2)
        }
        onPresentRequested: { win.show(); win.raise(); win.requestActivate() }
        // Another program ran a tool and wants the person to see its options.
        onToolRequested: (token, uris, operation, outputFolder, options) => {
            win.show(); win.raise(); win.requestActivate()
            const model = JSON.parse(host.tools(uris, wheel.rtl))
            const op = (model.operations || []).find(o => o.id === operation)
            if (!op)
                return host.wheelClosed(token, -1)
            toolWindow.open(model, op, outputFolder, JSON.parse(options), token)
        }
        // The GNOME Shell extension saw a Shift tap during a drag (P4).
        onDropTargetRequested: (x, y) => dropWin.summon()
        onDropTargetDismissed: dropWin.dismiss()
        onAllowRequested: (token, app) => {
            win.show(); win.raise(); win.requestActivate()
            win.allowToken = token
            win.allowApp = app
        }
    }

    function openWheel(uris, x, y) {
        pending = uris
        wheelMode = "convert"
        const json = host.wheel(JSON.stringify(uris), wheel.rtl)
        const model = JSON.parse(json)
        if (model.error) {
            message.text = qsTr("Pivot cannot work with %1.").arg(model.error.split("/").pop())
            finishWheel(-1)
            return
        }
        if (!model.petals.length) {
            message.text = qsTr("Nothing to convert for this file.")
            finishWheel(-1)
            return
        }
        message.text = ""
        wheel.open(model, x, y)
    }

    function openTools(uris, x, y) {
        pending = uris
        const model = JSON.parse(host.tools(JSON.stringify(uris), wheel.rtl))
        if (model.error) {
            message.text = qsTr("Pivot cannot work with %1.").arg(model.error.split("/").pop())
            return
        }
        if (!model.petals.length) {
            message.text = uris.length > 1 ? qsTr("No tool works on all of these files.")
                                           : qsTr("No tool works on this file yet.")
            return
        }
        message.text = ""
        toolsModel = model
        wheelMode = "tools"
        wheel.open(model, x, y)
    }

    function openTool(id, model) {
        const op = (model.operations || []).find(o => o.id === id)
        if (op)
            toolWindow.open(model, op, wheelFolder)
    }

    function finishWheel(job) {
        if (wheelToken >= 0) {
            host.wheelClosed(wheelToken, job)
            wheelToken = -1
            wheelFolder = ""
        }
    }

    function urlsToUris(urls) {
        const out = []
        for (let i = 0; i < urls.length; i++)
            out.push(String(urls[i]))
        return out
    }

    // The drop area: the whole window except the job list.
    Rectangle {
        id: dropZone
        objectName: "dropZone"
        anchors { left: parent.left; right: parent.right; top: parent.top; margins: 16 }
        height: parent.height - jobs.height - 48
        radius: theme.radius
        color: drop.containsDrag ? Qt.tint(theme.surfaceRaised, Qt.rgba(theme.accent.r, theme.accent.g, theme.accent.b, 0.12))
                                 : theme.surfaceRaised
        border.color: drop.containsDrag ? theme.accent : theme.outline
        border.width: drop.containsDrag ? 2 : 1
        Accessible.role: Accessible.Grouping
        Accessible.name: qsTr("Drop files here")

        Column {
            anchors.centerIn: parent
            width: parent.width - 48
            spacing: 12
            Text {
                width: parent.width
                horizontalAlignment: Text.AlignHCenter
                text: qsTr("Drop files here")
                color: theme.ink
                font.pixelSize: theme.bodyPx * 1.5
                font.weight: Font.DemiBold
                font.family: theme.family
            }
            Text {
                width: parent.width
                horizontalAlignment: Text.AlignHCenter
                wrapMode: Text.Wrap
                text: qsTr("Then choose what to make. The originals are kept; results go beside them.")
                color: theme.muted
                font.pixelSize: theme.bodyPx
                font.family: theme.family
            }
            Row {
                anchors.horizontalCenter: parent.horizontalCenter
                spacing: 8
                PivotButton {
                    id: choose
                    objectName: "chooseFiles"
                    theme: win.theme
                    primary: true
                    text: qsTr("Choose Files…")
                    onClicked: { picker.forTools = false; picker.open() }
                }
                PivotButton {
                    objectName: "chooseForTool"
                    theme: win.theme
                    text: qsTr("Use a Tool…")
                    accessibleName: qsTr("Choose files to use a tool on")
                    onClicked: { picker.forTools = true; picker.open() }
                }
            }
            Text {
                id: message
                objectName: "message"
                width: parent.width
                horizontalAlignment: Text.AlignHCenter
                wrapMode: Text.Wrap
                visible: text !== ""
                color: theme.danger
                font.pixelSize: theme.bodyPx
                font.family: theme.family
                Accessible.role: Accessible.AlertMessage
                Accessible.name: text
            }
        }

        DropArea {
            id: drop
            anchors.fill: parent
            keys: ["text/uri-list"]
            onDropped: (event) => {
                if (!event.hasUrls)
                    return
                event.acceptProposedAction()
                const p = dropZone.mapToItem(win.contentItem, event.x, event.y)
                win.openWheel(win.urlsToUris(event.urls), p.x, p.y)
            }
        }
    }

    JobsView {
        id: jobs
        objectName: "jobs"
        theme: win.theme
        host: host
        anchors { left: parent.left; right: parent.right; bottom: parent.bottom; margins: 16 }
        height: Math.min(contentHeight, win.height * 0.45)
        onShow: (uri) => Qt.openUrlExternally(uri.substring(0, uri.lastIndexOf("/") + 1))
    }

    FileDialog {
        id: picker
        property bool forTools: false
        title: forTools ? qsTr("Choose Files for a Tool") : qsTr("Choose Files to Convert")
        fileMode: FileDialog.OpenFiles
        onAccepted: forTools
            ? win.openTools(win.urlsToUris(selectedFiles), win.width / 2, dropZone.height / 2 + 16)
            : win.openWheel(win.urlsToUris(selectedFiles), win.width / 2, dropZone.height / 2 + 16)
    }

    Wheel {
        id: wheel
        objectName: "wheel"
        theme: win.theme
        iconsShown: win.wheelMode === "tools"
        title: win.wheelMode === "tools" ? qsTr("File tools") : qsTr("Convert and edit")
        onChosen: (id) => {
            if (win.wheelMode === "tools")
                return win.openTool(id, win.toolsModel)
            const job = host.run(id, JSON.stringify(win.pending), win.wheelFolder)
            win.finishWheel(job)
            choose.forceActiveFocus()
        }
        onDropped: (id, uris) => {
            if (win.wheelMode === "tools")
                return win.openTool(id, JSON.parse(host.tools(JSON.stringify(uris), wheel.rtl)))
            const job = host.run(id, JSON.stringify(uris), win.wheelFolder)
            win.finishWheel(job)
            choose.forceActiveFocus()
        }
        onCancelled: {
            win.finishWheel(-1)
            choose.forceActiveFocus()
        }
    }

    // One tool's window (PV5): options, progress and results.
    ToolWindow {
        id: toolWindow
        objectName: "toolWindow"
        theme: win.theme
        host: host
        onShow: (uri) => Qt.openUrlExternally(uri.substring(0, uri.lastIndexOf("/") + 1))
        onClosed: choose.forceActiveFocus()
    }

    // Asked once per program that wants to run jobs without a window.
    Rectangle {
        id: allow
        objectName: "allowSheet"
        visible: win.allowToken >= 0
        anchors.fill: parent
        color: theme.scrim
        MouseArea { anchors.fill: parent }
        Rectangle {
            anchors.centerIn: parent
            width: Math.min(parent.width - 48, 420)
            height: allowColumn.implicitHeight + 40
            radius: theme.radius
            color: theme.surfaceRaised
            border.color: theme.outline
            Accessible.role: Accessible.Dialog
            Accessible.name: qsTr("Allow %1?").arg(win.allowApp)
            Column {
                id: allowColumn
                x: 20; y: 20
                width: parent.width - 40
                spacing: 12
                Text {
                    width: parent.width
                    wrapMode: Text.Wrap
                    text: qsTr("Allow “%1” to convert files without asking?").arg(win.allowApp)
                    color: theme.ink
                    font.pixelSize: theme.bodyPx * 1.15
                    font.weight: Font.DemiBold
                    font.family: theme.family
                }
                Text {
                    width: parent.width
                    wrapMode: Text.Wrap
                    text: qsTr("It will be able to make new files beside files it already has. Originals are never changed. You can take this back in Pivot's settings.")
                    color: theme.muted
                    font.pixelSize: theme.bodyPx
                    font.family: theme.family
                }
                Row {
                    spacing: 8
                    anchors.right: parent.right
                    PivotButton {
                        objectName: "deny"
                        theme: win.theme
                        text: qsTr("Don’t Allow")
                        onClicked: { host.allowAnswered(win.allowToken, false); win.allowToken = -1 }
                    }
                    PivotButton {
                        objectName: "allow"
                        theme: win.theme
                        primary: true
                        text: qsTr("Allow")
                        onClicked: { host.allowAnswered(win.allowToken, true); win.allowToken = -1 }
                    }
                }
            }
        }
    }

    // The drop wheel (P4): a small window of its own that the GNOME Shell
    // extension places under the pointer during a drag from any app. The
    // drop lands here, so Pivot gets the files; the wheel's petals appear as
    // soon as the drag enters and Pivot knows what the files are.
    Window {
        id: dropWin
        objectName: "dropWheelWindow"
        title: "Pivot Drop Wheel"
        flags: Qt.FramelessWindowHint | Qt.WindowStaysOnTopHint | Qt.WindowDoesNotAcceptFocus
        color: "transparent"
        width: Math.round(2 * dropWheel.outerRadius + 24)
        height: width
        visible: false

        property var uris: []
        property bool handled: false

        function summon() {
            handled = false
            uris = []
            show()
            raise()
        }
        function dismiss() {
            // A drop on a petal already started the job; otherwise the drag
            // ended elsewhere.
            if (dropWheel.visible) dropWheel.close()
            hide()
        }

        DropArea {
            anchors.fill: parent
            keys: ["text/uri-list"]
            onEntered: (drag) => {
                if (dropWheel.visible || !drag.hasUrls) return
                const list = []
                for (let i = 0; i < drag.urls.length; i++) list.push(String(drag.urls[i]))
                dropWin.uris = list
                const model = JSON.parse(host.wheel(JSON.stringify(list), dropWheel.rtl))
                if (!model.error && model.petals && model.petals.length)
                    dropWheel.open(model, dropWin.width / 2, dropWin.height / 2)
            }
        }
        Wheel {
            id: dropWheel
            objectName: "dropWheel"
            anchors.fill: parent
            theme: win.theme
            onDropped: (id, uris) => { dropWin.handled = true; host.run(id, JSON.stringify(uris), ""); dropWin.hide() }
            onChosen: (id) => { dropWin.handled = true; host.run(id, JSON.stringify(dropWin.uris), ""); dropWin.hide() }
            onCancelled: dropWin.hide()
        }
    }
}
