// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

// One tool's window, over the host's window: a centred title with Close,
// what the files are and what the tool makes, the tool's options (drawn
// from its capabilities entry, so a new tool needs no new window), then
// the job's progress, its results or what went wrong. The main action is
// last in the footer. Every tool uses this frame.
//
// Keyboard: Tab moves through the options and buttons, Up and Down change a
// choice, Space toggles, Enter runs the main action, Escape closes. A job
// still running when the window closes keeps going in the job list.
import QtQuick

Item {
    id: tool

    required property QtObject theme
    required property var host
    // host.tools() for the files, and the chosen entry of its operations.
    property var model: null
    property var operation: null
    property string outputFolder: ""
    property var values: ({})
    property int job: -1
    property string failure: ""

    readonly property var files: model && model.files ? model.files : []
    readonly property var options: operation && operation.options ? operation.options : []
    readonly property var info: {
        if (job < 0)
            return null
        const list = JSON.parse(host.jobs || "[]")
        for (let i = 0; i < list.length; i++)
            if (list[i].id === job)
                return list[i]
        return null
    }
    // ready, running, done, failed or cancelled.
    readonly property string phase: failure !== "" ? "failed"
        : job < 0 ? "ready"
        : !info || info.state === "queued" || info.state === "running" ? "running"
        : info.state
    readonly property var outputs: info && info.result && info.result.outputs ? info.result.outputs : []

    // "Show" on a result: the host decides how (select it in Steward, open
    // the folder elsewhere).
    signal show(string uri)
    signal closed()

    visible: false
    anchors.fill: parent

    function open(model, operation, folder) {
        tool.model = model
        tool.operation = operation
        tool.outputFolder = folder || ""
        const v = {}
        const specs = operation && operation.options ? operation.options : []
        for (let i = 0; i < specs.length; i++)
            v[specs[i].key] = specs[i].default
        values = v
        job = -1
        failure = ""
        visible = true
        main.forceActiveFocus()
    }
    function close() {
        if (!visible)
            return
        visible = false
        closed()
    }
    function setValue(key, value) {
        const v = Object.assign({}, values)
        v[key] = value
        values = v
    }
    function start() {
        failure = ""
        const uris = files.map(f => f.uri)
        job = host.runWith(operation.id, JSON.stringify(uris), outputFolder, JSON.stringify(values))
        if (job < 0)
            failure = qsTr("Pivot could not start this. Check the files are still there.")
        main.forceActiveFocus()
    }
    function primary() {
        if (phase === "ready" || phase === "failed" || phase === "cancelled")
            start()
        else if (phase === "done")
            close()
    }

    function fileName(uri) {
        return decodeURIComponent(String(uri).split("/").pop() || "")
    }
    // The input a result came from: the same URI, else the same place in
    // the list (the engine sees the file by its real path).
    function before(index, output) {
        for (let i = 0; i < files.length; i++)
            if (files[i].uri === output.input)
                return files[i]
        return files[index] || null
    }
    function change(from, to) {
        if (!from || from.bytes <= 0 || to === undefined)
            return ""
        const percent = Math.round((to - from.bytes) / from.bytes * 100)
        return percent <= 0 ? qsTr("%1% smaller").arg(-percent) : qsTr("%1% larger").arg(percent)
    }

    // The rest of the window dims; a click there closes, unless a job runs.
    Rectangle {
        anchors.fill: parent
        color: tool.theme.scrim
        MouseArea {
            anchors.fill: parent
            onClicked: if (tool.phase !== "running") tool.close()
        }
    }

    FocusScope {
        id: card
        objectName: "pivotToolWindow"
        anchors.centerIn: parent
        width: Math.min(parent.width - 32, 460 * tool.theme.textScale)
        height: Math.min(parent.height - 32, column.implicitHeight)
        focus: tool.visible
        LayoutMirroring.enabled: Qt.application.layoutDirection === Qt.RightToLeft
        LayoutMirroring.childrenInherit: true
        Accessible.role: Accessible.Dialog
        Accessible.name: tool.operation ? tool.operation.label : ""
        Keys.onEscapePressed: tool.close()
        Keys.onReturnPressed: tool.primary()
        Keys.onEnterPressed: tool.primary()

        Rectangle {
            anchors.fill: parent
            radius: tool.theme.radius
            color: tool.theme.surfaceRaised
            border.color: tool.theme.outline
        }
        MouseArea { anchors.fill: parent }

        Column {
            id: column
            width: parent.width
            clip: true

            // Header: the title centred, Close at the end.
            Item {
                width: parent.width
                height: Math.max(56, title.implicitHeight + 24)
                Text {
                    id: title
                    anchors.centerIn: parent
                    width: parent.width - 2 * (closeButton.width + 16)
                    horizontalAlignment: Text.AlignHCenter
                    elide: Text.ElideRight
                    text: tool.operation ? tool.operation.label : ""
                    color: tool.theme.ink
                    font.pixelSize: tool.theme.bodyPx * 1.15
                    font.weight: Font.DemiBold
                    font.family: tool.theme.family
                    Accessible.role: Accessible.Heading
                    Accessible.name: text
                }
                Rectangle {
                    id: closeButton
                    objectName: "pivotToolClose"
                    anchors { right: parent.right; rightMargin: 8; verticalCenter: parent.verticalCenter }
                    width: 44
                    height: 44
                    radius: tool.theme.radiusSmall
                    color: closeArea.containsMouse ? tool.theme.surface : "transparent"
                    border.color: activeFocus ? tool.theme.focus : "transparent"
                    border.width: 2
                    activeFocusOnTab: true
                    Accessible.role: Accessible.Button
                    Accessible.name: qsTr("Close")
                    Accessible.onPressAction: tool.close()
                    Keys.onSpacePressed: tool.close()
                    PivotIcon {
                        anchors.centerIn: parent
                        name: "close"
                        size: 18 * tool.theme.textScale
                        color: tool.theme.muted
                    }
                    MouseArea {
                        id: closeArea
                        anchors.fill: parent
                        hoverEnabled: true
                        onClicked: tool.close()
                    }
                }
            }
            Rectangle { width: parent.width; height: 1; color: tool.theme.outline }

            // Body.
            Column {
                x: 20
                width: parent.width - 40
                topPadding: 16
                bottomPadding: 20
                spacing: 14

                // The files and what the tool makes.
                Text {
                    objectName: "pivotToolFiles"
                    width: parent.width
                    elide: Text.ElideMiddle
                    text: tool.files.length === 1
                          ? qsTr("%1 · %2").arg(tool.files[0].name).arg(tool.files[0].size)
                          : qsTr("%1 files · %2").arg(tool.files.length).arg(tool.model ? tool.model.size : "")
                    color: tool.theme.ink
                    font.pixelSize: tool.theme.bodyPx
                    font.weight: Font.Medium
                    font.family: tool.theme.family
                    Accessible.role: Accessible.StaticText
                    Accessible.name: text
                }
                Text {
                    width: parent.width
                    visible: text !== ""
                    wrapMode: Text.Wrap
                    text: tool.operation && tool.operation.description ? tool.operation.description : ""
                    color: tool.theme.muted
                    font.pixelSize: tool.theme.smallPx
                    font.family: tool.theme.family
                    Accessible.role: Accessible.StaticText
                    Accessible.name: text
                }

                // The options, while nothing has run yet.
                Repeater {
                    model: tool.phase === "ready" ? tool.options : []
                    delegate: Loader {
                        required property var modelData
                        width: parent ? parent.width : 0
                        // Types drawn elsewhere (fields: the metadata window) show nothing.
                        sourceComponent: modelData.type === "choice" ? choiceOption
                                       : modelData.type === "toggle" ? toggleOption
                                       : modelData.type === "number" ? numberOption
                                       : null
                        onLoaded: item.spec = modelData
                    }
                }

                // Working.
                Column {
                    visible: tool.phase === "running"
                    width: parent.width
                    spacing: 8
                    Rectangle {
                        width: parent.width
                        height: 6
                        radius: 3
                        color: tool.theme.outline
                        Rectangle {
                            readonly property bool known: !!tool.info && tool.info.progress !== null
                                                          && tool.info.progress !== undefined
                            height: parent.height
                            radius: 3
                            color: tool.theme.accent
                            width: parent.width * (known ? Math.max(0.03, tool.info.progress) : 0.3)
                            Behavior on width { enabled: tool.theme.motion; NumberAnimation { duration: 120 } }
                        }
                    }
                    Text {
                        objectName: "pivotToolProgress"
                        width: parent.width
                        text: tool.info && tool.info.progress !== null && tool.info.progress !== undefined
                              ? qsTr("Working… %1%").arg(Math.round(tool.info.progress * 100))
                              : qsTr("Working…")
                        color: tool.theme.muted
                        font.pixelSize: tool.theme.smallPx
                        font.family: tool.theme.family
                        Accessible.role: Accessible.StaticText
                        Accessible.name: text
                    }
                }

                // Done: each result, its size and the change.
                Repeater {
                    model: tool.phase === "done" ? tool.outputs : []
                    delegate: Rectangle {
                        id: result
                        required property var modelData
                        required property int index
                        readonly property var from: tool.before(index, modelData)
                        readonly property string sizes: from && modelData.bytes !== undefined
                            ? qsTr("%1 → %2").arg(from.size).arg(tool.host.sizeText(modelData.bytes)) : ""
                        width: parent.width
                        height: resultColumn.implicitHeight + 16
                        radius: tool.theme.radiusSmall
                        color: tool.theme.surface
                        Accessible.role: Accessible.StaticText
                        Accessible.name: qsTr("Saved %1, %2, %3").arg(tool.fileName(modelData.output))
                                             .arg(sizes).arg(tool.change(from, modelData.bytes))
                        Column {
                            id: resultColumn
                            x: 12
                            y: 8
                            width: parent.width - 24
                            spacing: 2
                            Text {
                                width: parent.width
                                elide: Text.ElideMiddle
                                text: tool.fileName(result.modelData.output)
                                color: tool.theme.ink
                                font.pixelSize: tool.theme.bodyPx
                                font.family: tool.theme.family
                            }
                            Row {
                                spacing: 10
                                Text {
                                    text: result.sizes
                                    color: tool.theme.muted
                                    font.pixelSize: tool.theme.smallPx
                                    font.family: tool.theme.family
                                }
                                Text {
                                    text: tool.change(result.from, result.modelData.bytes)
                                    color: tool.theme.ink
                                    font.pixelSize: tool.theme.smallPx
                                    font.weight: Font.DemiBold
                                    font.family: tool.theme.family
                                }
                            }
                        }
                    }
                }

                // Failed or cancelled.
                Text {
                    objectName: "pivotToolError"
                    width: parent.width
                    visible: tool.phase === "failed" || tool.phase === "cancelled"
                    wrapMode: Text.Wrap
                    text: tool.phase === "cancelled" ? qsTr("Stopped. Nothing was saved.")
                        : tool.failure !== "" ? tool.failure
                        : tool.info && tool.info.result && tool.info.result.error
                          ? tool.info.result.error.message : qsTr("This did not work.")
                    color: tool.phase === "failed" ? tool.theme.danger : tool.theme.muted
                    font.pixelSize: tool.theme.bodyPx
                    font.family: tool.theme.family
                    Accessible.role: Accessible.AlertMessage
                    Accessible.name: text
                }
            }
            Rectangle { width: parent.width; height: 1; color: tool.theme.outline }

            // Footer: the main action last.
            Item {
                width: parent.width
                height: buttons.implicitHeight + 24
                Row {
                    id: buttons
                    anchors { right: parent.right; rightMargin: 16; verticalCenter: parent.verticalCenter }
                    spacing: 8
                    PivotButton {
                        objectName: "pivotToolSecondary"
                        theme: tool.theme
                        visible: tool.phase !== "running"
                        text: tool.phase === "done" ? qsTr("Show") : tool.phase === "ready" ? qsTr("Cancel") : qsTr("Close")
                        onClicked: {
                            if (tool.phase === "done" && tool.outputs.length)
                                tool.show(tool.outputs[0].output)
                            else
                                tool.close()
                        }
                    }
                    PivotButton {
                        id: main
                        objectName: "pivotToolMain"
                        theme: tool.theme
                        primary: tool.phase !== "running"
                        text: tool.phase === "running" ? qsTr("Stop")
                            : tool.phase === "done" ? qsTr("Done")
                            : tool.phase === "ready" ? (tool.operation ? tool.operation.short_label : "")
                            : qsTr("Try Again")
                        onClicked: tool.phase === "running" ? tool.host.cancel(tool.job) : tool.primary()
                    }
                }
            }
        }
    }

    // A choice: a label, then one row per value; Up and Down move.
    Component {
        id: choiceOption
        Column {
            id: choice
            property var spec: ({ key: "", label: "", choices: [] })
            readonly property var picked: tool.values[spec.key]
            spacing: 4
            Accessible.role: Accessible.Grouping
            Accessible.name: spec.label
            Text {
                width: parent.width
                wrapMode: Text.Wrap
                text: choice.spec.label
                color: tool.theme.muted
                font.pixelSize: tool.theme.smallPx
                font.weight: Font.DemiBold
                font.family: tool.theme.family
            }
            Repeater {
                id: rows
                model: choice.spec.choices
                delegate: Rectangle {
                    id: row
                    required property var modelData
                    required property int index
                    readonly property bool checked: choice.picked === modelData.value
                    function pick(i) {
                        const list = choice.spec.choices
                        const next = Math.max(0, Math.min(list.length - 1, i))
                        tool.setValue(choice.spec.key, list[next].value)
                        const item = rows.itemAt(next)
                        if (item) item.forceActiveFocus()
                    }
                    width: choice.width
                    height: Math.max(44, rowText.implicitHeight + 16)
                    radius: tool.theme.radiusSmall
                    color: rowArea.containsMouse ? tool.theme.surface : "transparent"
                    border.color: activeFocus ? tool.theme.focus : "transparent"
                    border.width: 2
                    activeFocusOnTab: true
                    Accessible.role: Accessible.RadioButton
                    Accessible.name: modelData.label
                    Accessible.checkable: true
                    Accessible.checked: checked
                    Accessible.onPressAction: pick(index)
                    Keys.onSpacePressed: pick(index)
                    Keys.onUpPressed: pick(index - 1)
                    Keys.onDownPressed: pick(index + 1)
                    Rectangle {
                        id: dot
                        anchors { left: parent.left; leftMargin: 10; verticalCenter: parent.verticalCenter }
                        width: 18 * tool.theme.textScale
                        height: width
                        radius: width / 2
                        color: "transparent"
                        border.color: row.checked ? tool.theme.accent : tool.theme.muted
                        border.width: 2
                        Rectangle {
                            anchors.centerIn: parent
                            visible: row.checked
                            width: parent.width / 2
                            height: width
                            radius: width / 2
                            color: tool.theme.accent
                        }
                    }
                    Text {
                        id: rowText
                        anchors { left: dot.right; leftMargin: 10; right: parent.right; rightMargin: 10
                                  verticalCenter: parent.verticalCenter }
                        wrapMode: Text.Wrap
                        text: row.modelData.label
                        color: tool.theme.ink
                        font.pixelSize: tool.theme.bodyPx
                        font.family: tool.theme.family
                    }
                    MouseArea {
                        id: rowArea
                        anchors.fill: parent
                        hoverEnabled: true
                        onClicked: row.pick(row.index)
                    }
                }
            }
        }
    }

    // A toggle: one row with a box.
    Component {
        id: toggleOption
        Rectangle {
            id: toggle
            property var spec: ({ key: "", label: "" })
            readonly property bool checked: tool.values[spec.key] === true
            function flip() { tool.setValue(spec.key, !checked) }
            height: Math.max(44, toggleText.implicitHeight + 16)
            radius: tool.theme.radiusSmall
            color: toggleArea.containsMouse ? tool.theme.surface : "transparent"
            border.color: activeFocus ? tool.theme.focus : "transparent"
            border.width: 2
            activeFocusOnTab: true
            Accessible.role: Accessible.CheckBox
            Accessible.name: spec.label
            Accessible.checkable: true
            Accessible.checked: checked
            Accessible.onPressAction: flip()
            Keys.onSpacePressed: flip()
            Rectangle {
                id: box
                anchors { left: parent.left; leftMargin: 10; verticalCenter: parent.verticalCenter }
                width: 18 * tool.theme.textScale
                height: width
                radius: 4
                color: toggle.checked ? tool.theme.accent : "transparent"
                border.color: toggle.checked ? tool.theme.accent : tool.theme.muted
                border.width: 2
                PivotIcon {
                    anchors.centerIn: parent
                    visible: toggle.checked
                    name: "check"
                    size: parent.width - 2
                    stroke: 2.5
                    color: tool.theme.accentInk
                }
            }
            Text {
                id: toggleText
                anchors { left: box.right; leftMargin: 10; right: parent.right; rightMargin: 10
                          verticalCenter: parent.verticalCenter }
                wrapMode: Text.Wrap
                text: toggle.spec.label
                color: tool.theme.ink
                font.pixelSize: tool.theme.bodyPx
                font.family: tool.theme.family
            }
            MouseArea {
                id: toggleArea
                anchors.fill: parent
                hoverEnabled: true
                onClicked: toggle.flip()
            }
        }
    }

    // A number: the label, and − value + with Up and Down.
    Component {
        id: numberOption
        Item {
            id: number
            property var spec: ({ key: "", label: "", min: 0, max: 0, step: 1, unit: "" })
            readonly property real value: Number(tool.values[spec.key])
            function nudge(times) {
                const v = Math.max(spec.min, Math.min(spec.max, value + times * (spec.step || 1)))
                tool.setValue(spec.key, v)
            }
            height: 44
            Text {
                anchors { left: parent.left; verticalCenter: parent.verticalCenter; right: stepper.left; rightMargin: 12 }
                wrapMode: Text.Wrap
                text: number.spec.label
                color: tool.theme.ink
                font.pixelSize: tool.theme.bodyPx
                font.family: tool.theme.family
            }
            Row {
                id: stepper
                anchors { right: parent.right; verticalCenter: parent.verticalCenter }
                spacing: 4
                activeFocusOnTab: true
                Accessible.role: Accessible.SpinBox
                Accessible.name: number.spec.label
                Accessible.description: qsTr("%1 %2").arg(number.value).arg(number.spec.unit || "")
                Keys.onUpPressed: number.nudge(1)
                Keys.onDownPressed: number.nudge(-1)
                PivotButton {
                    theme: tool.theme
                    text: "−"
                    accessibleName: qsTr("Less")
                    activeFocusOnTab: false
                    onClicked: number.nudge(-1)
                }
                Text {
                    anchors.verticalCenter: parent.verticalCenter
                    width: 64 * tool.theme.textScale
                    horizontalAlignment: Text.AlignHCenter
                    text: number.value + (number.spec.unit ? " " + number.spec.unit : "")
                    color: tool.theme.ink
                    font.pixelSize: tool.theme.bodyPx
                    font.family: tool.theme.family
                }
                PivotButton {
                    theme: tool.theme
                    text: "+"
                    accessibleName: qsTr("More")
                    activeFocusOnTab: false
                    onClicked: number.nudge(1)
                }
            }
        }
    }
}
