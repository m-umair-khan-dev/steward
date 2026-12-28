// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

// The job list: one row per job with its file, what is being made, a
// progress bar, and Cancel or Show. Reads PivotHost.jobs (JSON).
import QtQuick

ListView {
    id: view

    required property QtObject theme
    required property var host
    readonly property var items: JSON.parse(host.jobs || "[]")
    // "Show" for a finished job: the host decides how (FileManager1, or its
    // own window inside an app).
    signal show(string outputUri)

    model: items
    spacing: 8
    clip: true
    Accessible.role: Accessible.List
    Accessible.name: qsTr("Jobs")

    function fileName(uri) {
        const tail = decodeURIComponent(String(uri).split("/").pop() || "")
        return tail
    }
    function target(operation) {
        // A tool: its name, "tool:compress" → "Compress".
        if (String(operation).startsWith("tool:")) {
            const name = String(operation).substring(5).replace(/-/g, " ")
            return name.charAt(0).toUpperCase() + name.slice(1)
        }
        // "convert:audio/mpeg" → the short label the wheel showed is not
        // kept, so name the type: "MPEG audio" would need a table; the
        // subtype is short and clear enough here ("mpeg", "png").
        const kind = String(operation).split(":")
        const type = kind.length > 1 ? kind[1].split("/").pop() : operation
        return type.replace(/^x-/, "").toUpperCase()
    }
    function stateText(job) {
        if (job.state === "queued") return qsTr("Waiting")
        if (job.state === "running")
            return job.progress === null || job.progress === undefined
                   ? qsTr("Working…")
                   : qsTr("%1%").arg(Math.round(job.progress * 100))
        if (job.state === "done") {
            const n = job.result && job.result.outputs ? job.result.outputs.length : 0
            return n === 1 ? qsTr("Saved %1").arg(fileName(job.result.outputs[0].output))
                           : qsTr("Saved %1 files").arg(n)
        }
        if (job.state === "cancelled") return qsTr("Cancelled")
        return job.result && job.result.error ? job.result.error.message : qsTr("Failed")
    }

    delegate: Rectangle {
        id: row
        required property var modelData
        readonly property var job: modelData
        readonly property bool finished: ["done", "failed", "cancelled"].indexOf(job.state) >= 0
        width: view.width
        height: content.implicitHeight + 20
        radius: view.theme.radiusSmall
        color: view.theme.surfaceRaised
        border.color: job.state === "failed" ? view.theme.danger : view.theme.outline
        border.width: 1

        Accessible.role: Accessible.ListItem
        Accessible.name: qsTr("%1 to %2: %3").arg(view.fileName(job.inputs[0] || ""))
                                              .arg(view.target(job.operation))
                                              .arg(view.stateText(job))

        Column {
            id: content
            x: 12
            y: 10
            width: parent.width - 24 - button.width - 12
            spacing: 6
            Text {
                width: parent.width
                elide: Text.ElideMiddle
                text: (row.job.inputs.length > 1
                       ? qsTr("%1 files").arg(row.job.inputs.length)
                       : view.fileName(row.job.inputs[0] || "")) + "  →  " + view.target(row.job.operation)
                color: view.theme.ink
                font.pixelSize: view.theme.bodyPx
                font.weight: Font.Medium
                font.family: view.theme.family
            }
            // The bar: a known fraction fills; an unknown one shows a moving
            // stripe (or a still half bar with motion off).
            Rectangle {
                visible: !row.finished
                width: parent.width
                height: 6
                radius: 3
                color: view.theme.outline
                Rectangle {
                    readonly property bool known: row.job.progress !== null && row.job.progress !== undefined
                    height: parent.height
                    radius: 3
                    color: view.theme.accent
                    width: known ? parent.width * Math.max(0.02, row.job.progress) : parent.width * 0.3
                    x: known ? 0 : stripe.x
                    Behavior on width { enabled: view.theme.motion; NumberAnimation { duration: 120 } }
                }
                Item {
                    id: stripe
                    NumberAnimation on x {
                        running: view.theme.motion && !row.finished
                        from: 0; to: Math.max(0, content.width * 0.7)
                        duration: 1200; loops: Animation.Infinite
                    }
                }
            }
            Text {
                width: parent.width
                wrapMode: Text.Wrap
                maximumLineCount: 4
                elide: Text.ElideRight
                text: view.stateText(row.job)
                color: row.job.state === "failed" ? view.theme.danger : view.theme.muted
                font.pixelSize: view.theme.smallPx
                font.family: view.theme.family
            }
        }

        PivotButton {
            id: button
            theme: view.theme
            anchors.right: parent.right
            anchors.rightMargin: 12
            anchors.verticalCenter: parent.verticalCenter
            visible: !row.finished || row.job.state === "done"
            text: row.finished ? qsTr("Show") : qsTr("Cancel")
            accessibleName: row.finished
                            ? qsTr("Show %1 in Files").arg(view.stateText(row.job))
                            : qsTr("Cancel %1").arg(view.fileName(row.job.inputs[0] || ""))
            onClicked: {
                if (!row.finished)
                    view.host.cancel(row.job.id)
                else if (row.job.result && row.job.result.outputs.length)
                    view.show(row.job.result.outputs[0].output)
            }
        }
    }
}
