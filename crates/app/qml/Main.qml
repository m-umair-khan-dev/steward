// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import QtQuick.Window
import dev.steward.files

// The main window (DESIGN.md §3.1, ADR 0008): inset sidebar (or icon rail
// that slides the sidebar out on hover), header, path bar, kind chips, the
// folder in a grid or list, and the preview pane. All state comes from the
// presenter as JSON; every command goes back through it.
Window {
    id: win
    width: 1280
    height: 800
    // Small enough for a tiled window (P14-T34): half of a 1280-wide
    // screen, a quarter of a 1366 x 768 one, under the 500 Windows asks of
    // apps for Snap Layouts. Below the widths that follow, parts fold away.
    minimumWidth: 480
    minimumHeight: 294
    // Under 900: the sidebar becomes its icon rail (it slides out on hover,
    // and the setting is kept for when the window is wide again).
    readonly property bool compact: width < 900
    // No window at start in the background (login and tray, P8-T03), or when Steward
    // was started by the Shelf's key (`steward shelf`, P14-T44): then only
    // the Shelf shows, and the window comes when the Shelf opens a folder.
    visible: Qt.application.arguments.indexOf("--background") < 0
             && !(Qt.application.arguments.length === 2 && Qt.application.arguments[1] === "shelf")
    title: p.t("Steward")
    flags: Qt.Window | Qt.FramelessWindowHint
    color: Theme.bg
    // Qt's Basic controls draw selected text and highlighted items with
    // `highlight`, and an "on" switch and the busy spinner with `dark`. Both
    // are Steward's accent, so they follow the chosen colour, Ubuntu's accent
    // under System, and Aqua Splash; selected text is the same soft tint as
    // a selected file. `platform` keeps the system's own palette for the
    // System style below.
    palette.highlight: Theme.alpha(Theme.accent, 0.35)
    palette.highlightedText: Theme.ink
    palette.dark: Theme.accentFill
    SystemPalette { id: platform }

    // The window's colour is not part of its content, so a capture of the
    // content (Test1.Screenshot, the README and store screenshots) came out
    // transparent between the inset panels. The same colour, painted as
    // content, keeps captures as the window looks on screen.
    Rectangle { anchors.fill: parent; color: Theme.bg; z: -1 }

    Presenter {
        id: p
        onQuitting: Qt.quit()
        // Test1.Screenshot; "shelf:PATH" captures the Shelf window instead,
        // and "drag:PATH" the picture the last drag carried (T23).
        onShoot: path => {
            if (path.startsWith("drag:")) {
                p.shot(path, !!win.dragPicture && win.dragPicture.saveToFile(path.slice(5)))
                return
            }
            const shelfShot = path.startsWith("shelf:")
            const file = shelfShot ? path.slice(6) : path
            const item = shelfShot ? (shelfWindow.item ? shelfWindow.item.contentItem : null) : win.contentItem
            if (!item) { p.shot(path, false); return }
            item.grabToImage(result => p.shot(path, result.saveToFile(file)))
        }
        onToast: (text, undo) => toast.show(text, undo)
        onToastundo: (text, action, param) => toast.show(text, true, action, param)
        onFocus: target => {
            if (target === "hide") {
                win.hide()
            } else if (target === "raise") {
                // The Shelf, the tray or a search result asked for the window.
                if (!win.visible) win.show()
                win.raise()
                win.requestActivate()
            } else if (target === "path") {
                pathBar.field.text = win.pathbar.text || ""
                pathBar.field.selectAll()
                pathBar.field.forceActiveFocus()
            } else if (target === "search") {
                searchOverlay.ensure().focusField()
            } else if (target === "peek") {
                peekOverlay.ensure().forceActiveFocus()
            } else if (target === "content") {
                content.forceActiveFocus()
            } else if (target === "filter") {
                // Its shortcut already focused the field (below); selecting
                // now would put the next key over what was typed since.
                if (win.filterFocusedByKey) { win.filterFocusedByKey = false; return }
                header.filterField.selectAll()
                header.filterField.forceActiveFocus()
            }
        }
        onDialogChanged: {
            if (dialog !== "") p.shown(dialog)
            else Qt.callLater(win.refocusAfterDialog)
        }
    }

    function parse(text, fallback) {
        if (!text) return fallback
        // "null" (no dialog open) counts as missing: dialogs read fields of it.
        try { const value = JSON.parse(text); return value === null ? fallback : value } catch (e) { return fallback }
    }
    readonly property var folder: parse(p.folder, ({}))
    readonly property var items: parse(p.items, [])
    readonly property var selection: parse(p.selection, ({}))
    readonly property var thumbs: parse(p.thumbs, ({}))
    readonly property var counts: parse(p.counts, ({}))
    readonly property var sidebar: parse(p.sidebar, ({ entries: [], expanded: true }))
    readonly property var preview: parse(p.preview, ({ visible: false, mode: "empty" }))
    readonly property var pathbar: parse(p.pathbar, ({ segments: [], editing: false, text: "" }))
    readonly property var nav: parse(p.nav, ({}))
    readonly property var prefs: parse(p.prefs, ({}))
    readonly property var accels: parse(p.accels, [])
    readonly property var dialogData: parse(p.dialogdata, ({}))
    readonly property var ops: parse(p.ops, ({ jobs: [], trash: false }))
    readonly property var search: parse(p.search, ({ open: false }))
    readonly property var peek: parse(p.peek, ({ open: false }))
    readonly property var pane: parse(p.pane, ({ open: false }))
    readonly property var workspace: parse(p.workspace, ({ open: false }))
    /// A tool page or an open workspace covers the folder: no path bar or
    /// status bar for a folder that is not on screen.
    readonly property bool covered: !!win.tools.page || !!win.workspace.open
    readonly property var tools: parse(p.tools, ({ page: "" }))
    readonly property var cloud: parse(p.cloud, ({ accounts: [], page: "" }))
    /// The OneDrive account of the folder shown, if it is in OneDrive.
    readonly property var cloudHere: cloud.here || null
    // A text field has the keyboard: shortcuts it needs (copy, paste, undo,
    // Delete) are left to it.
    readonly property bool typing: !!activeFocusItem && activeFocusItem.cursorPosition !== undefined

    // Style.
    // The system's dark mode: Qt 6.5+ reports it; on Qt 6.4 the controller
    // reads GNOME's own setting (prefs.systemDark).
    readonly property bool systemDark: Qt.styleHints.colorScheme !== undefined
                                       ? Qt.styleHints.colorScheme === 2 /* Qt.ColorScheme.Dark */
                                       : !!win.prefs.systemDark

    // Feature check (Ubuntu 24.04 has Qt 6.4): can QtQuick.Effects be used?
    // Probed once at start-up; STEWARD_LEGACY_FX=1 (prefs.legacyFx) forces the
    // fallback so it can be tested on newer Qt.
    // Worked out as the window is made, before its shadows and blurs: set
    // after it was made, every one of them was made again (P14-T69).
    readonly property bool effectsAvailable: probeEffects()
    function probeEffects() {
        try {
            Qt.createQmlObject("import QtQuick; import QtQuick.Effects; MultiEffect {}", win, "effects-probe").destroy()
            return true
        } catch (error) {
            console.info("QtQuick.Effects is not available; using the fallbacks")
            return false
        }
    }
    // The style from Preferences. Each value is worked out once here; the
    // Bindings below keep Theme up to date as it changes, and primeTheme()
    // gives Theme the same values before the rest of the window is made: a
    // Binding takes effect only once the whole window exists, so every icon
    // and colour was first made for the default style and then made again
    // (on Qt 6.5+ every icon first recoloured its SVG for Qt 6.4, P14-T84).
    readonly property var style: ({
        effects: win.effectsAvailable && !win.prefs.legacyFx,
        dark: win.prefs.colorScheme === "dark" || (win.prefs.colorScheme !== "light" && win.systemDark),
        // Style "System" takes Ubuntu's accent colour too; Light and Dark use
        // the colour chosen in Preferences.
        systemAccent: (win.prefs.colorScheme || "system") === "system" || win.prefs.accent === "system",
        accentName: win.prefs.accent && win.prefs.accent !== "system" ? win.prefs.accent : "steward",
        // Aqua Splash (P11-T10) wins over the colour above and over Ubuntu's accent.
        featured: win.prefs.featured || "",
        palette: win.prefs.featuredPalette || "surf-turf",
        motion: win.prefs.motion === true,
        textScale: win.prefs.textScale || 1.0,
        popovers: win.prefs.uiPopovers !== false,
        wrapNames: win.prefs.uiWrapNames !== false,
        quietFolders: win.prefs.uiQuietFolders !== false,
        homeInPath: win.prefs.uiHomeInPath !== false,
        shortStatus: win.prefs.uiShortStatus !== false,
        groupLabel: win.prefs.uiGroupLabel === true,
        assistive: win.prefs.assistive === true,
        folderSizes: win.prefs.folderSizes === true,
        strictContrast: win.prefs.uiStrictContrast === true || win.prefs.systemContrast === true,
        // Ubuntu's own accent setting first; the platform palette where it has none.
        systemAccentColor: win.prefs.systemAccentColor || platform.highlight
    })
    // Read as the window is made, before its children (like effectsAvailable).
    // Once only: later changes are the Bindings' (an object's field changes
    // without telling anyone, so this is not worked out again).
    readonly property var themeOnce: ({ done: false })
    readonly property bool themePrimed: primeTheme()
    function primeTheme() {
        if (win.themeOnce.done) return true
        win.themeOnce.done = true
        const s = win.style
        for (const key in s) Theme[key] = s[key]
        return true
    }
    Binding { target: Theme; property: "effects"; value: win.style.effects }
    Binding { target: Theme; property: "dark"; value: win.style.dark }
    Binding { target: Theme; property: "systemAccent"; value: win.style.systemAccent }
    Binding { target: Theme; property: "accentName"; value: win.style.accentName }
    Binding { target: Theme; property: "featured"; value: win.style.featured }
    Binding { target: Theme; property: "palette"; value: win.style.palette }
    Binding { target: Theme; property: "motion"; value: win.style.motion }
    Binding { target: Theme; property: "textScale"; value: win.style.textScale }
    Binding { target: Theme; property: "popovers"; value: win.style.popovers }
    Binding { target: Theme; property: "wrapNames"; value: win.style.wrapNames }
    Binding { target: Theme; property: "quietFolders"; value: win.style.quietFolders }
    Binding { target: Theme; property: "homeInPath"; value: win.style.homeInPath }
    Binding { target: Theme; property: "shortStatus"; value: win.style.shortStatus }
    Binding { target: Theme; property: "groupLabel"; value: win.style.groupLabel }
    Binding { target: Theme; property: "assistive"; value: win.style.assistive }
    Binding { target: Theme; property: "folderSizes"; value: win.style.folderSizes }
    Binding { target: Theme; property: "strictContrast"; value: win.style.strictContrast }
    // Right-to-left languages mirror the whole layout (T31). Text keeps its
    // own direction; only placement is mirrored.
    LayoutMirroring.enabled: win.prefs.rtl === true
    // Right to left (T31): anchors and rows mirror by themselves; the few
    // places that set x directly (the sidebar, the content beside it, the
    // sliding sidebar) use this to start from the other edge.
    readonly property bool rtl: win.prefs.rtl === true
    LayoutMirroring.childrenInherit: true
    Binding { target: Theme; property: "systemAccentColor"; value: win.style.systemAccentColor }
    Connections {
        target: Theme
        function onDarkChanged() { p.darkmode(Theme.dark) }
    }

    // Window size: restored once, reported on change.
    property bool sized: false
    onPrefsChanged: {
        if (!sized && prefs.width > 0) {
            sized = true
            width = Math.max(prefs.width, minimumWidth)
            height = Math.max(prefs.height, minimumHeight)
            if (prefs.maximized) showMaximized()
            report()
        }
    }
    // The size counts only once the saved one is restored: the window's
    // first size is the default 1280 x 800, and saving that lost the size
    // it was left at (found testing tiled windows, P14-T34). Before, 0 x 0
    // goes, which is not saved.
    function report() { p.window(sized ? width : 0, sized ? height : 0, active) }
    onWidthChanged: report()
    onHeightChanged: report()
    onActiveChanged: report()
    // The screen's pixel ratio, so thumbnails are as sharp as the screen
    // (P11-T22); it changes when the window moves to another screen.
    property bool filterFocusedByKey: false
    readonly property real pixelRatio: Screen.devicePixelRatio
    onPixelRatioChanged: p.activate("win.pixel-ratio", String(pixelRatio))
    Component.onCompleted: {
        report(); p.darkmode(Theme.dark)
        p.activate("win.pixel-ratio", String(pixelRatio))
    }

    // Keyboard shortcuts from the one table (actions.rs).
    Instantiator {
        model: win.accels
        delegate: Shortcut {
            required property var modelData
            sequences: modelData.keys
            context: Qt.ApplicationShortcut
            // Paused while Preferences records a new shortcut (P7-T11).
            // Tab and F6 are the dual pane's keys only while it is open;
            // otherwise Tab moves keyboard focus and F6 moves between the
            // window's regions, as everywhere else (UX_GUIDELINES F2).
            enabled: !(modelData.typing && win.typing) && !(prefsDialog.item && prefsDialog.item.recording)
                     && (win.pane.open || win.paneKeys.indexOf(modelData.action) < 0)
            onActivated: {
                // Ctrl+F focuses the filter at once, in this key press, so
                // letters typed straight after it land in the field rather
                // than in the folder view while the action makes its round
                // trip (a quick typist lost the first letter, E14-04).
                if (modelData.action === "win.filter" && header.filterField.visible) {
                    header.filterField.selectAll()
                    header.filterField.forceActiveFocus()
                    win.filterFocusedByKey = true
                }
                p.activate(modelData.action, modelData.param)
            }
        }
        // Qt 6.4 (Ubuntu 24.04) does not delete the shortcuts of an old
        // table, and they keep their keys: two shortcuts on one key then
        // swallow it. Turn each one off as it goes (newer Qt deletes it).
        onObjectRemoved: (index, shortcut) => { shortcut.enabled = false; shortcut.sequences = [] }
    }

    // --- keyboard regions (UX_GUIDELINES F2, T12) ---------------------------
    // F6 and Shift+F6 move between the sidebar, the header, the folder and
    // the preview, as in GTK apps; Ctrl+F6 does it in dual pane too, where
    // F6 moves files. Escape in the header or the sidebar returns to the
    // folder (T13).
    readonly property var paneKeys: ["win.switch-pane", "win.move-across"]
    function inside(item, region) {
        for (let x = item; x; x = x.parent) if (x === region) return true
        return false
    }
    function firstFocusable(region) {
        let item = region.nextItemInFocusChain(true)
        for (let i = 0; i < 500 && item; i++) {
            if (inside(item, region) && item.visible && item.enabled) return item
            item = item.nextItemInFocusChain(true)
            if (item === region) break
        }
        return null
    }
    function regions() {
        const list = [win.expanded ? side : rail, header, content]
        if (previewPane.visible) list.push(previewPane)
        return list.filter(r => r.visible && r.enabled)
    }
    function cycleRegion(step) {
        const list = regions()
        let at = list.findIndex(r => inside(win.activeFocusItem, r))
        for (let n = 1; n <= list.length; n++) {
            const region = list[((at < 0 ? 0 : at) + step * n + list.length * n) % list.length]
            if (region === content) { content.forceActiveFocus(Qt.TabFocusReason); return }
            const target = firstFocusable(region)
            if (target) { target.forceActiveFocus(Qt.TabFocusReason); return }
        }
    }
    Shortcut { sequences: ["F6"]; enabled: !win.pane.open && !win.modal; onActivated: win.cycleRegion(1) }
    Shortcut { sequences: ["Shift+F6"]; enabled: !win.modal; onActivated: win.cycleRegion(-1) }
    Shortcut { sequences: ["Ctrl+F6"]; enabled: !win.modal; onActivated: win.cycleRegion(1) }

    // Resize from the window edges (no system frame).
    MouseArea {
        anchors.fill: parent
        hoverEnabled: true
        acceptedButtons: Qt.LeftButton
        z: -1
        readonly property int edge: 6
        function edges(x, y) {
            let e = 0
            if (x < edge) e |= Qt.LeftEdge
            if (x > width - edge) e |= Qt.RightEdge
            if (y < edge) e |= Qt.TopEdge
            if (y > height - edge) e |= Qt.BottomEdge
            return e
        }
        cursorShape: {
            const e = edges(mouseX, mouseY)
            if (e === (Qt.LeftEdge | Qt.TopEdge) || e === (Qt.RightEdge | Qt.BottomEdge)) return Qt.SizeFDiagCursor
            if (e === (Qt.RightEdge | Qt.TopEdge) || e === (Qt.LeftEdge | Qt.BottomEdge)) return Qt.SizeBDiagCursor
            if (e & (Qt.LeftEdge | Qt.RightEdge)) return Qt.SizeHorCursor
            if (e & (Qt.TopEdge | Qt.BottomEdge)) return Qt.SizeVerCursor
            return Qt.ArrowCursor
        }
        onPressed: mouse => {
            const e = edges(mouse.x, mouse.y)
            if (e) win.startSystemResize(e)
            else mouse.accepted = false
        }
    }

    // While a dialog is open the window under it takes no input: the
    // buttons and chips use TapHandlers, and Qt gives a press to every
    // pointer handler under it even after an item above took it, so a
    // click on a dialog's Close also pressed the chip behind (P11-T34).
    readonly property bool modal: p.dialog !== ""
    // Where the control that opens a small dialog is, and when it was
    // pressed: the dialog shows beside it as a popover (T37). Older than a
    // moment (a shortcut, the command palette), it is ignored.
    property point popoverAnchor: Qt.point(-1, -1)
    property double popoverAnchorTime: 0
    // The picture of the last drag, kept for Test1.Screenshot("drag:...").
    property var dragPicture: null
    // What a drag that started in Steward carries ("" when none runs): the
    // Pivot layer opens its wheel on a Shift tap during it (PV3).
    property string pivotDrag: ""
    function notePopoverAnchor(x, y) {
        popoverAnchor = Qt.point(x, y)
        popoverAnchorTime = Date.now()
    }
    // A closed dialog gives the keyboard back to the folder (the dialog
    // took it on opening). Reading win.activeFocusItem here crashed Qt 6.4
    // (Ubuntu 24.04) in compiled QML. A dialog opened again before this
    // ran (Ctrl+P straight after the palette closed) keeps the keyboard.
    function refocusAfterDialog() { if (p.dialog === "") content.forceActiveFocus() }

    // --- sidebar -------------------------------------------------------------
    readonly property bool expanded: sidebar.expanded !== false && !win.compact
    readonly property int sideWidth: 262

    Sidebar {
        id: side
        Keys.onEscapePressed: content.forceActiveFocus()
        x: win.rtl ? win.width - width - 8 : 8
        y: 8
        width: win.sideWidth
        height: win.height - 16
        visible: win.expanded
        enabled: !win.modal
        model: win.sidebar
        onCollapse: p.activate("win.toggle-sidebar", "")
    }

    Rail {
        id: rail
        Keys.onEscapePressed: content.forceActiveFocus()
        x: win.rtl ? win.width - width - 8 : 8
        y: 8
        height: win.height - 16
        visible: !win.expanded
        enabled: !win.modal
        model: win.sidebar
        // In a narrow window the sidebar can't sit beside the folder: the
        // button slides it out over the folder instead.
        onExpand: if (win.compact) peek.open = !peek.open; else p.activate("win.toggle-sidebar", "")
        onHoveredChanged_: hovered => { if (hovered) peek.open = true }
    }

    // The sidebar sliding over the content while the pointer is on the rail.
    Item {
        id: peek
        property bool open: false
        visible: !win.expanded && (win.rtl ? x < win.width : x > -width)
        enabled: !win.modal
        x: win.rtl ? (open ? win.width - width - 8 : win.width + 20) : (open ? 8 : -win.sideWidth - 20)
        y: 8
        z: 50
        width: win.sideWidth
        height: win.height - 16
        Behavior on x { enabled: Theme.motion; NumberAnimation { duration: 250; easing.type: Easing.OutCubic } }
        Accessible.ignored: !open
        HoverHandler { id: peekHover; onHoveredChanged: if (!hovered) peekClose.restart() }
        Timer { id: peekClose; interval: 200; onTriggered: if (!peekHover.hovered) peek.open = false }
        // A second sidebar, needed only once the sidebar is a rail (P14-T84).
        LazyPage {
            anchors.fill: parent
            wanted: !win.expanded
            ownsVisibility: true
            Sidebar {
                overlay: true
                model: win.sidebar
                onKeepOpen: if (win.compact) peek.open = false; else p.activate("win.toggle-sidebar", "")
                layer.enabled: true
            }
        }
    }
    onExpandedChanged: peek.open = false

    // --- content -------------------------------------------------------------
    Rectangle {
        id: pane
        enabled: !win.modal
        // Beside the sidebar: to its right, or to its left right to left.
        readonly property int beside: win.expanded ? side.width + 16 : rail.width + 16
        x: win.rtl ? 0 : beside
        y: 0
        width: win.width - beside
        height: win.height
        color: Theme.pane
        Behavior on x { enabled: Theme.motion; NumberAnimation { duration: 220; easing.type: Easing.OutCubic } }

        Header {
            id: header
            Keys.onEscapePressed: content.forceActiveFocus()
            width: parent.width
            folder: win.folder
            cloud: win.cloud
            nav: win.nav
            prefs: win.prefs
            ops: win.ops
            twoPanes: !!win.pane.open
            // A tool page or an open workspace covers the folder: its own
            // title, and the folder's controls hide.
            tool: win.workspace.open && !win.tools.page ? (win.workspace.name || p.t("Workspace"))
                : ({ clean: p.t("Free Up Space"), installed: p.t("Installed"), about: p.t("About This Computer"),
                     agents: p.t("AI Agents"), markdown: (win.tools.markdown || {}).name || "",
                     bookmarks: p.t("Bookmarks"), recent: p.t("Recent"), starred: p.t("Starred") })[win.tools.page] || ""
        }
        TabStrip {
            id: tabStrip
            anchors.top: header.bottom
            width: parent.width
            tabs: win.nav.tabs || []
        }
        PathBar {
            id: pathBar
            visible: !win.covered
            z: 5
            anchors.top: tabStrip.bottom
            width: parent.width
            model: win.pathbar
        }

        Item {
            id: body
            anchors.top: win.covered ? tabStrip.bottom : pathBar.bottom
            anchors.bottom: win.covered ? parent.bottom : statusBar.top
            width: parent.width

            // The preview needs room beside the folder: not under 640.
            readonly property bool showPreview: !!win.preview.visible && !win.pane.open && body.width >= 640
            // Two panes side by side need room too: under 560 they stack.
            readonly property bool stacked: body.width < 560
            readonly property int previewWidth: showPreview ? Math.min(320, Math.max(260, body.width * 0.26)) : 0

            FocusScope {
                id: content
                width: win.pane.open && !body.stacked ? Math.round(parent.width / 2) : parent.width - body.previewWidth
                height: win.pane.open && body.stacked ? Math.round(parent.height / 2) : parent.height
                focus: true
                // The folder is one stop in the Tab order; arrows move
                // inside it (the APG grid pattern).
                activeFocusOnTab: true
                Behavior on width { enabled: Theme.motion; NumberAnimation { duration: 220; easing.type: Easing.OutCubic } }

                // Switching tabs (P11-T43): the folder slides in from the
                // side of the tab chosen (a new tab: from the right) and
                // fades up, so a switch reads as a move, not a reload.
                transform: Translate { id: tabSlide }
                readonly property real activeTab: {
                    const t = (win.nav.tabs || []).find(x => x.active)
                    return t ? t.id : 0
                }
                property int tabIndex: 0
                onActiveTabChanged: {
                    const at = Math.max(0, (win.nav.tabs || []).findIndex(x => x.active))
                    const from = tabIndex
                    tabIndex = at
                    if (!Theme.motion)
                        return
                    tabSwitch.stop()
                    tabSlideIn.from = (at >= from ? 1 : -1) * 48
                    tabSwitch.start()
                }
                ParallelAnimation {
                    id: tabSwitch
                    NumberAnimation { id: tabSlideIn; target: tabSlide; property: "x"; to: 0
                                      duration: 280; easing.type: Easing.OutCubic }
                    NumberAnimation { target: content; property: "opacity"; from: 0.25; to: 1
                                      duration: 220; easing.type: Easing.OutQuad }
                }

                Keys.onPressed: event => {
                    // Dual pane: keys go to the active pane.
                    if (win.pane.open && win.pane.rightActive) {
                        const paneKeys = { [Qt.Key_Up]: "up", [Qt.Key_Down]: "down", [Qt.Key_Home]: "home",
                                           [Qt.Key_End]: "end", [Qt.Key_Return]: "return", [Qt.Key_Enter]: "return",
                                           [Qt.Key_Backspace]: "back" }
                        if (event.key in paneKeys) {
                            p.activate("win.pane-key", paneKeys[event.key])
                            event.accepted = true
                            return
                        }
                    }
                    const keys = { [Qt.Key_Left]: "left", [Qt.Key_Right]: "right", [Qt.Key_Up]: "up",
                                   [Qt.Key_Down]: "down", [Qt.Key_Home]: "home", [Qt.Key_End]: "end" }
                    if (event.key in keys && !(event.modifiers & Qt.AltModifier)) {
                        p.arrow(keys[event.key], !!(event.modifiers & Qt.ShiftModifier))
                        event.accepted = true
                    } else if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter) {
                        p.activate("win.open-selected", "")
                        event.accepted = true
                    } else if (event.key === Qt.Key_Menu || (event.key === Qt.Key_F10 && (event.modifiers & Qt.ShiftModifier))) {
                        // The menu key and Shift+F10: the selection's menu, else the folder's.
                        // Opened from the keyboard: near the top of the folder, not at
                        // the window's corner.
                        if (win.selectedCount > 0) itemMenu.ensure().popup(content, 40, 60)
                        else backgroundMenu.ensure().popup(content, 40, 60)
                        event.accepted = true
                    } else if (event.key === Qt.Key_A && (event.modifiers & Qt.ControlModifier)) {
                        p.activate("win.select-all", "")
                        event.accepted = true
                    }
                }
                // The background: a click clears the selection, a right-click
                // opens the folder's menu. Cards stop clicks themselves.
                FolderDrop { anchors.fill: parent; z: -2; enabled: !win.ops.trash }
                MouseArea {
                    anchors.fill: parent
                    z: -1
                    acceptedButtons: Qt.LeftButton | Qt.RightButton
                    onClicked: mouse => {
                        content.forceActiveFocus()
                        if (mouse.button === Qt.RightButton) backgroundMenu.ensure().popup()
                        else p.pick(-1, 0)
                    }
                }

                PaneHeader {
                    id: leftHeader
                    width: parent.width
                    visible: !!win.pane.open
                    crumbs: win.pane.leftCrumbs || []
                    summary: win.pane.leftSummary || ""
                    active: !win.pane.rightActive
                    onCrumb: path => p.activate("win.go-to", path)
                }
                AdminBar {
                    id: adminBar
                    width: parent.width
                    y: leftHeader.visible ? leftHeader.height : 0
                    visible: !!win.folder.admin
                    folderUri: win.folder.uri || ""
                }
                TrashBar {
                    id: trashBar
                    width: parent.width
                    visible: !!win.ops.trash
                    hasSelection: Object.keys(win.selection).length > 0
                    empty: (win.folder.chips || []).length === 0
                }
                ChipRow {
                    id: chips
                    width: parent.width
                    y: (leftHeader.visible ? leftHeader.height : 0) + (adminBar.visible ? adminBar.height : 0)
                    visible: !win.pane.open && !win.ops.trash && ["grid", "list", "columns"].indexOf(win.folder.page) >= 0
                    chips: win.folder.chips || []
                    summary: win.folder.summary || ""
                }

                FolderGrid {
                    anchors.top: leftHeader.visible ? leftHeader.bottom : (chips.visible ? chips.bottom : (trashBar.visible ? trashBar.bottom : (adminBar.visible ? adminBar.bottom : parent.top)))
                    anchors.bottom: parent.bottom
                    width: parent.width
                    visible: win.folder.page === "grid"
                    // Rows come from the grid's own list model (P14-T88);
                    // this is the version it takes them at.
                    rowsVersion: p.rows
                    selection: win.selection
                    thumbs: win.thumbs
                    counts: win.counts
                    metrics: win.folder.metrics || ({ folder: 168, file: 240, gap: 18 })
                    groupBy: win.folder.groupBy || "none"
                    location: win.folder.uri || ""
                    renaming: win.ops.renaming || ""
                    anchor: win.folder.anchor === undefined ? -1 : win.folder.anchor
                    previewShown: !!win.preview.visible
                    onItemMenu: pos => win.itemMenuAt(pos)
                }
                // Made the first time this view is chosen (P14-T84).
                LazyPage {
                    anchors.top: leftHeader.visible ? leftHeader.bottom : (chips.visible ? chips.bottom : (trashBar.visible ? trashBar.bottom : (adminBar.visible ? adminBar.bottom : parent.top)))
                    anchors.bottom: parent.bottom
                    width: parent.width
                    wanted: win.folder.page === "list"
                    FolderList {
                        items: visible ? win.items : []
                        selection: win.selection
                        anchor: win.folder.anchor === undefined ? -1 : win.folder.anchor
                        renaming: win.ops.renaming || ""
                        fit: !!win.prefs.listFit
                        columns: win.prefs.listColumns || ""
                        onItemMenu: pos => win.itemMenuAt(pos)
                    }
                }
                // Made the first time this view is chosen (P14-T84).
                LazyPage {
                    anchors.top: leftHeader.visible ? leftHeader.bottom : (chips.visible ? chips.bottom : (trashBar.visible ? trashBar.bottom : (adminBar.visible ? adminBar.bottom : parent.top)))
                    anchors.bottom: parent.bottom
                    width: parent.width
                    wanted: win.folder.page === "columns"
                    ColumnView {
                        columns: win.folder.columns || ({ before: [], title: "", peek: null })
                        items: visible ? win.items : []
                        selection: win.selection
                        anchor: win.folder.anchor === undefined ? -1 : win.folder.anchor
                        renaming: win.ops.renaming || ""
                        onItemMenu: pos => win.itemMenuAt(pos)
                    }
                }
                StatusPage {
                    anchors.fill: parent
                    visible: !!win.folder.page && ["grid", "list", "columns"].indexOf(win.folder.page) < 0
                    loading: win.folder.page === "loading"
                    icon: win.folder.statusIcon || "folder"
                    title: win.folder.statusTitle || ""
                    text: win.folder.statusText || ""
                    action: win.folder.statusAction || null
                    onClearFilter: { header.filterField.text = ""; content.forceActiveFocus() }
                }
            }

            // A workspace page covers the folder while it is open.
            LazyPage {
                z: 20
                anchors.fill: parent
                wanted: !!win.workspace.open
                WorkspacePage {
                    model: win.workspace
                }
            }

            // Tool pages (Phase 5) cover the folder too.
            LazyPage {
                z: 21
                anchors.fill: parent
                wanted: win.tools.page === "clean"
                CleanPage {
                    model: win.tools.clean || ({ cards: [], groups: [], disk: { looking: true }, admin: { rows: [] } })
                    cloudUnused: win.cloud.unused || []
                }
            }

            LazyPage {
                z: 21
                anchors.fill: parent
                wanted: win.tools.page === "installed"
                InstalledPage {
                    model: win.tools.installed || ({ looking: true, tools: [], filters: [], packages: [] })
                }
            }

            LazyPage {
                z: 21
                anchors.fill: parent
                wanted: win.tools.page === "agents"
                AgentsPage {
                    model: win.tools.agents || ({ looking: true, servers: [], projects: [] })
                }
            }

            LazyPage {
                z: 21
                anchors.fill: parent
                wanted: win.tools.page === "bookmarks"
                BookmarksPage {
                    model: win.tools.bookmarks || ({ cards: [], tags: [] })
                }
            }

            LazyPage {
                z: 21
                anchors.fill: parent
                wanted: win.tools.page === "markdown"
                MarkdownPage {
                    model: win.tools.markdown || ({ name: "" })
                }
            }

            LazyPage {
                z: 21
                anchors.fill: parent
                wanted: String(win.tools.page || "").startsWith("cloud-")
                CloudPage {
                    cloud: win.cloud
                }
            }

            LazyPage {
                z: 21
                anchors.fill: parent
                wanted: ["recent", "starred", "tagged"].indexOf(win.tools.page) >= 0
                FileListPage {
                    model: win.tools.files || ({ title: "", items: [] })
                }
            }

            LazyPage {
                z: 21
                anchors.fill: parent
                wanted: win.tools.page === "archive"
                ArchivePage {
                    model: win.tools.archive || ({ name: "", crumbs: [], items: [] })
                }
            }

            LazyPage {
                z: 21
                anchors.fill: parent
                wanted: win.tools.page === "about"
                AboutPage {
                    model: win.tools.about || ({ looking: true, sections: [] })
                }
            }

            // The second pane, made the first time dual pane opens (P14-T84).
            LazyPage {
                wanted: !!win.pane.open
                x: body.stacked ? 0 : content.width
                y: body.stacked ? content.height : 0
                width: body.stacked ? parent.width : parent.width - content.width
                height: body.stacked ? parent.height - content.height : parent.height
                RightPane {
                    model: win.pane
                    // The button goes with the pane: the keys go back to the
                    // folder that stays.
                    onCloseRequested: { p.activate("win.dual-pane", ""); content.forceActiveFocus() }
                }
            }

            PreviewPane {
                id: previewPane
                Keys.onEscapePressed: content.forceActiveFocus()
                anchors.right: parent.right
                width: Math.max(body.previewWidth, 0)
                height: parent.height
                visible: width > 1
                model: win.preview
                clip: true
            }
        }

        Rectangle {
            id: statusBar
            visible: !win.covered
            anchors.bottom: parent.bottom
            width: parent.width
            height: win.pane.open ? 50 : 30
            color: Theme.pane
            Rectangle { width: parent.width; height: 1; color: Theme.line }
            // Dual pane: copy and move across, with their keys (reference footer).
            Row {
                visible: !!win.pane.open
                anchors.left: parent.left; anchors.leftMargin: 14; anchors.verticalCenter: parent.verticalCenter
                spacing: 8
                PillButton { implicitHeight: 30; primary: true
                             text: p.t("Copy to “") + (win.pane.target || "") + "”   F5"
                             onClicked: p.activate("win.copy-across", "") }
                PillButton { implicitHeight: 30; text: p.t("Move   F6"); onClicked: p.activate("win.move-across", "") }
            }
            Text {
                visible: !!win.pane.open
                anchors.right: parent.right; anchors.rightMargin: 18; anchors.verticalCenter: parent.verticalCenter
                text: p.t("Tab switches pane · drag to move, Ctrl-drag to copy")
                color: Theme.muted; font.pixelSize: Theme.px(12)
            }
            Text {
                visible: !win.pane.open
                anchors.left: parent.left; anchors.leftMargin: 22; anchors.verticalCenter: parent.verticalCenter
                text: (Theme.shortStatus ? win.folder.statusShort : win.folder.status) || ""
                color: Theme.muted
                font.pixelSize: Theme.px(12)
                Accessible.role: Accessible.StatusBar
                Accessible.name: text
            }
        }

        Toast { id: toast }

        // Selection changes said out loud (WCAG 4.1.3; UX_GUIDELINES F4,
        // T17): "3 items selected", a moment after the last change, so a run
        // of Shift+arrows is read once, not at every step.
        Item {
            id: selectionNews
            property string text: ""
            // Shown only while it has news, then gone, as an alert should
            // be: Orca reads it as it appears. An Item draws nothing, so
            // being shown costs nothing on screen.
            visible: text !== ""
            width: 1; height: 1
            Accessible.role: Accessible.AlertMessage
            Accessible.name: text
            Timer {
                id: selectionNewsTimer
                interval: 350
                onTriggered: {
                    const n = win.selectedCount
                    selectionNews.text = n === 0 ? p.t("Nothing selected")
                                       : n === 1 ? p.t("1 item selected")
                                       : n + p.t(" items selected")
                    selectionNewsGone.restart()
                }
            }
            Timer { id: selectionNewsGone; interval: 3000; onTriggered: selectionNews.text = "" }
            Connections {
                target: win
                function onSelectedCountChanged() { selectionNewsTimer.restart() }
            }
        }
    }

    // --- context menus (P2-T10) ---------------------------------------------------
    // The folder an item menu is about (one selected folder), else "".
    function menuFolderPath() {
        return win.folder.selectedFolder || ""
    }

    function itemMenuAt(pos) {
        if (!win.selection[pos]) p.pick(pos, 0)
        content.forceActiveFocus()
        itemMenu.ensure().popup()
    }
    readonly property int selectedCount: Object.keys(win.selection).length
    // Inside a OneDrive folder: sharing, versions, and (on demand) keeping
    // files on this device or freeing their space (plan §4.3), in a submenu.
    function cloudMenu() {
        if (!win.cloudHere) return []
        const one = win.selectedCount === 1
        let items = [
            { text: p.t("Share…"), icon: "share", action: "win.cloud-share-ask", param: "", enabled: one },
            { text: p.t("Copy Link"), icon: "link", action: "win.cloud-copy-link", param: "", enabled: one },
            { text: p.t("Manage Access…"), icon: "people", action: "win.cloud-access-ask", param: "", enabled: one },
            { text: p.t("View Online"), icon: "globe", action: "win.cloud-view-online", param: "", enabled: one },
            { text: p.t("Version History…"), icon: "history", action: "win.cloud-versions-ask", param: "",
              enabled: one && !win.folder.selectedFolder }
        ]
        if (win.cloudHere.mode === "on-demand") items = items.concat([
            { separator: true },
            { text: p.t("Always Keep on This Device"), icon: "available", action: "win.cloud-pin", param: JSON.stringify({ state: "pinned" }) },
            { text: p.t("Free Up Space"), icon: "cloud-online", action: "win.cloud-pin", param: JSON.stringify({ state: "online" }) }
        ])
        return [{ text: p.t("OneDrive"), icon: "cloud", submenu: items }]
    }
    // Laid out like Windows 11's: the commonest commands as large buttons on
    // top, then the rest with icons and shortcuts, less common ones in
    // submenus. What does not apply to the selection is left out.
    // Both menus are made the first time they open (P14-T84), then kept.
    LazyPage {
        id: itemMenu
        ownsVisibility: true
        MenuPopup {
            id: itemMenuPopup
            context: true
            readonly property bool one: win.selectedCount === 1
            readonly property var workspaces: win.sidebar.workspaces || []
            quick: win.ops.trash ? [] : [
                { text: p.t("Cut"), icon: "scissors", action: "win.cut", param: "" },
                { text: p.t("Copy"), icon: "copy", action: "win.copy", param: "" },
                { text: p.t("Rename"), a11y: p.t("Rename…"), icon: "pencil", action: "win.rename", param: "", enabled: itemMenuPopup.one },
                { text: p.t("Share"), a11y: p.t("Share…"), icon: "share", action: "win.cloud-share-ask", param: "",
                  enabled: itemMenuPopup.one, visible: !!win.cloudHere },
                { text: p.t("Trash"), a11y: p.t("Move to Trash"), icon: "trash", action: "win.trash", param: "" }
            ]
            model: win.ops.trash ? [
                { text: p.t("Put Back"), icon: "undo", action: "win.restore", param: "" },
                { text: p.t("Delete Permanently…"), icon: "trash", action: "win.delete-ask", param: "" }
            ] : [
                { text: p.t("Open"), icon: "open", action: "win.open-selected", param: "" },
                { text: p.t("Open With…"), icon: "open-with", action: "win.open-with", param: "", enabled: itemMenuPopup.one },
                { text: p.t("Open in New Tab"), icon: "plus", action: "win.open-in-new-tab", param: "",
                  visible: itemMenuPopup.one && !!win.folder.selectedFolder },
                { text: p.t("Open as Administrator"), icon: "shield", action: "win.admin-open", param: "",
                  visible: itemMenuPopup.one && !!win.folder.canAdmin },
                { text: p.t("Look Inside"), icon: "eye", action: "win.archive-open", param: "",
                  visible: itemMenuPopup.one && !!win.folder.selectionArchives },
                { text: p.t("Extract Here"), icon: "extract", action: "win.extract-here", param: "", visible: !!win.folder.selectionArchives },
                { text: p.t("Compress…"), icon: "box", action: "win.compress-ask", param: "" },
                // Pivot inside Steward, or installed on its own (P14-T116).
                { text: win.prefs.pivot ? p.t("Convert…") : p.t("Convert with Pivot…"), icon: "convert", action: "win.pivot-convert", param: "",
                  visible: (!!win.prefs.pivot || win.prefs.pivotInstalled === true) && win.prefs.pivotEnabled !== false },
                { text: p.t("Tools…"), icon: "tools", action: "win.pivot-tools", param: "",
                  visible: !!win.prefs.pivot && win.prefs.pivotEnabled !== false },
                { separator: true },
                { text: p.t("Copy as Path"), icon: "copy", action: "win.copy-path", param: "" },
                { text: p.t("Duplicate"), icon: "duplicate", action: "win.duplicate", param: "" },
                { text: win.folder.selectionStarred ? p.t("Unstar") : p.t("Star"), icon: "star", action: "win.star", param: "" },
                { tags: win.folder.tagColours || [], chosen: win.folder.selectionTags || [],
                  visible: (win.folder.tagColours || []).length > 0 },
                { text: p.t("Remove Tags"), icon: "close", action: "win.tag-clear", param: "",
                  visible: (win.folder.tagColours || []).length > 0 && (win.folder.selectionTags || []).length > 0 },
                { text: p.t("Symbol and Colour…"), icon: "palette", action: "win.folder-style-ask", param: "", enabled: itemMenuPopup.one },
                { separator: true },
                { text: p.t("Open in Terminal"), icon: "terminal", action: "win.open-terminal", param: win.menuFolderPath(),
                  visible: win.menuFolderPath() !== "" },
                { text: p.t("Open in Editor"), icon: "code", action: "win.open-editor", param: win.menuFolderPath(),
                  visible: win.menuFolderPath() !== "" },
                { separator: true },
                { text: p.t("Add to Holding"), icon: "box", action: "win.shelf-hold", param: "" },
                { text: p.t("Pin to Shelf"), icon: "pin", action: "win.shelf-pin", param: win.menuFolderPath(),
                  visible: win.menuFolderPath() !== "" },
                { text: p.t("Add to Workspace"), icon: "briefcase", visible: itemMenuPopup.workspaces.length > 0,
                  submenu: itemMenuPopup.workspaces.map(w => ({ text: w.name, action: "win.workspace-add", param: String(w.id) })) },
                { separator: true },
                { text: p.t("Properties"), icon: "info", action: "win.properties", param: "", enabled: itemMenuPopup.one },
                { text: p.t("Delete Permanently…"), icon: "trash", action: "win.delete-ask", param: "" }
            ].concat(win.cloudMenu())
        }
    }
    LazyPage {
        id: backgroundMenu
        ownsVisibility: true
        MenuPopup {
            context: true
            model: win.ops.trash ? [
                { text: p.t("Empty Trash…"), icon: "trash", action: "win.empty-trash", param: "" },
                { text: p.t("Select All"), icon: "select-all", action: "win.select-all", param: "" }
            ] : [
                { text: p.t("View"), icon: "grid", submenu: [
                    { text: p.t("Grid"), action: "win.view-mode", param: "grid", checked: (win.folder.viewMode || "grid") === "grid" },
                    { text: p.t("List"), action: "win.view-mode", param: "list", checked: win.folder.viewMode === "list" },
                    { text: p.t("Columns"), action: "win.view-mode", param: "columns", checked: win.folder.viewMode === "columns" },
                    { text: p.t("Size Columns to Fit"), action: "win.list-fit", param: "", checked: !!win.prefs.listFit,
                      visible: win.folder.viewMode === "list" },
                    { separator: true },
                    { text: p.t("Larger"), action: "win.zoom-in", param: "" },
                    { text: p.t("Smaller"), action: "win.zoom-out", param: "" },
                    { text: p.t("Normal Size"), action: "win.zoom-reset", param: "" }
                ] },
                { text: p.t("Sort By"), icon: "sort", submenu: [
                    { text: p.t("Name"), action: "win.sort-by", param: "name", checked: win.folder.sort === "name" },
                    { text: p.t("Size"), action: "win.sort-by", param: "size", checked: win.folder.sort === "size" },
                    { text: p.t("Modified"), action: "win.sort-by", param: "modified", checked: win.folder.sort === "modified" },
                    { text: p.t("Created"), action: "win.sort-by", param: "created", checked: win.folder.sort === "created" },
                    { text: p.t("Kind"), action: "win.sort-by", param: "kind", checked: win.folder.sort === "kind" },
                    { separator: true },
                    { text: p.t("Descending"), action: "win.sort-descending", param: "", checked: !!win.folder.descending }
                ] },
                { text: p.t("Reload"), icon: "sync", action: "win.reload", param: "" },
                { separator: true },
                { text: win.ops.undo ? p.t("Undo ") + win.ops.undo : p.t("Undo"), icon: "undo", action: "win.undo", param: "",
                  visible: !!win.ops.undo },
                { text: p.t("Paste"), icon: "paste", action: "win.paste", param: "" },
                { text: p.t("New Folder"), icon: "folder-plus", action: "win.new-folder", param: "" },
                (win.folder.templates || []).length === 0
                    ? { text: p.t("New Document"), icon: "document", action: "win.new-file", param: "" }
                    : { text: p.t("New Document"), icon: "document", submenu: [
                          { text: p.t("Empty Document"), action: "win.new-file", param: "" },
                          { separator: true }
                      ].concat(win.folder.templates.map(t => ({ text: t.label, action: "win.new-file", param: t.path }))) },
                { separator: true },
                { text: p.t("Open in Terminal"), icon: "terminal", action: "win.open-terminal", param: "" },
                { text: p.t("Open in Editor"), icon: "code", action: "win.open-editor", param: "" },
                { text: p.t("Open as Administrator"), icon: "shield", action: "win.admin-open", param: win.folder.path || "",
                  visible: !!win.folder.canAdmin },
                { separator: true },
                { text: p.t("Select All"), icon: "select-all", action: "win.select-all", param: "" },
                { text: p.t("Select Matching…"), icon: "select-all", action: "win.select-matching-ask", param: "" },
                { text: p.t("Properties"), icon: "info", action: "win.properties", param: "" },
                { text: p.t("Show Hidden Files"), icon: "eye", action: "win.show-hidden", param: "", checked: !!win.prefs.showHidden }
            ]
        }
    }

    // --- search and Peek (Phase 3) ---------------------------------------------
    // Both are made the first time they open (P14-T84): Peek brings in Qt
    // Multimedia, which most launches never need.
    LazyPage {
        id: searchOverlay
        anchors.fill: parent
        z: 90
        wanted: !!win.search.open
        ownsVisibility: true
        SearchOverlay { model: win.search
                        cloud: win.cloud.results && win.cloud.results.query === (win.search.query || "") ? win.cloud.results : null }
    }
    LazyPage {
        id: peekOverlay
        anchors.fill: parent
        z: 95
        wanted: !!win.peek.open
        ownsVisibility: true
        PeekOverlay { model: win.peek }
    }

    // --- dialogs ---------------------------------------------------------------
    LazyDialog { name: "about"
        AboutDialog { version: p.version } }
    LazyDialog { name: "welcome"
        WelcomeDialog { info: win.dialogData; prefs: win.prefs; cardWidth: 640 } }
    LazyDialog { name: "whats-new"
        WhatsNewDialog { info: win.dialogData } }
    LazyDialog { name: "stop-server"
        StopServerDialog { info: win.dialogData } }
    // The Shelf: a window of its own (P8-T01).
    // Made the first time the Shelf opens (P14-T64), like the dialogs below.
    Loader {
        id: shelfWindow
        readonly property var model: (win.tools || {}).shelf || ({ open: false })
        active: false
        onModelChanged: if (model.open) active = true
        Component.onCompleted: if (model.open) active = true
        sourceComponent: ShelfWindow { model: shelfWindow.model }
    }
    LazyDialog { name: "bookmark-add"
        AddLinkDialog { info: win.dialogData } }
    LazyDialog { name: "bookmark-edit"
        BookmarkDialog { info: win.dialogData } }
    LazyDialog { name: "toolbar"
        ToolbarDialog { prefs: win.prefs } }
    LazyDialog { name: "collection-new"
        CollectionDialog { info: win.dialogData } }
    LazyDialog { id: prefsDialog; name: "preferences"
        PreferencesDialog { prefs: win.prefs; accels: win.accels; cloud: win.cloud; info: win.dialogData } }
    // OneDrive (ADR 0017)
    LazyDialog { name: "cloud-account"
        CloudAccountDialog { info: win.dialogData; cloud: win.cloud } }
    LazyDialog { name: "cloud-folders"
        CloudFoldersDialog { info: win.dialogData; cloud: win.cloud } }
    LazyDialog { name: "cloud-share"
        CloudShareDialog { info: win.dialogData; cloud: win.cloud } }
    LazyDialog { name: "cloud-access"
        CloudAccessDialog { info: win.dialogData; cloud: win.cloud } }
    LazyDialog { name: "cloud-versions"
        CloudVersionsDialog { info: win.dialogData; cloud: win.cloud } }
    LazyDialog { name: "cloud-deletions"
        CloudDeletionsDialog { info: win.dialogData } }
    LazyDialog { name: "cloud-signout"
        CloudSignOutDialog { info: win.dialogData } }
    LazyDialog { name: "cloud-libraries"
        CloudLibrariesDialog { info: win.dialogData; cloud: win.cloud } }
    LazyDialog { name: "shortcuts"
        ShortcutsDialog { accels: win.accels } }
    LazyDialog { name: "open-with"
        OpenWithDialog { info: win.dialogData } }
    LazyDialog { name: "clash"
        ClashDialog { info: win.dialogData } }
    LazyDialog { name: "empty-trash"
        EmptyTrashDialog { info: win.dialogData } }
    // Everyday basics (P11-T36, T37, T39).
    LazyDialog { name: "compress"
        CompressDialog { info: win.dialogData } }
    LazyDialog { name: "properties"
        PropertiesDialog { info: win.dialogData } }
    LazyDialog { name: "assistant-plan"
        AssistantPlanDialog { info: win.dialogData } }
    LazyDialog { name: "assistant-activity"
        AssistantActivityDialog { info: win.dialogData } }
    LazyDialog { name: "delete"
        DeleteDialog { info: win.dialogData } }
    LazyDialog { name: "report-bug"
        ReportDialog { info: win.dialogData } }
    LazyDialog { name: "update"
        UpdateDialog { prefs: win.prefs } }
    LazyDialog { name: "tidy"
        TidyDialog { info: win.dialogData } }
    LazyDialog { name: "tips"
        TipsDialog { info: win.dialogData } }
    LazyDialog { name: "select-matching"
        SelectMatchingDialog { info: win.dialogData } }
    LazyDialog { name: "palette"
        CommandPalette { info: win.dialogData } }
    LazyDialog { name: "workspace-new"
        WorkspaceDialog { info: win.dialogData; editing: false } }
    LazyDialog { name: "folder-style"
        FolderStyleDialog { info: win.dialogData } }
    LazyDialog { name: "workspace-edit"
        WorkspaceDialog { info: win.dialogData; editing: true } }

    // Pivot inside Steward (PV3): the conversion wheel, above everything.
    // Only builds with the `pivot` feature have the layer (prefs.pivot).
    // Hidden until a drag or a command opens it, so it is made in the
    // background after the first frame, not before it (P14-T95).
    Loader {
        id: pivotLayer
        anchors.fill: parent
        z: 1000
        asynchronous: true
        active: !!win.prefs.pivot
        source: "qrc:/pivot/PivotLayer.qml"
        onLoaded: {
            item.prefs = Qt.binding(() => win.prefs)
            item.dragging = Qt.binding(() => win.pivotDrag)
        }
    }
}
