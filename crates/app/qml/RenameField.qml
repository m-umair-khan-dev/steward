// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import QtQuick.Controls.Basic

// Edits an item's name in place (F2, P2-T03). Enter or leaving the field
// renames; Escape cancels. Files start with the name before the extension
// selected. A name that can't be used is explained under the field while it
// is typed, and Enter waits until it is fixed (UX_GUIDELINES T26).
TextField {
    id: field
    property string uri: ""
    property string original: ""
    property bool isFolder: false
    property bool finished: false
    // Why the name can't be used, or "".
    readonly property string problem: finished ? "" : p.nameproblem(uri, text)

    text: original
    horizontalAlignment: TextInput.AlignHCenter
    color: Theme.ink
    font.pixelSize: Theme.px(13)
    padding: 4
    selectByMouse: true
    Accessible.name: p.t("New name")
    Accessible.description: problem
    background: Rectangle {
        radius: 7; color: Theme.card; border.width: 2
        border.color: field.problem !== "" ? Theme.danger : Theme.accent
    }

    ToolTip {
        id: problemTip
        visible: field.problem !== "" && field.activeFocus
        text: field.problem
        y: field.height + 4
        delay: 0
        timeout: -1
        contentItem: Text {
            text: problemTip.text
            color: Theme.ink
            font.pixelSize: Theme.textBody
            wrapMode: Text.Wrap
        }
        background: Rectangle { radius: Theme.radiusSmall; color: Theme.card; border.color: Theme.danger }
    }

    function finish(name) {
        if (finished) return
        finished = true
        p.rename(uri, name)
    }
    Component.onCompleted: {
        const dot = original.lastIndexOf(".")
        select(0, !isFolder && dot > 0 ? dot : original.length)
        forceActiveFocus()
        settle.start()
    }
    // TextInput passes Return on after "accepted"; here it must stop, or the
    // folder view would also open the item that was just renamed.
    Keys.onReturnPressed: event => { if (problem === "") finish(text); event.accepted = true }
    Keys.onEnterPressed: event => { if (problem === "") finish(text); event.accepted = true }
    Keys.onEscapePressed: event => { finish(""); event.accepted = true }
    // Losing the focus saves the name, but not while the view is still
    // laying out the row this field was just made in: the list gives its
    // current row the focus (the first row put into an empty folder becomes
    // current), which took it from this field and ended the rename at once.
    // The field takes the focus back once, after that.
    Timer {
        id: settle
        interval: 0
        onTriggered: if (!field.finished && !field.activeFocus) field.forceActiveFocus()
    }
    onActiveFocusChanged: if (!activeFocus) focusLost.restart()
    Timer {
        id: focusLost
        interval: 0
        onTriggered: if (!field.activeFocus && !settle.running) field.finish(field.text)
    }
}
