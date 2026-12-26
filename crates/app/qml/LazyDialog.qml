// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick

// A dialog made the first time it is asked for, then kept for the rest of the
// session. Making all of them when the window opens made start-up slow
// (P14-T64). Declare it as `LazyDialog { name: "x"; SomeDialog { … } }`
// without a `visible:` binding; it is shown while `p.dialog` is `name`.
Loader {
    id: lazy
    property string name
    default property Component dialog
    readonly property bool wanted: p.dialog === name

    anchors.fill: parent
    z: 100
    active: false
    sourceComponent: dialog
    onWantedChanged: if (wanted) active = true
    Component.onCompleted: if (wanted) active = true
    // The dialog is made hidden and shown by this binding afterwards, so its
    // onVisibleChanged (focus, popover placement) runs on the first opening too.
    onLoaded: item.visible = Qt.binding(() => lazy.wanted)
}
