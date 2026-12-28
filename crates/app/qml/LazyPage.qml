// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick

// A part of the window made the first time it is needed, then kept for the
// rest of the session, as LazyDialog does for dialogs. Making every hidden
// page, the dual pane, Search and Peek as the window opened cost start-up
// time and memory for parts most sessions never show (P14-T84).
//
//   LazyPage { wanted: win.tools.page === "installed"; InstalledPage { … } }
//
// The page is shown while `wanted` is true: declare it without a `visible:`
// binding. A part that shows and hides itself (Search, Peek) sets
// `ownsVisibility: true` and keeps its own. Place the LazyPage (anchors, z)
// where the page was; the page fills it. `ensure()` makes it at once, for
// code that must reach it before it was first wanted (focus, a menu).
Loader {
    id: lazy
    property bool wanted: false
    property bool ownsVisibility: false
    default property Component page

    active: false
    sourceComponent: page
    onWantedChanged: if (wanted) active = true
    Component.onCompleted: if (wanted) active = true
    onLoaded: if (!ownsVisibility && item.visible !== undefined) item.visible = Qt.binding(() => lazy.wanted)

    function ensure() {
        active = true
        return item
    }
}
