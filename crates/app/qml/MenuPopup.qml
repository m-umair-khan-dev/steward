// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import QtQuick.Controls.Basic

// A menu in our style.
//
// model: entries, top to bottom:
//   { text, action, param, icon, checked, enabled, visible, keys }
//   { separator: true }
//   { text, icon, enabled, submenu: [entries] }   (opens beside the menu)
//   { tags: [{ id, a11y }], chosen: [ids] }        (a row of colour dots, P11-T49)
//   { text, choices: [{ icon, a11y, action, param, checked }] }
//                                                   (one of a few, as icons in a row)
// quick: a row of large buttons above the list, for the commonest commands:
//   { text, a11y, icon, action, param, enabled, visible }
//
// The menu adapts to what it holds: entries with `visible: false` are left
// out, and so are the separators they leave doubled or at the ends; the icon
// column only appears when an entry has an icon or a tick; shortcuts are read
// from the shortcut table (the user's own keys included) unless an entry gives
// `keys`; the width follows the longest label and its shortcut, within the
// window; a long menu scrolls; submenus open on whichever side has room.
Menu {
    id: root
    property var model: []
    property var quick: []
    // Set on a submenu: the icon of the entry that opens it.
    property string iconName: ""
    // Set when a button opens the menu below it: where the button's middle
    // is, from the menu's left edge. The menu then points at the button and
    // grows out of it.
    property real pointAt: -1

    // A context menu (right click, Menu key) leaves out what can't be done
    // here rather than showing it dimmed; Cut, Copy and Paste stay, dimmed,
    // so their place doesn't jump (Apple HIG, Context menus; UX_GUIDELINES
    // F13, T24). Main menus keep dimming, which shows what exists.
    // Where the menu is, for a dialog its entry opens as a popover (T37).
    function noteAnchor() {
        const w = root.parent ? root.parent.Window.window : null
        if (w && w.notePopoverAnchor && root.contentItem) {
            const at = root.contentItem.mapToItem(null, 0, 0)
            w.notePopoverAnchor(at.x + 16, at.y)
        }
    }
    property bool context: false
    readonly property var keepDimmed: ["win.cut", "win.copy", "win.paste"]
    function shown(e) {
        if (!e || e.visible === false) return false
        if (context && e.enabled === false && !e.separator && keepDimmed.indexOf(e.action) < 0) return false
        return true
    }
    readonly property var entries: tidy((model || []).filter(e => shown(e)))
    readonly property var buttons: (quick || []).filter(e => e && e.visible !== false)
    readonly property bool hasLead: built.some(e => !e.separator && !e.tags && (!!e.icon || e.checked !== undefined))
    readonly property bool hasSub: built.some(e => !!e.submenu)

    // Shortcuts by action and parameter, from the same table as the keys.
    readonly property var shortcuts: {
        try { return JSON.parse(p.accels) } catch (error) { return [] }
    }
    function keysFor(entry) {
        if (!entry || entry.separator || entry.submenu || entry.tags || entry.choices) return ""
        if (entry.keys !== undefined) return entry.keys
        const found = shortcuts.find(a => a.action === entry.action && (a.param || "") === (entry.param || ""))
        return found && found.keys.length ? found.keys[0] : ""
    }
    // No separator first, last or twice in a row.
    function tidy(list) {
        const out = []
        for (const e of list) {
            if (e.separator && (!out.length || out[out.length - 1].separator)) continue
            out.push(e)
        }
        while (out.length && out[out.length - 1].separator) out.pop()
        return out
    }

    FontMetrics { id: labelMetrics; font.pixelSize: Theme.px(13) }
    FontMetrics { id: keyMetrics; font.pixelSize: Theme.px(12) }
    readonly property real labelWidth: built.reduce((w, e) => Math.max(w, labelMetrics.advanceWidth(e.text || "")), 0)
    readonly property real keyWidth: built.reduce((w, e) => Math.max(w, keyMetrics.advanceWidth(keysFor(e))), 0)
    readonly property real wanted: 10 + (hasLead ? 28 : 0) + labelWidth + (keyWidth > 0 ? 32 + keyWidth : 0)
                                   + (hasSub ? 22 : 0) + 10 + leftPadding + rightPadding
    readonly property real room: (parent && parent.Window.window ? parent.Window.window.width : 1000) - 2 * margins

    // The large buttons are 66 wide, or wider when a label needs it in the
    // font this desktop uses (Noto Sans on KDE, longer words in German), up
    // to 112; a label longer than that goes onto a second line. The widest
    // label is read from the labels themselves, as drawn: FontMetrics came
    // out narrower than the text (E11-45).
    FontMetrics { id: quickMetrics; font.pixelSize: Theme.px(12) }
    // Natural width by label text, noted by each label as it is made; the
    // list's own buttons pick theirs (rebuilt when undo or paste changes).
    property var quickNatural: ({})
    function noteQuickLabel(text, natural) {
        if (quickNatural[text] === natural) return
        const next = Object.assign({}, quickNatural)
        next[text] = natural
        quickNatural = next
    }
    readonly property real quickLabel: buttons.reduce((w, e) => Math.max(w, quickNatural[e.text || ""] || 0), 0)
    // A label's room is its button less the button's padding (2 a side)
    // and the label's inset (2 a side), plus 2 to spare.
    readonly property real quickWidth: Math.min(112, Math.max(66, Math.ceil(quickLabel) + 10))
    readonly property real quickRow: buttons.length * quickWidth + leftPadding + rightPadding

    width: Math.min(Math.max(220, quickRow, Math.ceil(wanted)),
                    Math.max(220, Math.min(Math.max(420, quickRow), room)))
    padding: 6
    margins: 8
    overlap: 4
    cascade: true
    delegate: itemComponent

    background: Item {
        implicitWidth: 220
        // The point toward the button, under the card so only its tip shows.
        Rectangle {
            visible: root.pointAt >= 0
            x: root.pointAt - width / 2
            y: -width / 2 + 1
            width: 13; height: 13
            rotation: 45
            antialiasing: true
            color: Theme.card
            border.color: Theme.line
        }
        Rectangle {
            anchors.fill: parent
            radius: 12
            color: Theme.card
            border.color: Theme.line
            layer.enabled: Theme.effects
            layer.samplerName: "tex"
            layer.effect: FxShadow { shadowOpacity: 0.22; shadowBlur: 0.8; shadowVerticalOffset: 6 }
        }
        // The point's own line runs into the card's border: cover it there.
        Rectangle {
            visible: root.pointAt >= 0
            x: root.pointAt - 8; y: 1
            width: 16; height: 2
            color: Theme.card
        }
    }
    // Opened from a button: grow out of it.
    transformOrigin: pointAt >= 0 ? (pointAt > width / 2 ? Popup.TopRight : Popup.TopLeft) : Popup.Center
    // No exit transition: a menu closing after the dialog it opened has taken
    // the keys would hand them back to where they were (E11-34).
    enter: pointAt >= 0 ? growIn : null
    Transition {
        id: growIn
        NumberAnimation { property: "opacity"; from: 0; to: 1; duration: 140; easing.type: Easing.OutCubic }
        NumberAnimation { property: "scale"; from: 0.88; to: 1; duration: 200; easing.type: Easing.OutBack; easing.overshoot: 1.2 }
    }

    // One row of the list. Also the row Qt makes for a submenu (subMenu set).
    Component {
        id: itemComponent
        MenuItem {
            id: item
            property var modelData: ({})
            readonly property bool separator: !subMenu && !!modelData.separator
            readonly property string iconName: subMenu ? (subMenu.iconName || "") : (modelData.icon || "")
            readonly property bool ticked: !subMenu && !!modelData.checked
            readonly property string keys: root.keysFor(modelData)

            text: subMenu ? subMenu.title : (modelData.text || "")
            enabled: subMenu ? subMenu.enabled : (!separator && modelData.enabled !== false)
            height: separator ? 9 : 32
            Accessible.name: text
            // Our own tick and chevron are drawn below, not the style's.
            arrow: null
            indicator: null
            onTriggered: if (!subMenu && !separator) { root.noteAnchor(); p.activate(modelData.action, modelData.param || "") }

            // The parts read the entry through `row`, which copes with `item`
            // being null while Qt 6.4 (Ubuntu 24.04) takes a removed row down.
            contentItem: Item {
                id: row
                readonly property bool on: !!item && item.enabled
                readonly property bool separator: !!item && item.separator
                readonly property string iconName: item ? item.iconName : ""
                readonly property bool ticked: !!item && item.ticked
                Rectangle {
                    visible: row.separator
                    anchors.verticalCenter: parent.verticalCenter
                    x: -2; width: parent.width + 4; height: 1; color: Theme.line
                }
                // The icon column: the entry's icon, or its tick when it has none.
                Icon {
                    visible: !row.separator && root.hasLead && (row.iconName !== "" || row.ticked)
                    x: 4
                    anchors.verticalCenter: parent.verticalCenter
                    name: row.iconName || "check"
                    size: row.iconName ? 17 : 15
                    color: !row.on ? Theme.disabled : (row.iconName ? Theme.muted : Theme.accentText)
                }
                Text {
                    visible: !row.separator
                    x: root.hasLead ? 32 : 8
                    width: (tick.visible ? tick.x : tail.x) - x - 12
                    anchors.verticalCenter: parent.verticalCenter
                    text: item ? item.text : ""
                    elide: Text.ElideRight
                    color: row.on ? Theme.ink : Theme.disabled
                    font.pixelSize: Theme.px(13)
                }
                // A tick beside an entry that has an icon of its own. Beside
                // the row below, not in it: Qt 6.4 cannot make it there.
                Icon {
                    id: tick
                    visible: !row.separator && row.ticked && row.iconName !== ""
                    anchors.right: tail.left
                    anchors.rightMargin: tail.width > 0 ? 8 : 0
                    anchors.verticalCenter: parent.verticalCenter
                    name: "check"; size: 15; color: Theme.accentText
                }
                Row {
                    id: tail
                    visible: !row.separator
                    anchors.right: parent.right
                    anchors.rightMargin: 4
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 8
                    Text {
                        visible: !!item && item.keys !== ""
                        anchors.verticalCenter: parent.verticalCenter
                        text: item ? item.keys : ""
                        color: row.on ? Theme.muted : Theme.disabled
                        font.pixelSize: Theme.px(12)
                    }
                    Icon {
                        visible: !!item && !!item.subMenu
                        anchors.verticalCenter: parent.verticalCenter
                        name: "chevron"; size: 13
                        color: row.on ? Theme.muted : Theme.disabled
                    }
                }
            }
            background: Rectangle {
                radius: 8
                color: !!item && item.highlighted && !item.separator ? Theme.hover : "transparent"
            }
        }
    }

    // The row of large buttons: icon over a short label.
    Component {
        id: quickComponent
        Item {
            id: bar
            readonly property real each: Math.floor(width / Math.max(1, root.buttons.length))
            // A label too long for one line gets a second: the row grows by it.
            readonly property bool twoLines: root.quickLabel > each - 8
            width: root.availableWidth
            height: 64 + (twoLines ? Math.ceil(quickMetrics.lineSpacing) : 0)
            Row {
                anchors.top: parent.top
                anchors.horizontalCenter: parent.horizontalCenter
                Repeater {
                    model: root.buttons
                    delegate: MenuItem {
                        id: button
                        required property var modelData
                        width: bar.each
                        height: bar.height - 8
                        // The style pads a menu item's sides; the label's room
                        // is counted with this padding (quickWidth).
                        leftPadding: 2
                        rightPadding: 2
                        text: modelData.text || ""
                        enabled: modelData.enabled !== false
                        // Read by tests and screen readers as the command it is.
                        Accessible.name: modelData.a11y || text
                        // Empty unless the label had to be cut short: then the
                        // whole of it, here and in the tooltip (E11-51).
                        Accessible.description: label.truncated ? text : ""
                        ToolTip.visible: hovered && (keys !== "" || (modelData.a11y || "") !== "" || label.truncated)
                        ToolTip.delay: 600
                        ToolTip.text: (modelData.a11y || text) + (keys !== "" ? "  (" + keys + ")" : "")
                        readonly property string keys: root.keysFor(modelData)
                        arrow: null
                        indicator: null
                        onClicked: {
                            root.noteAnchor()
                            root.dismiss()
                            p.activate(modelData.action, modelData.param || "")
                        }
                        contentItem: Item {
                            Icon {
                                anchors.horizontalCenter: parent.horizontalCenter
                                y: 6
                                name: button.modelData.icon || ""
                                size: 20
                                color: button.enabled ? Theme.ink : Theme.disabled
                            }
                            // The label on one line and unconstrained, in the
                            // label's own font: how wide it wants to be.
                            Text {
                                visible: false
                                text: button.text
                                font: label.font
                                onImplicitWidthChanged: root.noteQuickLabel(text, implicitWidth)
                                Component.onCompleted: root.noteQuickLabel(text, implicitWidth)
                            }
                            Text {
                                id: label
                                anchors.horizontalCenter: parent.horizontalCenter
                                y: 31
                                width: parent.width - 4
                                horizontalAlignment: Text.AlignHCenter
                                wrapMode: Text.WordWrap
                                maximumLineCount: 2
                                elide: Text.ElideRight
                                text: button.text
                                color: button.enabled ? Theme.muted : Theme.disabled
                                font.pixelSize: Theme.px(12)
                            }
                        }
                        background: Rectangle {
                            radius: 8
                            color: button.hovered && button.enabled ? Theme.hover : "transparent"
                        }
                    }
                }
            }
            Rectangle {
                anchors.bottom: parent.bottom
                anchors.bottomMargin: 3
                x: -2; width: parent.width + 4; height: 1; color: Theme.line
            }
        }
    }

    // Colour tags (P11-T49): a dot per colour; a ticked dot is on every
    // selected item, and clicking it takes the colour off.
    Component {
        id: tagComponent
        Item {
            id: tagRow
            property var modelData: ({})
            width: root.availableWidth
            height: 36
            Row {
                anchors.verticalCenter: parent.verticalCenter
                x: 6
                spacing: 4
                Repeater {
                    model: tagRow.modelData.tags || []
                    delegate: MenuItem {
                        id: dot
                        required property var modelData
                        readonly property bool chosen: (tagRow.modelData.chosen || []).indexOf(modelData.id) >= 0
                        width: 24; height: 24
                        text: modelData.a11y
                        Accessible.name: modelData.a11y
                        Accessible.checkable: true
                        Accessible.checked: chosen
                        ToolTip.visible: hovered
                        ToolTip.delay: 500
                        ToolTip.text: modelData.label
                        arrow: null
                        indicator: null
                        onClicked: {
                            root.dismiss()
                            p.activate("win.tag", modelData.id)
                        }
                        contentItem: Item {}
                        background: Rectangle {
                            radius: 12
                            color: Theme.tag(dot.modelData.id)
                            border.width: dot.hovered ? 3 : 0
                            border.color: Theme.alpha(Theme.ink, 0.25)
                            Icon {
                                visible: dot.chosen
                                anchors.centerIn: parent
                                name: "check"; size: 13
                                color: Theme.fillInk(1)
                            }
                        }
                    }
                }
            }
        }
    }

    // One of a few (the style): the label, then each choice as an icon in a
    // pill; the chosen one stands out. Each is a menu item of its own, read
    // by its full name ("Follow System Style", "Light", "Dark").
    Component {
        id: choiceComponent
        Item {
            id: choiceRow
            property var modelData: ({})
            width: root.availableWidth
            height: 44
            Text {
                anchors.verticalCenter: parent.verticalCenter
                x: 10
                text: choiceRow.modelData.text || ""
                color: Theme.ink
                font.pixelSize: Theme.px(13)
            }
            Rectangle {
                id: pill
                anchors.verticalCenter: parent.verticalCenter
                anchors.right: parent.right
                anchors.rightMargin: 6
                width: picks.width + 6; height: 34
                radius: 17
                color: Theme.sunken
                border.color: Theme.line
                Row {
                    id: picks
                    anchors.centerIn: parent
                    spacing: 2
                    Repeater {
                        model: choiceRow.modelData.choices || []
                        delegate: MenuItem {
                            id: pick
                            required property var modelData
                            readonly property bool chosen: !!modelData.checked
                            width: 40; height: 28
                            text: modelData.a11y
                            Accessible.name: modelData.a11y
                            Accessible.checkable: true
                            Accessible.checked: chosen
                            ToolTip.visible: hovered
                            ToolTip.delay: 500
                            ToolTip.text: modelData.a11y
                            arrow: null
                            indicator: null
                            onClicked: {
                                root.noteAnchor()
                                root.dismiss()
                                p.activate(modelData.action, modelData.param || "")
                            }
                            contentItem: Item {
                                Icon {
                                    anchors.centerIn: parent
                                    name: pick.modelData.icon || ""
                                    size: 17
                                    color: pick.chosen ? Theme.accentText : Theme.muted
                                }
                            }
                            background: Rectangle {
                                radius: 14
                                color: pick.chosen ? Theme.card : (pick.hovered ? Theme.hover : "transparent")
                                border.color: pick.chosen ? Theme.line : "transparent"
                            }
                        }
                    }
                }
            }
        }
    }

    // The list, rebuilt when the entries change. Submenus are menus of this
    // same kind, made at run time (a QML type cannot contain itself).
    property Item quickBar: null
    readonly property int offset: quickBar ? 1 : 0
    onButtonsChanged: {
        if (buttons.length && !quickBar) {
            quickBar = quickComponent.createObject(root.contentItem)
            insertItem(0, quickBar)
        } else if (!buttons.length && quickBar) {
            const bar = quickBar
            quickBar = null
            takeItem(0)            // it is always first
            bar.destroy()          // gone at once (see onObjectRemoved)
        }
    }

    // The rows are built from `built`, which catches up with `entries`:
    // at once while the menu is open or about to open, otherwise when the
    // app has been idle for a moment. A closed menu's entries follow the
    // selection, so building on every change made both of the window's menus
    // again on each click and arrow key, and at start-up before the first
    // frame (P14-T69). Opening is no slower: rows that are out of date are
    // built just before the menu shows, as every change used to be.
    property var built: []
    property bool stale: true
    // Set once the window has drawn its first frame; a submenu (no window of
    // its own here) is made later anyway.
    property bool drawn: !(root.parent && root.parent.Window.window)
    function sync() {
        catchUp.stop()
        stale = false
        if (built !== entries) built = entries
    }
    onEntriesChanged: {
        if (root.visible) sync()
        else { stale = true; if (drawn) catchUp.restart() }
    }
    onAboutToShow: if (stale) sync()
    onDrawnChanged: if (drawn && stale) catchUp.restart()
    Timer { id: catchUp; interval: 150; onTriggered: root.sync() }
    Connections {
        target: root.drawn ? null : root.parent.Window.window
        function onFrameSwapped() { root.drawn = true }
    }
    Component.onCompleted: {
        buttonsChanged()
        if (drawn) catchUp.restart()
    }

    // Each row is made with a parent: rows inside the menu's own list (an
    // Item, so Qt has a scene to put them in), submenus under the menu. A
    // row made without one is only shown by the menu, and Qt 6.4 (Ubuntu
    // 24.04) can collect its QML properties while it is on screen ("Cannot
    // find member data"): its icons then lose their name and colour.
    Instantiator {
        model: root.built
        delegate: QtObject {
            required property var modelData
            property var made: null
            property bool isMenu: false
        }
        onObjectAdded: (index, holder) => {
            const e = holder.modelData
            if (e.submenu) {
                const component = Qt.createComponent(Qt.resolvedUrl("MenuPopup.qml"))
                const sub = component.createObject(root, { title: e.text || "", iconName: e.icon || "",
                                                           model: e.submenu, enabled: e.enabled !== false })
                holder.made = sub
                holder.isMenu = true
                root.insertMenu(index + root.offset, sub)
            } else if (e.choices) {
                holder.made = choiceComponent.createObject(root.contentItem, { modelData: e })
                root.insertItem(index + root.offset, holder.made)
            } else if (e.tags) {
                holder.made = tagComponent.createObject(root.contentItem, { modelData: e })
                root.insertItem(index + root.offset, holder.made)
            } else {
                holder.made = itemComponent.createObject(root.contentItem, { modelData: e })
                root.insertItem(index + root.offset, holder.made)
            }
        }
        onObjectRemoved: (index, holder) => {
            // Taken out, then destroyed from QML: that marks the row and
            // everything in it as gone at once, so no binding of theirs runs
            // again. (removeItem destroys later; on Qt 6.4 the row's icons
            // kept answering theme changes until then, "Cannot find member
            // data".)
            const made = holder.made
            if (!made) return
            holder.made = null
            for (let i = 0; i < root.count; ++i) {
                if (holder.isMenu ? root.menuAt(i) === made : root.itemAt(i) === made) {
                    if (holder.isMenu) root.takeMenu(i)
                    else root.takeItem(i)
                    break
                }
            }
            made.destroy()
        }
    }
}
