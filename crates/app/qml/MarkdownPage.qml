// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import QtQuick.Controls.Basic

// The Markdown page (P7-T07, P11-T18): Preview, Edit and Split, the outline
// of the headings, and Save and Revert. The preview is rich text the app
// renders from the Markdown (comrak, as GitHub reads it; code colours by
// syntect; sanitized by ammonia), in this window's colours: no web engine,
// no scripts, no network.
Rectangle {
    id: root
    property var model: ({ name: "" })
    readonly property string mode: model.mode || "preview"
    readonly property bool showEditor: mode !== "preview"
    readonly property bool showPreview: mode !== "edit"
    color: Theme.pane
    Accessible.role: Accessible.Pane
    Accessible.name: p.t("Markdown")

    // The editor takes the text only when the file is (re)loaded, so typing
    // never moves the cursor.
    property int loaded: -1
    property bool loading: false
    function reload() {
        if (!visible || model.load === undefined || model.load === loaded) return
        loading = true
        editor.text = model.text || ""
        loading = false
        loaded = model.load
    }
    onModelChanged: reload()
    onVisibleChanged: { reload(); sendTheme() }

    // The window's colours for the renderer, opaque, as #rrggbb.
    function solid(c) { return Theme.solid(c) }
    function tint(c, a) { return Theme.tint(c, a) }
    readonly property string themeJson: JSON.stringify({
        ink: solid(Theme.ink), muted: solid(Theme.muted), link: solid(Theme.accentText),
        line: tint(Theme.ink, 0.16), code: solid(Theme.sunken), mark: tint(Theme.warning, 0.3),
        roles: [Theme.ink, Theme.faint, Theme.successText, Theme.dangerText, Theme.accentText, Theme.warning, Theme.ink].map(solid),
        alerts: [Theme.infoText, Theme.successText, Theme.importantText, Theme.warning, Theme.dangerText]
                    .map(c => [solid(c), tint(c, 0.09)]),
        // Rounded, so resizing the window does not render on every pixel.
        maxImage: Math.max(80, Math.floor(preview.width / 40) * 40)
    })
    function sendTheme() { if (visible) p.activate("win.md-theme", themeJson) }
    onThemeJsonChanged: sendTheme()
    // Made the first time it is opened (LazyPage, P14-T84): load the file then too.
    Component.onCompleted: { reload(); sendTheme() }

    // Where a piece of text starts in the preview, searching from `from`;
    // -1 if it is not there.
    function find(needle, from) {
        if (!needle) return -1
        return preview.getText(0, preview.length).indexOf(needle, from)
    }
    function scrollPreview(at) {
        if (at < 0) return
        const y = preview.y + preview.positionToRectangle(at).y - 12
        previewFlick.contentY = Math.max(0, Math.min(y, previewFlick.contentHeight - previewFlick.height))
    }
    // A link to a heading or a footnote ("#install"): the anchors come in
    // document order, so each is looked for after the one before.
    function scrollToAnchor(name) {
        let from = 0
        for (const a of (model.anchors || [])) {
            const at = find(a.needle, from)
            if (at >= 0) from = at
            if (a.name === name) { scrollPreview(at); return }
        }
    }
    function follow(link) {
        if (link.startsWith("#")) scrollToAnchor(decodeURIComponent(link.slice(1)))
        else p.activate("win.md-link", link)
    }

    // Outline: jump to a heading.
    function jump(line) {
        if (showEditor) {
            const lines = editor.text.split("\n")
            let at = 0
            for (let i = 0; i < line && i < lines.length; i++) at += lines[i].length + 1
            editor.cursorPosition = at
            const r = editor.positionToRectangle(at)
            editorFlick.contentY = Math.max(0, Math.min(r.y - 12, editorFlick.contentHeight - editorFlick.height))
        }
        if (showPreview) {
            // The heading's own text, found in order from the first heading.
            const headings = model.outline || []
            let from = 0, at = -1
            for (let i = 0; i < headings.length; i++) {
                at = find(headings[i].text, from)
                if (at >= 0) from = at
                if (headings[i].line === line) break
            }
            scrollPreview(at)
        }
    }

    // --- toolbar --------------------------------------------------------------
    Item {
        id: bar
        width: parent.width; height: 60
        Segmented {
            x: 24; anchors.verticalCenter: parent.verticalCenter
            name: p.t("View")
            options: [{ id: "preview", label: p.t("Preview") }, { id: "edit", label: p.t("Edit") },
                      { id: "split", label: p.t("Split") }]
            current: root.mode
            onPicked: id => p.activate("win.md-mode", id)
        }
        Row {
            anchors.right: parent.right; anchors.rightMargin: 24; anchors.verticalCenter: parent.verticalCenter
            spacing: 10
            Text {
                visible: !!root.model.modified
                anchors.verticalCenter: parent.verticalCenter
                text: p.t("Unsaved changes")
                color: Theme.muted; font.pixelSize: Theme.px(13)
                Accessible.role: Accessible.StaticText; Accessible.name: text
            }
            PillButton { text: p.t("Revert"); enabled: !!root.model.modified; implicitHeight: 32
                         onClicked: p.activate("win.md-revert", "") }
            PillButton { text: p.t("Save"); primary: true; enabled: !!root.model.modified; implicitHeight: 32
                         onClicked: p.activate("win.md-save", "") }
        }
        Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: 1; color: Theme.line }
    }

    // --- outline ----------------------------------------------------------------
    Rectangle {
        id: outline
        anchors.top: bar.bottom; anchors.bottom: parent.bottom
        width: (root.model.outline || []).length > 0 ? 230 : 0
        visible: width > 0
        color: Theme.sunken
        Text {
            x: 18; y: 16
            text: p.t("Outline"); color: Theme.muted
            font.pixelSize: Theme.px(12); font.weight: Font.DemiBold; font.capitalization: Font.AllUppercase
        }
        ListView {
            x: 8; y: 42
            width: parent.width - 16; height: parent.height - 50
            clip: true
            model: root.model.outline || []
            Accessible.role: Accessible.List
            Accessible.name: p.t("Outline")
            delegate: Rectangle {
                required property var modelData
                width: ListView.view.width; height: 30
                radius: 8
                color: hover.hovered ? Theme.track : "transparent"
                Accessible.role: Accessible.ListItem
                Accessible.name: modelData.text
                Accessible.onPressAction: root.jump(modelData.line)
                Text {
                    x: 10 + (parent.modelData.level - 1) * 12
                    width: parent.width - x - 8
                    anchors.verticalCenter: parent.verticalCenter
                    text: parent.modelData.text; elide: Text.ElideRight
                    color: parent.modelData.level === 1 ? Theme.ink : Theme.muted
                    font.pixelSize: Theme.px(13); font.weight: parent.modelData.level === 1 ? Font.DemiBold : Font.Normal
                }
                HoverHandler { id: hover }
                TapHandler { onTapped: root.jump(parent.modelData.line) }
            }
        }
    }

    // --- editor -------------------------------------------------------------------
    Item {
        id: body
        anchors.top: bar.bottom; anchors.bottom: parent.bottom
        anchors.left: outline.right; anchors.right: parent.right
        readonly property real half: root.showEditor && root.showPreview ? width / 2 : width

        Flickable {
            id: editorFlick
            visible: root.showEditor
            width: body.half; height: body.height
            clip: true
            contentHeight: editor.implicitHeight
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }
            TextArea.flickable: TextArea {
                id: editor
                Accessible.name: p.t("Markdown text")
                font.family: "monospace"
                font.pixelSize: Theme.px(14)
                color: Theme.ink
                selectionColor: Theme.alpha(Theme.accent, 0.35)
                selectedTextColor: Theme.ink
                wrapMode: TextArea.Wrap
                padding: 24
                background: null
                onTextChanged: if (!root.loading) p.activate("win.md-edit", text)
            }
        }
        Rectangle {
            visible: root.showEditor && root.showPreview
            x: body.half; width: 1; height: body.height; color: Theme.line
        }

        // --- preview -------------------------------------------------------------
        Flickable {
            id: previewFlick
            visible: root.showPreview
            x: root.showEditor ? body.half + 1 : 0
            width: body.width - x; height: body.height
            clip: true
            contentHeight: preview.contentHeight + 48
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }
            TextEdit {
                id: preview
                x: 32; y: 24
                width: Math.min(previewFlick.width - 64, 860)
                readOnly: true
                selectByMouse: true
                textFormat: TextEdit.RichText
                text: root.model.preview || ""
                baseUrl: root.model.base || ""
                wrapMode: TextEdit.Wrap
                color: Theme.ink
                selectionColor: Theme.alpha(Theme.accent, 0.35)
                selectedTextColor: Theme.ink
                font.pixelSize: Theme.px(15)
                Accessible.name: p.t("Preview")
                onLinkActivated: link => root.follow(link)
                HoverHandler { cursorShape: preview.hoveredLink ? Qt.PointingHandCursor : Qt.IBeamCursor }
            }
        }
    }
}
