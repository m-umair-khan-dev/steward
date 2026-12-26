// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import QtQuick.Controls.Basic

// The queue (P2-T07): running and waiting jobs with progress and Cancel.
Popup {
    id: root
    property var jobs: []
    // Progress arrives about ten times a second. The rows stay in place and
    // only their figures change, so the Cancel button under the pointer is
    // never rebuilt between a press and its release.
    ListModel { id: jobModel }
    function sync() {
        const list = root.jobs || []
        for (let i = 0; i < list.length; i++) {
            const j = list[i]
            const row = { jobId: String(j.id), summary: j.summary || "", running: !!j.running,
                          fraction: j.fraction || 0, progress: j.progress || "",
                          current: String(j.current || "").split("/").pop(),
                          items: j.items || 0, totalItems: j.totalItems || 0 }
            let at = -1
            for (let k = i; k < jobModel.count; k++)
                if (jobModel.get(k).jobId === row.jobId) { at = k; break }
            if (at < 0) jobModel.insert(i, row)
            else {
                if (at > i) jobModel.move(at, i, 1)
                jobModel.set(i, row)
            }
        }
        while (jobModel.count > list.length) jobModel.remove(jobModel.count - 1)
    }
    onJobsChanged: sync()
    Component.onCompleted: sync()
    width: 340
    padding: 14
    background: Rectangle {
        radius: 14
        color: Theme.card
        border.color: Theme.line
        layer.enabled: Theme.effects
        layer.samplerName: "tex"
        layer.effect: FxShadow { shadowOpacity: 0.22; shadowBlur: 0.8; shadowVerticalOffset: 6 }
    }
    contentItem: Column {
        spacing: 12
        Accessible.role: Accessible.List
        Accessible.name: p.t("Operations")
        Text {
            visible: jobModel.count === 0
            text: p.t("Nothing is running.")
            color: Theme.muted
            font.pixelSize: Theme.px(13)
        }
        Repeater {
            model: jobModel
            delegate: Column {
                id: jobRow
                required property string jobId
                required property string summary
                required property bool running
                required property real fraction
                required property string progress
                required property string current
                required property int items
                required property int totalItems
                width: 312
                spacing: 6
                Item {
                    width: parent.width; height: 30
                    Text {
                        width: parent.width - 44
                        anchors.verticalCenter: parent.verticalCenter
                        text: jobRow.summary
                        elide: Text.ElideMiddle
                        color: Theme.ink
                        font.pixelSize: Theme.px(13)
                        font.weight: Font.DemiBold
                    }
                    IconButton {
                        anchors.right: parent.right
                        anchors.verticalCenter: parent.verticalCenter
                        width: 28; height: 28; iconSize: 13
                        icon: "close"
                        label: p.t("Cancel ") + jobRow.summary
                        onClicked: p.activate("win.cancel-job", jobRow.jobId)
                    }
                }
                Rectangle {
                    width: parent.width; height: 6; radius: 3
                    color: Theme.track
                    Rectangle {
                        height: parent.height; radius: 3
                        color: Theme.accent
                        width: parent.width * Math.max(0.02, jobRow.fraction)
                        Behavior on width { enabled: Theme.motion; NumberAnimation { duration: 120 } }
                    }
                }
                Text {
                    // What is happening, not "Working…" (Apple HIG, Progress
                    // indicators; UX_GUIDELINES F13, T22): bytes once they
                    // are counted, else the item at hand and how many are
                    // done. The title above already names the job.
                    width: parent.width
                    elide: Text.ElideMiddle
                    text: {
                        if (!jobRow.running) return p.t("Waiting")
                        const count = jobRow.totalItems > 1
                            ? jobRow.items + " " + p.t("of") + " " + jobRow.totalItems + " " + p.t("items") : ""
                        const now = jobRow.progress !== "" ? jobRow.progress
                                  : jobRow.current !== "" ? jobRow.current : ""
                        if (now !== "" && count !== "") return now + " · " + count
                        if (now !== "" || count !== "") return now + count
                        return jobRow.fraction > 0 ? Math.round(jobRow.fraction * 100) + p.t("% done")
                                                   : p.t("Getting ready…")
                    }
                    color: Theme.muted
                    font.pixelSize: Theme.textCaption
                }
            }
        }
    }
}
