// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

// One tool's window, over the host's window: a centred title with Close,
// what the files are and what the tool makes, the tool's options (drawn
// from its capabilities entry, so a new tool needs no new window), then
// the job's progress, its results or what went wrong. The main action is
// last in the footer. Every tool uses this frame.
//
// A tool with a "fields" option (Edit Metadata) also gets the file's details:
// read when the window opens, grouped, searchable, editable where the file
// allows, each removable on its own, or all at once. With several files
// only "remove all" is offered.
//
// A tool with an "area" option (Crop) gets the picture (a video's frame)
// with a box on it:
// drag the box or its corners, pick a shape, turn or flip the picture. The
// box is kept as fractions of the turned picture, so it fits every file.
//
// A tool with a "span" option (Trim) gets a timeline: frames across a
// video or a recording's waveform, with a handle at each end, the length
// kept, and exact Start and End times to type.
//
// A tool with a "times" option (Save Frames) gets a scrubber over the same
// timeline with the frame shown, Add Frame, and the chosen frames, each
// removable.
//
// A tool with "cuts" (Split Video) gets the same scrubber with split
// points; the parts between them are clicked to remove or keep them, and
// Equal Clips sets evenly spaced points.
//
// A tool that combines its files (Join Videos) lists them in order, each
// with Move Up and Move Down; the first comes first and sets the size.
//
// A tool with a "covers" option (Redact) gets the picture: drag across it
// to cover a part, drag a part to move it or its corner to size it; each
// part is listed with Remove, and Add Part puts one in the middle. A part
// focused by Tab moves with the arrow keys, sizes with Shift and the arrow
// keys, and goes with Delete. Parts are shown in the colour they will be.
//
// A tool with a "pages" option (Organize Pages) gets the PDF's pages as pictures,
// each with Turn Left, Turn Right, Remove (or Restore), Move Earlier and
// Move Later, and Turn All, Reverse Order and Undo All Changes above them.
// Removed pages stay in place, dimmed, until restored.
//
// A tool with "bleeps" (Bleep Audio) gets a waveform with a bleep lane:
// drag across it, or Add Bleep at the position, to mark a part; each mark
// can be removed.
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
    // Another program's Run opened this window: the job the person starts,
    // or -1 if they close it, goes back to it under this token.
    property int token: -1
    property string failure: ""

    readonly property var files: model && model.files ? model.files : []
    // The files in the order a combining tool uses them.
    property var ordered: []
    readonly property bool combines: !!operation && operation.combines === true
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

    // The file's details, for a tool with a "fields" option.
    readonly property bool hasFields: options.some(o => o.type === "fields")
    property var fieldList: []
    property string fieldsState: ""  // reading, ready or failed
    property string fieldsError: ""
    property string fieldQuery: ""
    readonly property var changes: values.fields || ({})
    readonly property int changeCount: Object.keys(changes).length
    readonly property bool removeAll: values.remove_all === true
    // The box on the picture, for a tool with an "area" option.
    readonly property bool hasArea: options.some(o => o.type === "area")
    readonly property var area: values.area || ({ x: 0, y: 0, w: 1, h: 1 })
    readonly property bool wholeArea: area.x < 0.001 && area.y < 0.001 && area.w > 0.999 && area.h > 0.999
    readonly property int turned: Number(values.rotate || 0)
    readonly property string flipped: values.flip || "none"
    // What the box is drawn on: the picture, or a frame Pivot took from the video.
    property string previewSource: ""
    property string previewState: ""  // reading, ready or failed
    property string previewError: ""

    // The stretch kept, for a tool with a "span" option.
    readonly property bool hasSpan: options.some(o => o.type === "span")
    readonly property var span: values.span || ({ start: 0, end: null })
    property real duration: 0
    property string strip: ""
    property bool stripIsVideo: false
    property string timelineState: ""  // reading, ready or failed
    property string timelineError: ""

    // Moments chosen, for a tool with a "times" option.
    readonly property bool hasTimes: options.some(o => o.key === "times")
    readonly property var times: values.times || []
    property real scrub: 0
    property string frameSource: ""
    property bool frameReading: false
    // Split points and removed parts (each by where it starts), for Split Video.
    readonly property bool hasCuts: options.some(o => o.key === "cuts")
    readonly property var cuts: values.cuts || []
    readonly property var removed: values.removed || []
    readonly property var parts: {
        const starts = [0].concat(cuts)
        return starts.map((start, i) => ({
            start: start,
            end: i + 1 < starts.length ? starts[i + 1] : duration,
            removed: removed.some(r => Math.abs(r - start) < 0.001)
        }))
    }
    readonly property int keptParts: parts.filter(p => !p.removed).length
    // Parts to bleep, for Bleep Audio.
    readonly property bool hasBleeps: options.some(o => o.key === "bleeps")
    readonly property var bleeps: values.bleeps || []
    readonly property bool needsTimeline: hasSpan || hasTimes || hasCuts || hasBleeps
    // A PDF's pages as they will be, for Organize Pages: each {page, rotate,
    // removed}, in the new order.
    readonly property bool hasPages: options.some(o => o.type === "pages")
    property var pageList: []
    property var pagePictures: ({})
    property string pagesState: ""  // reading, ready or failed
    property string pagesError: ""
    readonly property int keptPages: pageList.filter(p => !p.removed).length
    // Parts to cover, for Redact: each {x, y, w, h} in fractions.
    readonly property bool hasCovers: options.some(o => o.type === "covers")
    readonly property var covers: values.covers || []
    readonly property var coverColours: ({ black: "#000000", white: "#ffffff", red: "#e03131",
                                           orange: "#f76707", yellow: "#facc15", green: "#2f9e44",
                                           blue: "#1c7ed6", purple: "#845ef7" })
    readonly property color coverColour: coverColours[values.color] || "#000000"
    // A PDF's parts belong to pages; one page is shown at a time.
    readonly property bool coverPdf: hasCovers && files.length === 1 && files[0].pdf === true
    property int coverPage: 1
    property string coverPageSource: ""
    function showCoverPage(n) {
        coverPage = Math.max(1, Math.min(pageList.length || 1, n))
        coverPageSource = ""
        host.readPagePicture(files[0].uri, coverPage, 1400)
    }

    // Edit Metadata, Crop, Trim and Save Frames need something to change; other tools always can run.
    readonly property bool canRun: (!hasFields || removeAll || changeCount > 0)
                                   && (!hasArea || !wholeArea || turned !== 0 || flipped !== "none")
                                   && (!hasSpan || span.start > 0.0005 || span.end !== null || values.silence === true)
                                   && (!hasTimes || times.length > 0)
                                   && (!hasBleeps || bleeps.length > 0)
                                   && (!hasPages || (values.order || []).length > 0)
                                   && (!hasCovers || covers.length > 0)
                                   && (!hasCuts || (cuts.length > 0 && keptParts > 0
                                                    && (values.result !== "join" || removed.length > 0)))
    // "remove_all" is the editor's own button when there are fields; turning
    // and flipping are the area editor's buttons; Redact's colour is a row
    // of swatches in its editor.
    readonly property var shownOptions: options.filter(o => !(hasFields && o.key === "remove_all")
                                                            && !(hasArea && (o.key === "rotate" || o.key === "flip"))
                                                            && !(hasCovers && o.key === "color"))

    // "Show" on a result: the host decides how (select it in Steward, open
    // the folder elsewhere).
    signal show(string uri)
    signal closed()

    visible: false
    anchors.fill: parent

    // `preset`: option values another program asked for, over the defaults.
    function open(model, operation, folder, preset, answerTo) {
        answer(-1)
        token = answerTo === undefined ? -1 : answerTo
        tool.model = model
        tool.operation = operation
        tool.outputFolder = folder || ""
        const v = {}
        const specs = operation && operation.options ? operation.options : []
        for (let i = 0; i < specs.length; i++)
            v[specs[i].key] = specs[i].default
        fieldList = []
        fieldQuery = ""
        fieldsError = ""
        fieldsState = ""
        ordered = files.slice()
        previewSource = ""
        previewError = ""
        previewState = ""
        duration = 0
        strip = ""
        timelineError = ""
        timelineState = ""
        scrub = 0
        frameSource = ""
        frameReading = false
        pageList = []
        pagePictures = ({})
        pagesError = ""
        pagesState = ""
        if (hasPages && files.length > 0) {
            pagesState = "reading"
            host.readPages(files[0].uri)
        }
        if (needsTimeline && files.length > 0) {
            timelineState = "reading"
            host.readTimeline(files[0].uri)
        }
        coverPage = 1
        coverPageSource = ""
        if (coverPdf) {
            pagesState = "reading"
            host.readPages(files[0].uri)
            host.readPagePicture(files[0].uri, 1, 1400)
        } else if ((hasArea || hasCovers) && files.length > 0) {
            previewState = "reading"
            host.readPreview(files[0].uri)
        }
        if (hasFields) {
            if (files.length === 1) {
                fieldsState = "reading"
                host.readMetadata(files[0].uri)
            } else {
                v.remove_all = true
            }
        }
        for (const key in (preset || {}))
            if (specs.some(s => s.key === key))
                v[key] = preset[key]
        values = v
        job = -1
        failure = ""
        visible = true
        main.forceActiveFocus()
    }
    function setField(key, value) {
        const f = Object.assign({}, changes)
        f[key] = value
        setValue("fields", f)
    }
    function keepField(key) {
        const f = Object.assign({}, changes)
        delete f[key]
        setValue("fields", f)
    }
    function close() {
        if (!visible)
            return
        answer(-1)
        visible = false
        closed()
    }
    function answer(started) {
        if (token < 0)
            return
        host.wheelClosed(token, started)
        token = -1
    }
    // An option with "when" shows only while that other option (itself
    // shown) has one of the listed values.
    function shows(spec) {
        if (!spec || !spec.when)
            return true
        const parent = options.find(o => o.key === spec.when.key)
        if (parent && !shows(parent))
            return false
        return spec.when.values.indexOf(String(values[spec.when.key])) >= 0
    }
    // Turning starts the box again; flipping mirrors it. Flipping both ways
    // is a half turn, since one flip is kept.
    function turn(by) {
        const v = Object.assign({}, values)
        v.rotate = String(((turned + by) % 360 + 360) % 360)
        v.area = { x: 0, y: 0, w: 1, h: 1 }
        values = v
    }
    function flip(way) {
        const v = Object.assign({}, values)
        const a = area
        v.area = way === "horizontal" ? { x: 1 - a.x - a.w, y: a.y, w: a.w, h: a.h }
                                      : { x: a.x, y: 1 - a.y - a.h, w: a.w, h: a.h }
        if (flipped === "none")
            v.flip = way
        else if (flipped === way)
            v.flip = "none"
        else {
            v.flip = "none"
            v.rotate = String((turned + 180) % 360)
        }
        values = v
    }
    // The frame under the scrubber, asked for once it rests a moment.
    function scrubTo(t) {
        scrub = Math.max(0, Math.min(duration, t))
        frameTimer.restart()
    }
    function addFrame() {
        const t = Math.round(scrub * 1000) / 1000
        if (times.some(x => Math.abs(x - t) < 0.001))
            return
        setValue("times", times.concat([t]).sort((a, b) => a - b))
    }
    // A split point where the scrubber is; a part's removal moves with it.
    function addCut() {
        const t = Math.round(scrub * 1000) / 1000
        if (t < 0.05 || t > duration - 0.05 || cuts.some(x => Math.abs(x - t) < 0.05))
            return
        setValue("cuts", cuts.concat([t]).sort((a, b) => a - b))
    }
    function removeCut(t) {
        const v = Object.assign({}, values)
        v.cuts = cuts.filter(x => x !== t)
        v.removed = removed.filter(x => x !== t)
        values = v
    }
    function togglePart(start) {
        const out = removed.some(r => Math.abs(r - start) < 0.001)
        setValue("removed", out ? removed.filter(r => Math.abs(r - start) >= 0.001)
                                : removed.concat([start]).sort((a, b) => a - b))
    }
    function equalClips(count) {
        const v = Object.assign({}, values)
        const c = []
        for (let i = 1; i < count; i++)
            c.push(Math.round(duration * i / count * 1000) / 1000)
        v.cuts = c
        v.removed = []
        values = v
    }
    // A bleep from a to b (either way round), at least a tenth of a second.
    function addBleep(a, b) {
        let start = Math.max(0, Math.min(a, b))
        let end = Math.min(duration, Math.max(a, b))
        if (end - start < 0.1)
            end = Math.min(duration, start + 0.1)
        if (end - start < 0.05)
            return
        const list = bleeps.concat([{ start: Math.round(start * 1000) / 1000,
                                      end: Math.round(end * 1000) / 1000 }])
        setValue("bleeps", list.sort((x, y) => x.start - y.start))
    }
    function removeBleep(index) {
        setValue("bleeps", bleeps.filter((_, i) => i !== index))
    }
    // A part inside the picture, at least a few pixels.
    function placeCover(index, x, y, w, h, least) {
        w = Math.max(least, Math.min(1, w))
        h = Math.max(least, Math.min(1, h))
        const c = { x: Math.max(0, Math.min(1 - w, x)), y: Math.max(0, Math.min(1 - h, y)), w: w, h: h }
        if (coverPdf)
            c.page = index < 0 ? coverPage : covers[index].page
        const list = covers.slice()
        if (index < 0)
            list.push(c)
        else
            list[index] = c
        setValue("covers", list)
    }
    function removeCover(index) {
        setValue("covers", covers.filter((_, i) => i !== index))
    }
    // The new pages: only a change is sent, so "as it is" stays empty.
    function setPages(list) {
        pageList = list
        const changed = list.some((p, i) => p.page !== i + 1 || p.rotate !== 0 || p.removed)
        setValue("order", changed ? list.filter(p => !p.removed).map(p => ({ page: p.page, rotate: p.rotate }))
                                  : [])
    }
    function turnPage(index, by) {
        setPages(pageList.map((p, i) => i !== index ? p
            : { page: p.page, rotate: ((p.rotate + by) % 360 + 360) % 360, removed: p.removed }))
    }
    function turnAllPages(by) {
        setPages(pageList.map(p => ({ page: p.page, rotate: ((p.rotate + by) % 360 + 360) % 360,
                                      removed: p.removed })))
    }
    function togglePage(index) {
        setPages(pageList.map((p, i) => i !== index ? p
            : { page: p.page, rotate: p.rotate, removed: !p.removed }))
    }
    function movePage(index, by) {
        const to = index + by
        if (to < 0 || to >= pageList.length)
            return
        const list = pageList.slice()
        const item = list.splice(index, 1)[0]
        list.splice(to, 0, item)
        setPages(list)
    }
    function reversePages() {
        setPages(pageList.slice().reverse())
    }
    function resetPages(count) {
        const list = []
        for (let i = 1; i <= count; i++)
            list.push({ page: i, rotate: 0, removed: false })
        setPages(list)
    }
    function removeFrame(t) {
        setValue("times", times.filter(x => x !== t))
    }
    Timer {
        id: frameTimer
        interval: 150
        onTriggered: if (tool.visible && tool.files.length) {
            tool.frameReading = true
            tool.host.readFrame(tool.files[0].uri, tool.scrub)
        }
    }

    // 75.5 → "1:15.50"; an hour or more shows hours.
    function clock(t) {
        t = Math.max(0, t)
        const h = Math.floor(t / 3600)
        const m = Math.floor(t % 3600 / 60)
        const sec = (t % 60).toFixed(2)
        const ss = (sec < 10 ? "0" : "") + sec
        return h > 0 ? h + ":" + (m < 10 ? "0" : "") + m + ":" + ss : m + ":" + ss
    }
    // "1:15.5", "75.5" → seconds, or NaN.
    function seconds(text) {
        const parts = String(text).trim().split(":")
        if (parts.length > 3 || parts.some(p => p.trim() === "" || isNaN(Number(p))))
            return NaN
        return parts.reduce((total, p) => total * 60 + Number(p), 0)
    }
    // At least a tenth of a second kept; the end at the very end is "to the end".
    function setSpan(start, end) {
        const least = Math.min(0.1, duration)
        end = Math.max(least, Math.min(duration, end))
        start = Math.max(0, Math.min(end - least, start))
        setValue("span", { start: Math.round(start * 1000) / 1000,
                           end: end >= duration - 0.0005 ? null : Math.round(end * 1000) / 1000 })
    }
    function move(index, by) {
        const to = index + by
        if (to < 0 || to >= ordered.length)
            return
        const list = ordered.slice()
        const item = list.splice(index, 1)[0]
        list.splice(to, 0, item)
        ordered = list
    }
    function setValue(key, value) {
        const v = Object.assign({}, values)
        v[key] = value
        values = v
    }
    function start() {
        failure = ""
        const uris = (combines ? ordered : files).map(f => f.uri)
        job = host.runWith(operation.id, JSON.stringify(uris), outputFolder, JSON.stringify(values))
        if (job < 0)
            failure = qsTr("Pivot could not start this. Check the files are still there.")
        else
            answer(job)
        main.forceActiveFocus()
    }
    function primary() {
        if (phase === "ready" && !canRun)
            return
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
        // About the same size (Edit Metadata): nothing worth saying.
        if (percent === 0)
            return ""
        return percent < 0 ? qsTr("%1% smaller").arg(-percent) : qsTr("%1% larger").arg(percent)
    }

    Connections {
        target: tool.host
        function onTimelineRead(uri, result) {
            if (!tool.visible || tool.timelineState !== "reading" || !tool.files.length
                    || uri !== tool.files[0].uri)
                return
            const answer = JSON.parse(result)
            if (answer.error) {
                tool.timelineError = answer.error
                tool.timelineState = "failed"
            } else {
                tool.duration = answer.duration
                tool.strip = answer.strip || ""
                tool.stripIsVideo = answer.video
                tool.timelineState = "ready"
                if (tool.hasTimes || tool.hasCuts)
                    tool.scrubTo(0)
            }
        }
        function onFrameRead(uri, seconds, result) {
            if (!tool.visible || !tool.files.length || uri !== tool.files[0].uri
                    || Math.abs(seconds - tool.scrub) > 0.0005)
                return
            tool.frameReading = false
            const answer = JSON.parse(result)
            if (!answer.error)
                tool.frameSource = answer.source
        }
        function onPagesRead(uri, result) {
            if (!tool.visible || tool.pagesState !== "reading" || !tool.files.length
                    || uri !== tool.files[0].uri)
                return
            const answer = JSON.parse(result)
            if (answer.error) {
                tool.pagesError = answer.error
                tool.pagesState = "failed"
            } else {
                tool.resetPages(answer.count)
                tool.pagesState = "ready"
            }
        }
        function onPagePictureRead(uri, page, result) {
            if (!tool.visible || !tool.coverPdf || uri !== tool.files[0].uri || page !== tool.coverPage)
                return
            const answer = JSON.parse(result)
            if (answer.source)
                tool.coverPageSource = answer.source
        }
        function onPageRead(uri, page, result) {
            if (!tool.visible || !tool.files.length || uri !== tool.files[0].uri)
                return
            const answer = JSON.parse(result)
            if (!answer.source)
                return
            const pictures = Object.assign({}, tool.pagePictures)
            pictures[page] = answer.source
            tool.pagePictures = pictures
        }
        function onPreviewRead(uri, result) {
            if (!tool.visible || tool.previewState !== "reading" || !tool.files.length
                    || uri !== tool.files[0].uri)
                return
            const answer = JSON.parse(result)
            if (answer.error) {
                tool.previewError = answer.error
                tool.previewState = "failed"
            } else {
                tool.previewSource = answer.source
                tool.previewState = "ready"
            }
        }
        function onMetadataRead(uri, result) {
            if (!tool.visible || tool.fieldsState !== "reading" || tool.files.length !== 1
                    || uri !== tool.files[0].uri)
                return
            const answer = JSON.parse(result)
            if (answer.error) {
                tool.fieldsError = answer.error
                tool.fieldsState = "failed"
            } else {
                tool.fieldList = answer.fields
                tool.fieldsState = "ready"
            }
        }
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
        width: Math.min(parent.width - 32, (tool.hasFields || tool.hasArea || tool.needsTimeline ? 580 : 460) * tool.theme.textScale)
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
                id: header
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
                    Keys.onShortcutOverride: event => event.accepted = event.key === Qt.Key_Space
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

            // Body: scrolls when the window is taller than the screen; the
            // title and the footer stay.
            Flickable {
                id: bodyScroll
                width: parent.width
                height: Math.min(body.implicitHeight,
                                 Math.max(120, tool.height - 32 - header.height - footer.height - 2))
                contentWidth: width
                contentHeight: body.implicitHeight
                clip: true
                boundsBehavior: Flickable.StopAtBounds
                interactive: contentHeight > height
                // A control reached by Tab is scrolled into view.
                function reveal(item) {
                    if (!item || !interactive)
                        return
                    let p = item
                    while (p && p !== body)
                        p = p.parent
                    if (!p)
                        return
                    const y = item.mapToItem(body, 0, 0).y
                    if (y < contentY)
                        contentY = Math.max(0, y - 8)
                    else if (y + item.height > contentY + height)
                        contentY = Math.min(contentHeight - height, y + item.height - height + 8)
                }
                Connections {
                    target: tool.Window.window
                    function onActiveFocusItemChanged() {
                        if (tool.visible)
                            bodyScroll.reveal(tool.Window.window.activeFocusItem)
                    }
                }
                Column {
                    id: body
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
                        model: tool.phase === "ready" ? tool.shownOptions : []
                        delegate: Loader {
                            required property var modelData
                            width: parent ? parent.width : 0
                            // Hidden, not removed, so the focused row survives.
                            visible: tool.shows(modelData)
                            // Types drawn elsewhere (fields: the metadata window) show nothing.
                            sourceComponent: modelData.type === "choice" ? choiceOption
                                           : modelData.type === "toggle" ? toggleOption
                                           : modelData.type === "number" ? numberOption
                                           : null
                            onLoaded: item.spec = modelData
                        }
                    }

                    // The file's details (Edit Metadata).
                    Loader {
                        width: parent.width
                        active: tool.hasFields && tool.phase === "ready"
                        visible: active
                        sourceComponent: tool.files.length === 1 ? fieldsEditor : fieldsBatch
                    }

                    // The files in order (Join Videos).
                    Column {
                        visible: tool.combines && tool.phase === "ready"
                        width: parent.width
                        spacing: 4
                        Repeater {
                            model: tool.combines ? tool.ordered : []
                            Rectangle {
                                id: orderRow
                                required property var modelData
                                required property int index
                                width: parent.width
                                height: 48
                                radius: tool.theme.radiusSmall
                                color: tool.theme.surface
                                border.color: tool.theme.outline
                                Accessible.role: Accessible.ListItem
                                Accessible.name: qsTr("%1. %2").arg(index + 1).arg(modelData.name)
                                Text {
                                    anchors { left: parent.left; leftMargin: 12; right: orderButtons.left; rightMargin: 8; verticalCenter: parent.verticalCenter }
                                    elide: Text.ElideMiddle
                                    text: qsTr("%1. %2").arg(orderRow.index + 1).arg(orderRow.modelData.name)
                                    color: tool.theme.ink
                                    font.pixelSize: tool.theme.bodyPx
                                    font.family: tool.theme.family
                                    Accessible.ignored: true
                                }
                                Row {
                                    id: orderButtons
                                    anchors { right: parent.right; rightMargin: 4; verticalCenter: parent.verticalCenter }
                                    spacing: 2
                                    PivotButton {
                                        theme: tool.theme
                                        icon: "move-up"
                                        enabled: orderRow.index > 0
                                        accessibleName: qsTr("Move %1 up").arg(orderRow.modelData.name)
                                        onClicked: if (enabled) tool.move(orderRow.index, -1)
                                    }
                                    PivotButton {
                                        theme: tool.theme
                                        icon: "move-down"
                                        enabled: orderRow.index < tool.ordered.length - 1
                                        accessibleName: qsTr("Move %1 down").arg(orderRow.modelData.name)
                                        onClicked: if (enabled) tool.move(orderRow.index, 1)
                                    }
                                }
                            }
                        }
                    }

                    // The timeline (Trim).
                    Loader {
                        width: parent.width
                        active: tool.hasSpan && tool.phase === "ready" && tool.files.length > 0
                        visible: active
                        sourceComponent: spanEditor
                    }

                    // The scrubber and the chosen frames (Save Frames).
                    Loader {
                        width: parent.width
                        active: tool.hasTimes && tool.phase === "ready" && tool.files.length > 0
                        visible: active
                        sourceComponent: timesEditor
                    }

                    // Split points and parts (Split Video).
                    Loader {
                        width: parent.width
                        active: tool.hasCuts && tool.phase === "ready" && tool.files.length > 0
                        visible: active
                        sourceComponent: cutsEditor
                    }

                    // The picture and the parts to cover (Redact).
                    Loader {
                        width: parent.width
                        active: tool.hasCovers && tool.phase === "ready" && tool.files.length > 0
                        visible: active
                        sourceComponent: coversEditor
                    }

                    // The pages (Organize Pages).
                    Loader {
                        width: parent.width
                        active: tool.hasPages && tool.phase === "ready" && tool.files.length > 0
                        visible: active
                        sourceComponent: pagesEditor
                    }

                    // The bleep lane (Bleep Audio).
                    Loader {
                        width: parent.width
                        active: tool.hasBleeps && tool.phase === "ready" && tool.files.length > 0
                        visible: active
                        sourceComponent: bleepsEditor
                    }

                    // The picture and the box (Crop).
                    Loader {
                        width: parent.width
                        active: tool.hasArea && tool.phase === "ready" && tool.files.length > 0
                        visible: active
                        sourceComponent: areaEditor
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
                            Accessible.name: [qsTr("Saved %1").arg(tool.fileName(modelData.output)), sizes,
                                              tool.change(from, modelData.bytes)].filter(p => p !== "").join(", ")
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
            }
            Rectangle { width: parent.width; height: 1; color: tool.theme.outline }

            // Footer: the main action last.
            Item {
                id: footer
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
                        enabled: tool.phase !== "ready" || tool.canRun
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
                    Keys.onShortcutOverride: event => event.accepted = event.key === Qt.Key_Space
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
            Keys.onShortcutOverride: event => event.accepted = event.key === Qt.Key_Space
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

    // The timeline: the strip, the kept stretch between two handles, its
    // length, then Start and End to type.
    Component {
        id: spanEditor
        Column {
            id: trim
            spacing: 10
            readonly property real endTime: tool.span.end === null ? tool.duration : tool.span.end
            readonly property bool ready: tool.timelineState === "ready" && tool.duration > 0

            Text {
                objectName: "pivotTrimStatus"
                width: parent.width
                visible: text !== ""
                horizontalAlignment: Text.AlignHCenter
                wrapMode: Text.Wrap
                text: tool.timelineState === "failed" ? tool.timelineError
                    : tool.timelineState === "reading" ? qsTr("Reading the timeline…") : ""
                color: tool.timelineState === "failed" ? tool.theme.danger : tool.theme.muted
                font.pixelSize: tool.theme.smallPx
                font.family: tool.theme.family
                Accessible.role: Accessible.StaticText
                Accessible.name: text
            }

            Item {
                id: lane
                objectName: "pivotTrimTimeline"
                visible: trim.ready
                width: parent.width
                height: 64 * tool.theme.textScale
                readonly property real startX: tool.span.start / Math.max(tool.duration, 0.001) * width
                readonly property real endX: trim.endTime / Math.max(tool.duration, 0.001) * width

                Rectangle {
                    anchors.fill: parent
                    radius: tool.theme.radiusSmall
                    color: tool.theme.surface
                    border.color: tool.theme.outline
                }
                Image {
                    anchors.fill: parent
                    anchors.margins: 1
                    source: tool.strip
                    fillMode: Image.Stretch
                    asynchronous: true
                    cache: false
                    smooth: true
                    Accessible.ignored: true
                }
                // Outside the kept stretch is dimmed.
                Rectangle { x: 0; width: lane.startX; height: parent.height; color: tool.theme.scrim }
                Rectangle { x: lane.endX; width: parent.width - x; height: parent.height; color: tool.theme.scrim }
                Rectangle {
                    x: lane.startX
                    width: lane.endX - lane.startX
                    height: parent.height
                    color: "transparent"
                    border.color: tool.theme.accent
                    border.width: 2
                }
                // A click on the strip moves the nearer end there.
                MouseArea {
                    anchors.fill: parent
                    onClicked: mouse => {
                        const t = mouse.x / width * tool.duration
                        if (Math.abs(mouse.x - lane.startX) < Math.abs(mouse.x - lane.endX))
                            tool.setSpan(t, trim.endTime)
                        else
                            tool.setSpan(tool.span.start, t)
                    }
                }
                Repeater {
                    model: [
                        { name: qsTr("Start"), end: false },
                        { name: qsTr("End"), end: true }
                    ]
                    Rectangle {
                        id: handle
                        required property var modelData
                        readonly property real time: modelData.end ? trim.endTime : tool.span.start
                        function move(t) {
                            if (modelData.end)
                                tool.setSpan(tool.span.start, t)
                            else
                                tool.setSpan(t, trim.endTime)
                        }
                        x: (modelData.end ? lane.endX : lane.startX) - width / 2
                        y: -4
                        width: 14
                        height: parent.height + 8
                        radius: 4
                        color: tool.theme.accent
                        border.color: activeFocus ? tool.theme.focus : tool.theme.accentInk
                        border.width: 2
                        activeFocusOnTab: true
                        Accessible.role: Accessible.Slider
                        Accessible.name: qsTr("%1 handle").arg(modelData.name)
                        Accessible.description: tool.clock(time)
                        Keys.onLeftPressed: event => move(time - ((event.modifiers & Qt.ShiftModifier) ? 1 : 0.1))
                        Keys.onRightPressed: event => move(time + ((event.modifiers & Qt.ShiftModifier) ? 1 : 0.1))
                        Rectangle {
                            anchors.centerIn: parent
                            width: 2
                            height: parent.height / 3
                            radius: 1
                            color: tool.theme.accentInk
                        }
                        MouseArea {
                            anchors.fill: parent
                            anchors.margins: -8
                            cursorShape: Qt.SizeHorCursor
                            onPressed: handle.forceActiveFocus()
                            onPositionChanged: mouse => {
                                const p = mapToItem(lane, mouse.x, mouse.y)
                                handle.move(p.x / lane.width * tool.duration)
                            }
                        }
                    }
                }
            }

            Text {
                objectName: "pivotTrimLength"
                visible: trim.ready
                width: parent.width
                horizontalAlignment: Text.AlignHCenter
                text: qsTr("%1 selected").arg(tool.clock(trim.endTime - tool.span.start))
                color: tool.theme.ink
                font.pixelSize: tool.theme.bodyPx
                font.weight: Font.Medium
                font.family: tool.theme.family
                Accessible.role: Accessible.StaticText
                Accessible.name: text
            }

            // Start and End, typed exactly.
            Row {
                visible: trim.ready
                spacing: 12
                anchors.horizontalCenter: parent.horizontalCenter
                Repeater {
                    model: [
                        { name: qsTr("Start"), end: false },
                        { name: qsTr("End"), end: true }
                    ]
                    Row {
                        id: timeField
                        required property var modelData
                        readonly property real time: modelData.end ? trim.endTime : tool.span.start
                        spacing: 6
                        Text {
                            anchors.verticalCenter: parent.verticalCenter
                            text: timeField.modelData.name
                            color: tool.theme.muted
                            font.pixelSize: tool.theme.smallPx
                            font.family: tool.theme.family
                            Accessible.ignored: true
                        }
                        Rectangle {
                            width: 110 * tool.theme.textScale
                            height: 44
                            radius: tool.theme.radiusSmall
                            color: tool.theme.surface
                            border.color: timeInput.activeFocus ? tool.theme.focus : tool.theme.outline
                            border.width: timeInput.activeFocus ? 2 : 1
                            TextInput {
                                id: timeInput
                                anchors { fill: parent; leftMargin: 10; rightMargin: 10 }
                                verticalAlignment: TextInput.AlignVCenter
                                horizontalAlignment: TextInput.AlignHCenter
                                clip: true
                                activeFocusOnTab: true
                                selectByMouse: true
                                color: tool.theme.ink
                                selectionColor: tool.theme.accent
                                selectedTextColor: tool.theme.accentInk
                                font.pixelSize: tool.theme.bodyPx
                                font.family: tool.theme.family
                                Accessible.role: Accessible.EditableText
                                Accessible.name: timeField.modelData.name
                                text: tool.clock(timeField.time)
                                // Typed times apply on Enter or leaving; a bad one goes back.
                                function apply() {
                                    const t = tool.seconds(text)
                                    if (!isNaN(t)) {
                                        if (timeField.modelData.end)
                                            tool.setSpan(tool.span.start, t)
                                        else
                                            tool.setSpan(t, trim.endTime)
                                    }
                                    text = Qt.binding(() => tool.clock(timeField.time))
                                }
                                onEditingFinished: apply()
                                Keys.onReturnPressed: event => { apply(); event.accepted = true }
                                Keys.onEnterPressed: event => { apply(); event.accepted = true }
                            }
                        }
                    }
                }
            }
        }
    }

    // The frame under the scrubber, the timeline with a mark for each chosen
    // frame, stepping and Add Frame, then the chosen frames.
    Component {
        id: timesEditor
        Column {
            id: shots
            spacing: 10
            readonly property bool ready: tool.timelineState === "ready" && tool.duration > 0

            Text {
                width: parent.width
                visible: text !== ""
                horizontalAlignment: Text.AlignHCenter
                wrapMode: Text.Wrap
                text: tool.timelineState === "failed" ? tool.timelineError
                    : tool.timelineState === "reading" ? qsTr("Reading the timeline…") : ""
                color: tool.timelineState === "failed" ? tool.theme.danger : tool.theme.muted
                font.pixelSize: tool.theme.smallPx
                font.family: tool.theme.family
                Accessible.role: Accessible.StaticText
                Accessible.name: text
            }

            Rectangle {
                objectName: "pivotFramePreview"
                visible: shots.ready
                width: parent.width
                height: 220 * tool.theme.textScale
                radius: tool.theme.radiusSmall
                color: "black"
                Image {
                    anchors.fill: parent
                    source: tool.frameSource
                    fillMode: Image.PreserveAspectFit
                    asynchronous: true
                    cache: false
                    smooth: true
                    Accessible.ignored: true
                }
                Text {
                    anchors { right: parent.right; bottom: parent.bottom; margins: 8 }
                    text: tool.clock(tool.scrub)
                    color: "white"
                    style: Text.Outline
                    styleColor: "black"
                    font.pixelSize: tool.theme.smallPx
                    font.family: tool.theme.family
                    Accessible.ignored: true
                }
            }

            Item {
                id: scrubLane
                visible: shots.ready
                width: parent.width
                height: 48 * tool.theme.textScale
                readonly property real headX: tool.scrub / Math.max(tool.duration, 0.001) * width
                Rectangle {
                    anchors.fill: parent
                    radius: tool.theme.radiusSmall
                    color: tool.theme.surface
                    border.color: tool.theme.outline
                }
                Image {
                    anchors.fill: parent
                    anchors.margins: 1
                    source: tool.strip
                    fillMode: Image.Stretch
                    asynchronous: true
                    cache: false
                    Accessible.ignored: true
                }
                // A mark for each chosen frame.
                Repeater {
                    model: tool.times
                    Rectangle {
                        required property var modelData
                        x: modelData / Math.max(tool.duration, 0.001) * scrubLane.width - 1
                        width: 3
                        height: parent.height
                        color: tool.theme.accent
                        opacity: 0.8
                    }
                }
                MouseArea {
                    anchors.fill: parent
                    onPressed: mouse => { tool.scrubTo(mouse.x / width * tool.duration); playhead.forceActiveFocus() }
                    onPositionChanged: mouse => tool.scrubTo(mouse.x / width * tool.duration)
                }
                Rectangle {
                    id: playhead
                    x: scrubLane.headX - width / 2
                    y: -4
                    width: 6
                    height: parent.height + 8
                    radius: 3
                    color: "white"
                    border.color: activeFocus ? tool.theme.focus : tool.theme.ink
                    border.width: 2
                    activeFocusOnTab: true
                    Accessible.role: Accessible.Slider
                    Accessible.name: qsTr("Position")
                    Accessible.description: tool.clock(tool.scrub)
                    Keys.onLeftPressed: event => tool.scrubTo(tool.scrub - ((event.modifiers & Qt.ShiftModifier) ? 1 : 0.1))
                    Keys.onRightPressed: event => tool.scrubTo(tool.scrub + ((event.modifiers & Qt.ShiftModifier) ? 1 : 0.1))
                    Keys.onShortcutOverride: event => event.accepted = event.key === Qt.Key_Space
                    Keys.onSpacePressed: tool.addFrame()
                }
            }

            Row {
                visible: shots.ready
                spacing: 6
                anchors.horizontalCenter: parent.horizontalCenter
                PivotButton {
                    theme: tool.theme
                    icon: "step-back"
                    accessibleName: qsTr("Step back")
                    onClicked: tool.scrubTo(tool.scrub - 0.1)
                }
                PivotButton {
                    objectName: "pivotAddFrame"
                    theme: tool.theme
                    text: qsTr("Add Frame")
                    onClicked: tool.addFrame()
                }
                PivotButton {
                    theme: tool.theme
                    icon: "step-forward"
                    accessibleName: qsTr("Step forward")
                    onClicked: tool.scrubTo(tool.scrub + 0.1)
                }
            }

            Text {
                objectName: "pivotFramesChosen"
                visible: shots.ready
                width: parent.width
                horizontalAlignment: Text.AlignHCenter
                text: tool.times.length === 0 ? qsTr("No frames chosen yet.")
                    : tool.times.length === 1 ? qsTr("1 frame chosen.")
                    : qsTr("%1 frames chosen.").arg(tool.times.length)
                color: tool.theme.muted
                font.pixelSize: tool.theme.smallPx
                font.family: tool.theme.family
                Accessible.role: Accessible.StaticText
                Accessible.name: text
            }
            Flow {
                visible: shots.ready && tool.times.length > 0
                width: parent.width
                spacing: 6
                Repeater {
                    model: tool.times
                    Rectangle {
                        id: chip
                        required property var modelData
                        width: chipRow.implicitWidth + 16
                        height: 36
                        radius: 18
                        color: tool.theme.surface
                        border.color: tool.theme.outline
                        Row {
                            id: chipRow
                            anchors.centerIn: parent
                            spacing: 4
                            Text {
                                anchors.verticalCenter: parent.verticalCenter
                                text: tool.clock(chip.modelData)
                                color: tool.theme.ink
                                font.pixelSize: tool.theme.smallPx
                                font.family: tool.theme.family
                                Accessible.ignored: true
                            }
                            Rectangle {
                                width: 28
                                height: 28
                                radius: 14
                                color: removeArea.containsMouse ? tool.theme.surfaceRaised : "transparent"
                                border.color: activeFocus ? tool.theme.focus : "transparent"
                                border.width: 2
                                activeFocusOnTab: true
                                Accessible.role: Accessible.Button
                                Accessible.name: qsTr("Remove frame at %1").arg(tool.clock(chip.modelData))
                                Accessible.onPressAction: tool.removeFrame(chip.modelData)
                                Keys.onShortcutOverride: event => event.accepted = event.key === Qt.Key_Space
                                Keys.onSpacePressed: tool.removeFrame(chip.modelData)
                                PivotIcon {
                                    anchors.centerIn: parent
                                    name: "close"
                                    size: 14
                                    color: tool.theme.muted
                                }
                                MouseArea {
                                    id: removeArea
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    onClicked: tool.removeFrame(chip.modelData)
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // The frame under the scrubber; the timeline with its parts, each
    // removable, and the split points; Add Split; Equal Clips.
    Component {
        id: cutsEditor
        Column {
            id: split
            spacing: 10
            readonly property bool ready: tool.timelineState === "ready" && tool.duration > 0
            property int equal: 2

            Text {
                width: parent.width
                visible: text !== ""
                horizontalAlignment: Text.AlignHCenter
                wrapMode: Text.Wrap
                text: tool.timelineState === "failed" ? tool.timelineError
                    : tool.timelineState === "reading" ? qsTr("Reading the timeline…") : ""
                color: tool.timelineState === "failed" ? tool.theme.danger : tool.theme.muted
                font.pixelSize: tool.theme.smallPx
                font.family: tool.theme.family
                Accessible.role: Accessible.StaticText
                Accessible.name: text
            }

            Rectangle {
                visible: split.ready
                width: parent.width
                height: 200 * tool.theme.textScale
                radius: tool.theme.radiusSmall
                color: "black"
                Image {
                    anchors.fill: parent
                    source: tool.frameSource
                    fillMode: Image.PreserveAspectFit
                    asynchronous: true
                    cache: false
                    Accessible.ignored: true
                }
                Text {
                    anchors { right: parent.right; bottom: parent.bottom; margins: 8 }
                    text: tool.clock(tool.scrub)
                    color: "white"
                    style: Text.Outline
                    styleColor: "black"
                    font.pixelSize: tool.theme.smallPx
                    font.family: tool.theme.family
                    Accessible.ignored: true
                }
            }

            Item {
                id: cutLane
                visible: split.ready
                width: parent.width
                height: 56 * tool.theme.textScale
                readonly property real scale: width / Math.max(tool.duration, 0.001)
                Rectangle {
                    anchors.fill: parent
                    radius: tool.theme.radiusSmall
                    color: tool.theme.surface
                    border.color: tool.theme.outline
                }
                Image {
                    anchors.fill: parent
                    anchors.margins: 1
                    source: tool.strip
                    fillMode: Image.Stretch
                    asynchronous: true
                    cache: false
                    Accessible.ignored: true
                }
                MouseArea {
                    anchors.fill: parent
                    onPressed: mouse => { tool.scrubTo(mouse.x / cutLane.scale); cutHead.forceActiveFocus() }
                    onPositionChanged: mouse => tool.scrubTo(mouse.x / cutLane.scale)
                }
                // Removed parts are dimmed and crossed.
                Repeater {
                    model: tool.parts
                    Rectangle {
                        required property var modelData
                        visible: modelData.removed
                        x: modelData.start * cutLane.scale
                        width: (modelData.end - modelData.start) * cutLane.scale
                        height: parent.height
                        color: tool.theme.scrim
                        Rectangle {
                            anchors.centerIn: parent
                            width: parent.width
                            height: 2
                            color: tool.theme.danger
                        }
                    }
                }
                Repeater {
                    model: tool.cuts
                    Rectangle {
                        required property var modelData
                        x: modelData * cutLane.scale - 1
                        width: 3
                        y: -4
                        height: parent.height + 8
                        color: tool.theme.accent
                    }
                }
                Rectangle {
                    id: cutHead
                    x: tool.scrub * cutLane.scale - width / 2
                    y: -4
                    width: 6
                    height: parent.height + 8
                    radius: 3
                    color: "white"
                    border.color: activeFocus ? tool.theme.focus : tool.theme.ink
                    border.width: 2
                    activeFocusOnTab: true
                    Accessible.role: Accessible.Slider
                    Accessible.name: qsTr("Position")
                    Accessible.description: tool.clock(tool.scrub)
                    Keys.onLeftPressed: event => tool.scrubTo(tool.scrub - ((event.modifiers & Qt.ShiftModifier) ? 1 : 0.1))
                    Keys.onRightPressed: event => tool.scrubTo(tool.scrub + ((event.modifiers & Qt.ShiftModifier) ? 1 : 0.1))
                    Keys.onShortcutOverride: event => event.accepted = event.key === Qt.Key_Space
                    Keys.onSpacePressed: tool.addCut()
                }
            }

            Row {
                visible: split.ready
                spacing: 6
                anchors.horizontalCenter: parent.horizontalCenter
                PivotButton {
                    theme: tool.theme
                    icon: "step-back"
                    accessibleName: qsTr("Step back")
                    onClicked: tool.scrubTo(tool.scrub - 0.1)
                }
                PivotButton {
                    objectName: "pivotAddSplit"
                    theme: tool.theme
                    text: qsTr("Add Split")
                    onClicked: tool.addCut()
                }
                PivotButton {
                    theme: tool.theme
                    icon: "step-forward"
                    accessibleName: qsTr("Step forward")
                    onClicked: tool.scrubTo(tool.scrub + 0.1)
                }
            }

            // Equal clips: a count, then Set.
            Row {
                visible: split.ready
                spacing: 6
                anchors.horizontalCenter: parent.horizontalCenter
                Text {
                    anchors.verticalCenter: parent.verticalCenter
                    text: qsTr("Equal clips")
                    color: tool.theme.ink
                    font.pixelSize: tool.theme.bodyPx
                    font.family: tool.theme.family
                    Accessible.ignored: true
                }
                Row {
                    spacing: 4
                    activeFocusOnTab: true
                    Accessible.role: Accessible.SpinBox
                    Accessible.name: qsTr("Equal clips")
                    Accessible.description: String(split.equal)
                    Keys.onUpPressed: split.equal = Math.min(20, split.equal + 1)
                    Keys.onDownPressed: split.equal = Math.max(2, split.equal - 1)
                    PivotButton {
                        theme: tool.theme
                        text: "−"
                        accessibleName: qsTr("Fewer")
                        activeFocusOnTab: false
                        onClicked: split.equal = Math.max(2, split.equal - 1)
                    }
                    Text {
                        anchors.verticalCenter: parent.verticalCenter
                        width: 36
                        horizontalAlignment: Text.AlignHCenter
                        text: split.equal
                        color: tool.theme.ink
                        font.pixelSize: tool.theme.bodyPx
                        font.family: tool.theme.family
                    }
                    PivotButton {
                        theme: tool.theme
                        text: "+"
                        accessibleName: qsTr("More")
                        activeFocusOnTab: false
                        onClicked: split.equal = Math.min(20, split.equal + 1)
                    }
                }
                PivotButton {
                    theme: tool.theme
                    text: qsTr("Set")
                    accessibleName: qsTr("Set equal clips")
                    onClicked: tool.equalClips(split.equal)
                }
            }

            // The parts, each kept or removed; a split point can go.
            Flow {
                visible: split.ready && tool.cuts.length > 0
                width: parent.width
                spacing: 6
                Repeater {
                    model: tool.parts
                    PivotButton {
                        required property var modelData
                        required property int index
                        theme: tool.theme
                        text: (modelData.removed ? qsTr("Removed: %1–%2") : qsTr("%1–%2"))
                              .arg(tool.clock(modelData.start)).arg(tool.clock(modelData.end))
                        accessibleName: (modelData.removed ? qsTr("Keep part %1") : qsTr("Remove part %1"))
                                        .arg(index + 1)
                        onClicked: tool.togglePart(modelData.start)
                    }
                }
                Repeater {
                    model: tool.cuts
                    PivotButton {
                        required property var modelData
                        theme: tool.theme
                        text: qsTr("× Split at %1").arg(tool.clock(modelData))
                        accessibleName: qsTr("Remove split at %1").arg(tool.clock(modelData))
                        onClicked: tool.removeCut(modelData)
                    }
                }
            }
            Text {
                visible: split.ready
                width: parent.width
                horizontalAlignment: Text.AlignHCenter
                text: tool.cuts.length === 0 ? qsTr("No split points yet.")
                    : qsTr("%1 of %2 parts kept.").arg(tool.keptParts).arg(tool.parts.length)
                color: tool.theme.muted
                font.pixelSize: tool.theme.smallPx
                font.family: tool.theme.family
                Accessible.role: Accessible.StaticText
                Accessible.name: text
            }
        }
    }

    // The waveform with the marked parts over it and a position; Add Bleep;
    // the marks, each removable.
    Component {
        id: coversEditor
        Column {
            id: redact
            spacing: 10
            readonly property real pixelsW: Math.max(1, coverPicture.implicitWidth)
            readonly property real pixelsH: Math.max(1, coverPicture.implicitHeight)
            readonly property real fit: Math.min(width / pixelsW, 340 * tool.theme.textScale / pixelsH)
            // At least eight pixels of the picture, as a fraction.
            readonly property real least: 8 / Math.min(pixelsW, pixelsH)

            Text {
                objectName: "pivotRedactStatus"
                width: parent.width
                wrapMode: Text.Wrap
                text: tool.coverPdf && tool.pagesState === "failed" ? tool.pagesError
                    : tool.coverPdf && (tool.coverPageSource === "" || coverPicture.status === Image.Loading) ? qsTr("Getting the page…")
                    : tool.previewState === "failed" ? tool.previewError
                    : tool.previewState === "reading" || coverPicture.status === Image.Loading ? qsTr("Getting the picture…")
                    : coverPicture.status === Image.Error ? qsTr("This picture cannot be shown here.")
                    : tool.covers.length === 0
                      ? (tool.coverPdf
                         ? qsTr("Drag across a page to cover a part. Covered pages are saved as pictures, so nothing under a part is left.")
                         : qsTr("Drag across the picture to cover a part. A solid colour cannot be undone, which is why blur is not offered."))
                      : qsTr("%n part(s) will be covered.", "", tool.covers.length)
                color: tool.previewState === "failed" || coverPicture.status === Image.Error ? tool.theme.danger : tool.theme.muted
                font.pixelSize: tool.theme.smallPx
                font.family: tool.theme.family
                Accessible.role: Accessible.StaticText
                Accessible.name: text
            }
            // The colour, as swatches; one is chosen.
            Row {
                spacing: 4
                Accessible.role: Accessible.Grouping
                Accessible.name: qsTr("Colour")
                Repeater {
                    model: [
                        { value: "black", label: qsTr("Black") }, { value: "white", label: qsTr("White") },
                        { value: "red", label: qsTr("Red") }, { value: "orange", label: qsTr("Orange") },
                        { value: "yellow", label: qsTr("Yellow") }, { value: "green", label: qsTr("Green") },
                        { value: "blue", label: qsTr("Blue") }, { value: "purple", label: qsTr("Purple") }
                    ]
                    Rectangle {
                        id: swatch
                        required property var modelData
                        readonly property bool checked: (tool.values.color || "black") === modelData.value
                        width: 44
                        height: 44
                        radius: tool.theme.radiusSmall
                        color: "transparent"
                        border.color: activeFocus ? tool.theme.focus : (checked ? tool.theme.accent : "transparent")
                        border.width: 2
                        activeFocusOnTab: true
                        Accessible.role: Accessible.RadioButton
                        Accessible.name: modelData.label
                        Accessible.checkable: true
                        Accessible.checked: checked
                        Accessible.onPressAction: tool.setValue("color", modelData.value)
                        Keys.onSpacePressed: tool.setValue("color", modelData.value)
                        Keys.onReturnPressed: tool.setValue("color", modelData.value)
                        Rectangle {
                            anchors.centerIn: parent
                            width: 28
                            height: 28
                            radius: 14
                            color: tool.coverColours[swatch.modelData.value]
                            border.color: tool.theme.outline
                            PivotIcon {
                                anchors.centerIn: parent
                                visible: swatch.checked
                                name: "check"
                                size: 16
                                color: ["white", "yellow", "orange"].indexOf(swatch.modelData.value) >= 0 ? "black" : "white"
                            }
                        }
                        MouseArea {
                            anchors.fill: parent
                            onClicked: tool.setValue("color", swatch.modelData.value)
                        }
                    }
                }
            }
            // A PDF's pages, one at a time.
            Row {
                visible: tool.coverPdf && tool.pageList.length > 1
                anchors.horizontalCenter: parent.horizontalCenter
                spacing: 8
                PivotButton {
                    theme: tool.theme
                    icon: Qt.application.layoutDirection === Qt.RightToLeft ? "step-forward" : "step-back"
                    accessibleName: qsTr("Previous page")
                    enabled: tool.coverPage > 1
                    onClicked: if (enabled) tool.showCoverPage(tool.coverPage - 1)
                }
                Text {
                    objectName: "pivotRedactPage"
                    anchors.verticalCenter: parent.verticalCenter
                    text: qsTr("Page %1 of %2").arg(tool.coverPage).arg(tool.pageList.length)
                    color: tool.theme.ink
                    font.pixelSize: tool.theme.bodyPx
                    font.family: tool.theme.family
                    Accessible.role: Accessible.StaticText
                    Accessible.name: text
                }
                PivotButton {
                    theme: tool.theme
                    icon: Qt.application.layoutDirection === Qt.RightToLeft ? "step-back" : "step-forward"
                    accessibleName: qsTr("Next page")
                    enabled: tool.coverPage < tool.pageList.length
                    onClicked: if (enabled) tool.showCoverPage(tool.coverPage + 1)
                }
            }
            Item {
                width: parent.width
                height: coverFrame.height
                visible: coverPicture.status === Image.Ready
                Item {
                    id: coverFrame
                    objectName: "pivotRedactPicture"
                    anchors.horizontalCenter: parent.horizontalCenter
                    Accessible.role: Accessible.Graphic
                    Accessible.name: qsTr("Picture to redact")
                    Accessible.description: qsTr("Drag across it to cover a part.")
                    width: redact.pixelsW * redact.fit
                    height: redact.pixelsH * redact.fit
                    clip: true
                    Image {
                        id: coverPicture
                        anchors.fill: parent
                        source: tool.coverPdf ? tool.coverPageSource : tool.previewSource
                        autoTransform: true
                        asynchronous: true
                        cache: false
                        smooth: true
                        Accessible.ignored: true
                    }
                    // Drag across the picture: a new part.
                    MouseArea {
                        id: drawArea
                        anchors.fill: parent
                        cursorShape: Qt.CrossCursor
                        property point from
                        property bool drawing: false
                        onPressed: mouse => { from = Qt.point(mouse.x, mouse.y); drawing = true }
                        onPositionChanged: mouse => {
                            sketch.x = Math.max(0, Math.min(from.x, mouse.x))
                            sketch.y = Math.max(0, Math.min(from.y, mouse.y))
                            sketch.width = Math.min(width, Math.max(from.x, mouse.x)) - sketch.x
                            sketch.height = Math.min(height, Math.max(from.y, mouse.y)) - sketch.y
                        }
                        onReleased: {
                            drawing = false
                            if (sketch.width >= 6 && sketch.height >= 6)
                                tool.placeCover(-1, sketch.x / width, sketch.y / height,
                                                sketch.width / width, sketch.height / height, redact.least)
                            sketch.width = 0
                            sketch.height = 0
                        }
                    }
                    Rectangle {
                        id: sketch
                        visible: drawArea.drawing && width > 0
                        color: tool.coverColour
                        opacity: 0.8
                        border.color: tool.theme.focus
                        border.width: 2
                    }
                    Repeater {
                        model: tool.covers
                        Rectangle {
                            id: part
                            required property var modelData
                            required property int index
                            objectName: "pivotRedactPart" + index
                            visible: !tool.coverPdf || modelData.page === tool.coverPage
                            x: modelData.x * coverFrame.width
                            y: modelData.y * coverFrame.height
                            width: modelData.w * coverFrame.width
                            height: modelData.h * coverFrame.height
                            color: tool.coverColour
                            border.color: activeFocus ? tool.theme.focus : ((tool.values.color || "black") === "black" ? "white" : "black")
                            border.width: activeFocus ? 3 : 1
                            activeFocusOnTab: true
                            Accessible.role: Accessible.Graphic
                            Accessible.name: qsTr("Part %1 to cover").arg(index + 1)
                            Accessible.description: qsTr("Arrow keys move it; Shift and arrow keys change its size; Delete removes it.")
                            Keys.onPressed: event => {
                                if (event.key === Qt.Key_Delete || event.key === Qt.Key_Backspace) {
                                    tool.removeCover(index)
                                    event.accepted = true
                                    return
                                }
                                const dx = event.key === Qt.Key_Left ? -1 : event.key === Qt.Key_Right ? 1 : 0
                                const dy = event.key === Qt.Key_Up ? -1 : event.key === Qt.Key_Down ? 1 : 0
                                if (dx === 0 && dy === 0)
                                    return
                                const c = modelData, step = 0.01
                                if (event.modifiers & Qt.ShiftModifier)
                                    tool.placeCover(index, c.x, c.y, c.w + dx * step, c.h + dy * step, redact.least)
                                else
                                    tool.placeCover(index, c.x + dx * step, c.y + dy * step, c.w, c.h, redact.least)
                                event.accepted = true
                            }
                            // Drag the part to move it.
                            MouseArea {
                                anchors.fill: parent
                                cursorShape: Qt.SizeAllCursor
                                property point grab
                                property var start
                                onPressed: mouse => {
                                    part.forceActiveFocus()
                                    grab = mapToItem(coverFrame, mouse.x, mouse.y)
                                    start = part.modelData
                                }
                                onPositionChanged: mouse => {
                                    const p = mapToItem(coverFrame, mouse.x, mouse.y)
                                    tool.placeCover(part.index, start.x + (p.x - grab.x) / coverFrame.width,
                                                    start.y + (p.y - grab.y) / coverFrame.height,
                                                    start.w, start.h, redact.least)
                                }
                            }
                            // Drag the corner to size it.
                            Rectangle {
                                width: 14
                                height: 14
                                radius: 7
                                x: parent.width - 7
                                y: parent.height - 7
                                color: "white"
                                border.color: "black"
                                Accessible.ignored: true
                                MouseArea {
                                    anchors.fill: parent
                                    anchors.margins: -6
                                    cursorShape: Qt.SizeFDiagCursor
                                    property point grab
                                    property var start
                                    onPressed: mouse => {
                                        grab = mapToItem(coverFrame, mouse.x, mouse.y)
                                        start = part.modelData
                                    }
                                    onPositionChanged: mouse => {
                                        const p = mapToItem(coverFrame, mouse.x, mouse.y)
                                        tool.placeCover(part.index, start.x, start.y,
                                                        start.w + (p.x - grab.x) / coverFrame.width,
                                                        start.h + (p.y - grab.y) / coverFrame.height, redact.least)
                                    }
                                }
                            }
                        }
                    }
                }
            }
            Flow {
                width: parent.width
                spacing: 6
                PivotButton {
                    theme: tool.theme
                    text: qsTr("Add Part")
                    enabled: coverPicture.status === Image.Ready
                    onClicked: if (enabled) tool.placeCover(-1, 0.35, 0.35, 0.3, 0.3, redact.least)
                }
                Repeater {
                    model: tool.covers
                    PivotButton {
                        required property int index
                        required property var modelData
                        theme: tool.theme
                        text: tool.coverPdf ? qsTr("Remove Part %1 (page %2)").arg(index + 1).arg(modelData.page)
                                            : qsTr("Remove Part %1").arg(index + 1)
                        onClicked: tool.removeCover(index)
                    }
                }
            }
        }
    }

    Component {
        id: pagesEditor
        Column {
            id: pagesBox
            spacing: 10
            readonly property bool rtl: Qt.application.layoutDirection === Qt.RightToLeft
            Text {
                objectName: "pivotPagesState"
                width: parent.width
                wrapMode: Text.Wrap
                text: tool.pagesState === "reading" ? qsTr("Reading the pages…")
                    : tool.pagesState === "failed" ? tool.pagesError
                    : tool.keptPages === 0 ? qsTr("Keep at least one page.")
                    : tool.keptPages === tool.pageList.length
                      ? qsTr("%n page(s)", "", tool.pageList.length)
                      : qsTr("%1 of %n page(s) kept", "", tool.pageList.length).arg(tool.keptPages)
                color: tool.pagesState === "failed" || tool.keptPages === 0 && tool.pagesState === "ready"
                       ? tool.theme.danger : tool.theme.muted
                font.pixelSize: tool.theme.smallPx
                font.family: tool.theme.family
                Accessible.role: Accessible.StaticText
                Accessible.name: text
            }
            Flow {
                visible: tool.pagesState === "ready"
                width: parent.width
                spacing: 6
                Repeater {
                    model: [
                        { icon: "turn-left", name: qsTr("Turn all pages left"), act: () => tool.turnAllPages(-90) },
                        { icon: "turn-right", name: qsTr("Turn all pages right"), act: () => tool.turnAllPages(90) }
                    ]
                    PivotButton {
                        required property var modelData
                        theme: tool.theme
                        icon: modelData.icon
                        accessibleName: modelData.name
                        onClicked: modelData.act()
                    }
                }
                PivotButton {
                    theme: tool.theme
                    text: qsTr("Reverse Order")
                    enabled: tool.pageList.length > 1
                    onClicked: if (enabled) tool.reversePages()
                }
                PivotButton {
                    theme: tool.theme
                    icon: "undo"
                    accessibleName: qsTr("Undo all changes to the pages")
                    enabled: (tool.values.order || []).length > 0 || tool.keptPages < tool.pageList.length
                    onClicked: if (enabled) tool.resetPages(tool.pageList.length)
                }
            }
            Flow {
                id: pageGrid
                visible: tool.pagesState === "ready"
                width: parent.width
                spacing: 10
                Repeater {
                    model: tool.pageList
                    Rectangle {
                        id: pageTile
                        required property var modelData
                        required property int index
                        readonly property int page: modelData.page
                        width: 156
                        height: tileColumn.implicitHeight + 12
                        radius: tool.theme.radiusSmall
                        color: tool.theme.surface
                        border.color: tool.theme.outline
                        Accessible.role: Accessible.ListItem
                        Accessible.name: modelData.removed ? qsTr("Page %1, removed").arg(page)
                                       : modelData.rotate ? qsTr("Page %1, turned %2°").arg(page).arg(modelData.rotate)
                                       : qsTr("Page %1").arg(page)
                        Column {
                            id: tileColumn
                            x: 6
                            y: 6
                            width: parent.width - 12
                            spacing: 4
                            Item {
                                width: parent.width
                                height: width
                                opacity: pageTile.modelData.removed ? 0.3 : 1
                                Image {
                                    anchors.centerIn: parent
                                    width: parent.width
                                    height: parent.height
                                    fillMode: Image.PreserveAspectFit
                                    asynchronous: true
                                    source: tool.pagePictures[pageTile.page] || ""
                                    rotation: pageTile.modelData.rotate
                                    Behavior on rotation { enabled: tool.theme.motion; NumberAnimation { duration: 150 } }
                                    Accessible.ignored: true
                                }
                                Text {
                                    anchors.centerIn: parent
                                    visible: !tool.pagePictures[pageTile.page]
                                    text: pageTile.page
                                    color: tool.theme.muted
                                    font.pixelSize: tool.theme.bodyPx * 2
                                    font.family: tool.theme.family
                                    Accessible.ignored: true
                                }
                            }
                            Text {
                                width: parent.width
                                horizontalAlignment: Text.AlignHCenter
                                text: pageTile.modelData.removed ? qsTr("%1 · removed").arg(pageTile.page)
                                                                 : String(pageTile.page)
                                color: tool.theme.ink
                                font.pixelSize: tool.theme.smallPx
                                font.family: tool.theme.family
                                Accessible.ignored: true
                            }
                            Row {
                                anchors.horizontalCenter: parent.horizontalCenter
                                spacing: 0
                                PivotButton {
                                    theme: tool.theme
                                    icon: "turn-left"
                                    enabled: !pageTile.modelData.removed
                                    accessibleName: qsTr("Turn page %1 left").arg(pageTile.page)
                                    onClicked: if (enabled) tool.turnPage(pageTile.index, -90)
                                }
                                PivotButton {
                                    theme: tool.theme
                                    icon: "turn-right"
                                    enabled: !pageTile.modelData.removed
                                    accessibleName: qsTr("Turn page %1 right").arg(pageTile.page)
                                    onClicked: if (enabled) tool.turnPage(pageTile.index, 90)
                                }
                                PivotButton {
                                    theme: tool.theme
                                    icon: pageTile.modelData.removed ? "undo" : "close"
                                    accessibleName: pageTile.modelData.removed
                                                    ? qsTr("Restore page %1").arg(pageTile.page)
                                                    : qsTr("Remove page %1").arg(pageTile.page)
                                    onClicked: tool.togglePage(pageTile.index)
                                }
                            }
                            Row {
                                anchors.horizontalCenter: parent.horizontalCenter
                                spacing: 0
                                PivotButton {
                                    theme: tool.theme
                                    icon: pagesBox.rtl ? "step-forward" : "step-back"
                                    enabled: pageTile.index > 0
                                    accessibleName: qsTr("Move page %1 earlier").arg(pageTile.page)
                                    onClicked: if (enabled) tool.movePage(pageTile.index, -1)
                                }
                                PivotButton {
                                    theme: tool.theme
                                    icon: pagesBox.rtl ? "step-back" : "step-forward"
                                    enabled: pageTile.index < tool.pageList.length - 1
                                    accessibleName: qsTr("Move page %1 later").arg(pageTile.page)
                                    onClicked: if (enabled) tool.movePage(pageTile.index, 1)
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    Component {
        id: bleepsEditor
        Column {
            id: bleep
            spacing: 10
            readonly property bool ready: tool.timelineState === "ready" && tool.duration > 0

            Text {
                width: parent.width
                visible: text !== ""
                horizontalAlignment: Text.AlignHCenter
                wrapMode: Text.Wrap
                text: tool.timelineState === "failed" ? tool.timelineError
                    : tool.timelineState === "reading" ? qsTr("Reading the timeline…") : ""
                color: tool.timelineState === "failed" ? tool.theme.danger : tool.theme.muted
                font.pixelSize: tool.theme.smallPx
                font.family: tool.theme.family
                Accessible.role: Accessible.StaticText
                Accessible.name: text
            }

            Item {
                id: bleepLane
                visible: bleep.ready
                width: parent.width
                height: 96 * tool.theme.textScale
                readonly property real scale: width / Math.max(tool.duration, 0.001)
                property real dragFrom: -1
                property real dragTo: -1
                Rectangle {
                    anchors.fill: parent
                    radius: tool.theme.radiusSmall
                    color: tool.theme.surface
                    border.color: tool.theme.outline
                }
                Image {
                    anchors.fill: parent
                    anchors.margins: 1
                    source: tool.strip
                    fillMode: Image.Stretch
                    asynchronous: true
                    cache: false
                    Accessible.ignored: true
                }
                Repeater {
                    model: tool.bleeps
                    Rectangle {
                        required property var modelData
                        x: modelData.start * bleepLane.scale
                        width: Math.max(2, (modelData.end - modelData.start) * bleepLane.scale)
                        height: parent.height
                        color: Qt.rgba(tool.theme.danger.r, tool.theme.danger.g, tool.theme.danger.b, 0.35)
                        border.color: tool.theme.danger
                    }
                }
                // The part being drawn.
                Rectangle {
                    visible: bleepLane.dragFrom >= 0
                    x: Math.min(bleepLane.dragFrom, bleepLane.dragTo) * bleepLane.scale
                    width: Math.abs(bleepLane.dragTo - bleepLane.dragFrom) * bleepLane.scale
                    height: parent.height
                    color: Qt.rgba(tool.theme.danger.r, tool.theme.danger.g, tool.theme.danger.b, 0.2)
                    border.color: tool.theme.danger
                }
                // Drag across to mark; a click moves the position.
                MouseArea {
                    anchors.fill: parent
                    onPressed: mouse => {
                        bleepLane.dragFrom = mouse.x / bleepLane.scale
                        bleepLane.dragTo = bleepLane.dragFrom
                        tool.scrubTo(bleepLane.dragFrom)
                        bleepHead.forceActiveFocus()
                    }
                    onPositionChanged: mouse => bleepLane.dragTo = Math.max(0, Math.min(tool.duration, mouse.x / bleepLane.scale))
                    onReleased: {
                        if (Math.abs(bleepLane.dragTo - bleepLane.dragFrom) * bleepLane.scale > 4)
                            tool.addBleep(bleepLane.dragFrom, bleepLane.dragTo)
                        bleepLane.dragFrom = -1
                        bleepLane.dragTo = -1
                    }
                }
                Rectangle {
                    id: bleepHead
                    x: tool.scrub * bleepLane.scale - width / 2
                    y: -4
                    width: 6
                    height: parent.height + 8
                    radius: 3
                    color: "white"
                    border.color: activeFocus ? tool.theme.focus : tool.theme.ink
                    border.width: 2
                    activeFocusOnTab: true
                    Accessible.role: Accessible.Slider
                    Accessible.name: qsTr("Position")
                    Accessible.description: tool.clock(tool.scrub)
                    Keys.onLeftPressed: event => tool.scrubTo(tool.scrub - ((event.modifiers & Qt.ShiftModifier) ? 1 : 0.1))
                    Keys.onRightPressed: event => tool.scrubTo(tool.scrub + ((event.modifiers & Qt.ShiftModifier) ? 1 : 0.1))
                    Keys.onShortcutOverride: event => event.accepted = event.key === Qt.Key_Space
                    Keys.onSpacePressed: tool.addBleep(tool.scrub, tool.scrub + 1)
                }
            }

            PivotButton {
                visible: bleep.ready
                anchors.horizontalCenter: parent.horizontalCenter
                objectName: "pivotAddBleep"
                theme: tool.theme
                text: qsTr("Add Bleep")
                accessibleName: qsTr("Add a one-second bleep at the position")
                onClicked: tool.addBleep(tool.scrub, tool.scrub + 1)
            }
            Text {
                visible: bleep.ready
                width: parent.width
                horizontalAlignment: Text.AlignHCenter
                text: tool.bleeps.length === 0 ? qsTr("No bleeps yet. Drag across the sound to add one.")
                    : tool.bleeps.length === 1 ? qsTr("1 bleep.")
                    : qsTr("%1 bleeps.").arg(tool.bleeps.length)
                color: tool.theme.muted
                font.pixelSize: tool.theme.smallPx
                font.family: tool.theme.family
                Accessible.role: Accessible.StaticText
                Accessible.name: text
            }
            Flow {
                visible: bleep.ready && tool.bleeps.length > 0
                width: parent.width
                spacing: 6
                Repeater {
                    model: tool.bleeps
                    PivotButton {
                        required property var modelData
                        required property int index
                        theme: tool.theme
                        text: qsTr("× %1–%2").arg(tool.clock(modelData.start)).arg(tool.clock(modelData.end))
                        accessibleName: qsTr("Remove bleep %1–%2").arg(tool.clock(modelData.start)).arg(tool.clock(modelData.end))
                        onClicked: tool.removeBleep(index)
                    }
                }
            }
        }
    }

    // The picture, turned and flipped as it will be, with the box on it.
    Component {
        id: areaEditor
        Column {
            id: crop
            spacing: 10
            // The shape the box keeps, width over height in pixels; 0 is free.
            property real ratio: 0
            readonly property real uprightW: Math.max(1, preview.implicitWidth)
            readonly property real uprightH: Math.max(1, preview.implicitHeight)
            readonly property bool sideways: tool.turned === 90 || tool.turned === 270
            // The turned picture in pixels, as the box sees it.
            readonly property real pixelsW: sideways ? uprightH : uprightW
            readonly property real pixelsH: sideways ? uprightW : uprightH
            readonly property real fit: Math.min(width / pixelsW, 300 * tool.theme.textScale / pixelsH)
            readonly property int boxW: Math.max(1, Math.round(tool.area.w * pixelsW))
            readonly property int boxH: Math.max(1, Math.round(tool.area.h * pixelsH))

            function clamp(v, lo, hi) { return Math.max(lo, Math.min(hi, v)) }
            // A box inside the picture, at least a few pixels, in the kept shape.
            function place(x, y, w, h) {
                const least = 8 / Math.min(pixelsW, pixelsH)
                w = clamp(w, least, 1)
                h = clamp(h, least, 1)
                if (ratio > 0) {
                    h = w * pixelsW / (ratio * pixelsH)
                    if (h > 1) { h = 1; w = ratio * pixelsH / pixelsW }
                }
                tool.setValue("area", { x: clamp(x, 0, 1 - w), y: clamp(y, 0, 1 - h), w: w, h: h })
            }
            // The largest box of this shape, centred; 0 frees it, -1 is the picture's own.
            function shape(r) {
                ratio = r < 0 ? pixelsW / pixelsH : r
                if (r === 0)
                    return
                let w = 1, h = 1
                if (pixelsW / pixelsH > ratio)
                    w = ratio * pixelsH / pixelsW
                else
                    h = pixelsW / (ratio * pixelsH)
                tool.setValue("area", { x: (1 - w) / 2, y: (1 - h) / 2, w: w, h: h })
            }

            Text {
                objectName: "pivotCropStatus"
                width: parent.width
                visible: text !== ""
                horizontalAlignment: Text.AlignHCenter
                wrapMode: Text.Wrap
                text: tool.previewState === "failed" ? tool.previewError
                    : tool.previewState === "reading" || preview.status === Image.Loading ? qsTr("Getting the picture…")
                    : preview.status === Image.Error ? qsTr("This picture cannot be shown, but it can still be turned and flipped.")
                    : ""
                color: tool.previewState === "failed" || preview.status === Image.Error ? tool.theme.danger : tool.theme.muted
                font.pixelSize: tool.theme.smallPx
                font.family: tool.theme.family
                Accessible.role: Accessible.StaticText
                Accessible.name: text
            }
            Item {
                width: parent.width
                height: frame.height
                visible: preview.status === Image.Ready
                Item {
                    id: frame
                    objectName: "pivotCropPicture"
                    anchors.horizontalCenter: parent.horizontalCenter
                    width: crop.pixelsW * crop.fit
                    height: crop.pixelsH * crop.fit
                    clip: true
                    // Flipped as seen, after turning.
                    Item {
                        anchors.fill: parent
                        transform: Scale {
                            origin.x: frame.width / 2
                            origin.y: frame.height / 2
                            xScale: tool.flipped === "horizontal" ? -1 : 1
                            yScale: tool.flipped === "vertical" ? -1 : 1
                        }
                        Image {
                            id: preview
                            anchors.centerIn: parent
                            width: crop.uprightW * crop.fit
                            height: crop.uprightH * crop.fit
                            rotation: tool.turned
                            source: tool.previewSource
                            autoTransform: true
                            asynchronous: true
                            cache: false
                            smooth: true
                            Accessible.ignored: true
                        }
                    }
                    // Outside the box is dimmed.
                    Rectangle { x: 0; y: 0; width: parent.width; height: box.y; color: tool.theme.scrim }
                    Rectangle { x: 0; y: box.y + box.height; width: parent.width; height: parent.height - y; color: tool.theme.scrim }
                    Rectangle { x: 0; y: box.y; width: box.x; height: box.height; color: tool.theme.scrim }
                    Rectangle { x: box.x + box.width; y: box.y; width: parent.width - x; height: box.height; color: tool.theme.scrim }

                    Rectangle {
                        id: box
                        objectName: "pivotCropBox"
                        x: tool.area.x * frame.width
                        y: tool.area.y * frame.height
                        width: tool.area.w * frame.width
                        height: tool.area.h * frame.height
                        color: "transparent"
                        border.color: activeFocus ? tool.theme.focus : "white"
                        border.width: 2
                        activeFocusOnTab: true
                        Accessible.role: Accessible.Graphic
                        Accessible.name: qsTr("Part to keep")
                        Accessible.description: qsTr("%1 by %2 pixels. Arrow keys move it; Shift and arrow keys change its size.")
                                                .arg(crop.boxW).arg(crop.boxH)
                        Keys.onPressed: event => {
                            const dx = event.key === Qt.Key_Left ? -1 : event.key === Qt.Key_Right ? 1 : 0
                            const dy = event.key === Qt.Key_Up ? -1 : event.key === Qt.Key_Down ? 1 : 0
                            if (dx === 0 && dy === 0)
                                return
                            const a = tool.area, step = 0.01
                            if (event.modifiers & Qt.ShiftModifier)
                                crop.place(a.x, a.y, a.w + dx * step, a.h + dy * step)
                            else
                                crop.place(a.x + dx * step, a.y + dy * step, a.w, a.h)
                            event.accepted = true
                        }
                        // Thirds, as a guide.
                        Repeater {
                            model: 2
                            Rectangle {
                                required property int index
                                x: box.width * (index + 1) / 3
                                width: 1; height: box.height
                                color: "#80ffffff"
                            }
                        }
                        Repeater {
                            model: 2
                            Rectangle {
                                required property int index
                                y: box.height * (index + 1) / 3
                                height: 1; width: box.width
                                color: "#80ffffff"
                            }
                        }
                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.SizeAllCursor
                            property point start
                            property var from
                            onPressed: mouse => { start = mapToItem(frame, mouse.x, mouse.y); from = tool.area; box.forceActiveFocus() }
                            onPositionChanged: mouse => {
                                const p = mapToItem(frame, mouse.x, mouse.y)
                                crop.place(from.x + (p.x - start.x) / frame.width,
                                           from.y + (p.y - start.y) / frame.height, from.w, from.h)
                            }
                        }
                        // Corners: drag to change the size; the opposite corner stays.
                        Repeater {
                            model: [[0, 0], [1, 0], [0, 1], [1, 1]]
                            Rectangle {
                                required property var modelData
                                readonly property int cx: modelData[0]
                                readonly property int cy: modelData[1]
                                x: cx * box.width - width / 2
                                y: cy * box.height - height / 2
                                width: 14; height: 14; radius: 7
                                color: "white"
                                border.color: tool.theme.accent
                                border.width: 2
                                MouseArea {
                                    anchors.fill: parent
                                    anchors.margins: -8
                                    cursorShape: (parent.cx === parent.cy) ? Qt.SizeFDiagCursor : Qt.SizeBDiagCursor
                                    onPositionChanged: mouse => {
                                        const p = mapToItem(frame, mouse.x, mouse.y)
                                        const a = tool.area
                                        const px = crop.clamp(p.x / frame.width, 0, 1)
                                        const py = crop.clamp(p.y / frame.height, 0, 1)
                                        const left = parent.cx ? a.x : Math.min(px, a.x + a.w)
                                        const right = parent.cx ? Math.max(px, a.x) : a.x + a.w
                                        const top = parent.cy ? a.y : Math.min(py, a.y + a.h)
                                        const bottom = parent.cy ? Math.max(py, a.y) : a.y + a.h
                                        const w = right - left
                                        let h = bottom - top
                                        if (crop.ratio > 0)
                                            h = w * crop.pixelsW / (crop.ratio * crop.pixelsH)
                                        crop.place(left, parent.cy ? top : bottom - h, w, h)
                                    }
                                }
                            }
                        }
                    }
                }
            }

            Text {
                objectName: "pivotCropSize"
                width: parent.width
                horizontalAlignment: Text.AlignHCenter
                text: qsTr("%1 × %2 pixels").arg(crop.boxW).arg(crop.boxH)
                color: tool.theme.muted
                font.pixelSize: tool.theme.smallPx
                font.family: tool.theme.family
                Accessible.role: Accessible.StaticText
                Accessible.name: text
            }

            // Shapes, then turning and flipping.
            Flow {
                width: parent.width
                spacing: 6
                Repeater {
                    model: [
                        { label: qsTr("Free"), ratio: 0 },
                        { label: qsTr("Original"), ratio: -1 },
                        { label: qsTr("Square"), ratio: 1 },
                        { label: "4:3", ratio: 4 / 3 },
                        { label: "3:2", ratio: 3 / 2 },
                        { label: "16:9", ratio: 16 / 9 }
                    ]
                    PivotButton {
                        required property var modelData
                        theme: tool.theme
                        text: modelData.label
                        accessibleName: modelData.ratio === 0 ? qsTr("Any shape") : modelData.label
                        primary: modelData.ratio === 0 ? crop.ratio === 0
                               : modelData.ratio < 0 ? Math.abs(crop.ratio - crop.pixelsW / crop.pixelsH) < 1e-6
                               : Math.abs(crop.ratio - modelData.ratio) < 1e-6
                        onClicked: crop.shape(modelData.ratio)
                    }
                }
            }
            Row {
                spacing: 6
                Repeater {
                    model: [
                        { icon: "turn-left", name: qsTr("Turn left"), act: () => tool.turn(-90) },
                        { icon: "turn-right", name: qsTr("Turn right"), act: () => tool.turn(90) },
                        { icon: "flip-horizontal", name: qsTr("Flip horizontally"), act: () => tool.flip("horizontal") },
                        { icon: "flip-vertical", name: qsTr("Flip vertically"), act: () => tool.flip("vertical") }
                    ]
                    PivotButton {
                        required property var modelData
                        theme: tool.theme
                        icon: modelData.icon
                        accessibleName: modelData.name
                        onClicked: { crop.ratio = 0; modelData.act() }
                    }
                }
            }
        }
    }

    // Several files: details can only go all at once.
    Component {
        id: fieldsBatch
        Text {
            objectName: "pivotFieldsBatch"
            wrapMode: Text.Wrap
            text: qsTr("All details will be removed from these %1 files, except orientation and colour profile.")
                  .arg(tool.files.length)
            color: tool.theme.ink
            font.pixelSize: tool.theme.bodyPx
            font.family: tool.theme.family
            Accessible.role: Accessible.StaticText
            Accessible.name: text
        }
    }

    // One file: search, Remove All, then the details by group.
    Component {
        id: fieldsEditor
        Column {
            id: editor
            readonly property var shown: {
                const q = tool.fieldQuery.trim().toLowerCase()
                return q === "" ? tool.fieldList : tool.fieldList.filter(
                    f => (f.group + " " + f.name + " " + f.value).toLowerCase().indexOf(q) >= 0)
            }
            spacing: 10

            Row {
                width: parent.width
                spacing: 8
                Rectangle {
                    width: parent.width - removeAllButton.width - parent.spacing
                    height: 44
                    radius: tool.theme.radiusSmall
                    color: tool.theme.surface
                    border.color: search.activeFocus ? tool.theme.focus : tool.theme.outline
                    border.width: search.activeFocus ? 2 : 1
                    TextInput {
                        id: search
                        objectName: "pivotFieldsSearch"
                        anchors { fill: parent; leftMargin: 12; rightMargin: 12 }
                        verticalAlignment: TextInput.AlignVCenter
                        clip: true
                        activeFocusOnTab: true
                        selectByMouse: true
                        color: tool.theme.ink
                        selectionColor: tool.theme.accent
                        selectedTextColor: tool.theme.accentInk
                        font.pixelSize: tool.theme.bodyPx
                        font.family: tool.theme.family
                        Accessible.name: qsTr("Search details")
                        onTextEdited: tool.fieldQuery = text
                        Text {
                            anchors.verticalCenter: parent.verticalCenter
                            visible: search.text === ""
                            text: qsTr("Search details")
                            color: tool.theme.muted
                            font: search.font
                        }
                    }
                }
                PivotButton {
                    id: removeAllButton
                    objectName: "pivotFieldsRemoveAll"
                    theme: tool.theme
                    enabled: tool.fieldsState === "ready" && tool.fieldList.some(f => f.removable)
                    text: tool.removeAll ? qsTr("Keep Details") : qsTr("Remove All")
                    onClicked: tool.setValue("remove_all", !tool.removeAll)
                }
            }

            // Reading, nothing there, a failure, or what Remove All does.
            Text {
                objectName: "pivotFieldsStatus"
                width: parent.width
                visible: text !== ""
                wrapMode: Text.Wrap
                text: tool.fieldsState === "reading" ? qsTr("Reading the details…")
                    : tool.fieldsState === "failed" ? tool.fieldsError
                    : tool.fieldList.length === 0 ? qsTr("No details are stored in this file.")
                    : tool.removeAll ? qsTr("Every detail that can be removed will be, except orientation and colour profile.")
                    : editor.shown.length === 0 ? qsTr("No details match “%1”.").arg(tool.fieldQuery)
                    // Both forms written out: Qt's %n plural needs a loaded translation.
                    : tool.changeCount === 1 ? qsTr("1 change to save.")
                    : tool.changeCount > 1 ? qsTr("%1 changes to save.").arg(tool.changeCount)
                    : ""
                color: tool.fieldsState === "failed" ? tool.theme.danger : tool.theme.muted
                font.pixelSize: tool.theme.smallPx
                font.family: tool.theme.family
                Accessible.role: Accessible.StaticText
                Accessible.name: text
            }

            ListView {
                id: list
                objectName: "pivotFieldsList"
                width: parent.width
                height: Math.min(contentHeight, 340 * tool.theme.textScale)
                visible: editor.shown.length > 0
                clip: true
                boundsBehavior: Flickable.StopAtBounds
                model: editor.shown
                Accessible.role: Accessible.List
                Accessible.name: qsTr("Details")
                delegate: Column {
                    id: field
                    required property var modelData
                    required property int index
                    readonly property bool first: index === 0 || editor.shown[index - 1].group !== modelData.group
                    readonly property bool changed: tool.changes.hasOwnProperty(modelData.key)
                    readonly property bool removed: tool.removeAll ? modelData.removable
                                                   : changed && tool.changes[modelData.key] === null
                    width: ListView.view ? ListView.view.width : 0

                    Text {
                        visible: field.first
                        topPadding: field.index === 0 ? 0 : 10
                        bottomPadding: 4
                        text: field.modelData.group
                        color: tool.theme.muted
                        font.pixelSize: tool.theme.smallPx
                        font.weight: Font.DemiBold
                        font.family: tool.theme.family
                        Accessible.role: Accessible.Heading
                        Accessible.name: text
                    }
                    Item {
                        width: parent.width
                        height: Math.max(44, valueText.implicitHeight + 12)
                        Text {
                            id: nameText
                            anchors { left: parent.left; verticalCenter: parent.verticalCenter }
                            width: parent.width * 0.36
                            elide: Text.ElideRight
                            text: field.modelData.name
                            color: tool.theme.muted
                            font.pixelSize: tool.theme.smallPx
                            font.family: tool.theme.family
                            // The text box or the value line says the name.
                            Accessible.ignored: true
                        }
                        // Editable: a text box. Otherwise the value as it is.
                        Rectangle {
                            id: box
                            visible: field.modelData.editable && !field.removed
                            anchors { left: nameText.right; leftMargin: 8; right: removeButton.left
                                      rightMargin: 4; verticalCenter: parent.verticalCenter }
                            height: 36
                            radius: tool.theme.radiusSmall
                            color: tool.theme.surface
                            border.color: input.activeFocus ? tool.theme.focus
                                        : field.changed ? tool.theme.accent : tool.theme.outline
                            border.width: input.activeFocus || field.changed ? 2 : 1
                            TextInput {
                                id: input
                                anchors { fill: parent; leftMargin: 8; rightMargin: 8 }
                                verticalAlignment: TextInput.AlignVCenter
                                clip: true
                                activeFocusOnTab: box.visible
                                selectByMouse: true
                                color: tool.theme.ink
                                selectionColor: tool.theme.accent
                                selectedTextColor: tool.theme.accentInk
                                font.pixelSize: tool.theme.bodyPx
                                font.family: tool.theme.family
                                Accessible.name: field.modelData.name
                                Accessible.ignored: !box.visible
                                // Not bound: the text box owns its text while
                                // it is typed in; the change is kept in values.
                                Component.onCompleted: text = field.changed && tool.changes[field.modelData.key] !== null
                                                       ? tool.changes[field.modelData.key] : field.modelData.value
                                onTextEdited: text === field.modelData.value ? tool.keepField(field.modelData.key)
                                                                              : tool.setField(field.modelData.key, text)
                            }
                        }
                        Text {
                            id: valueText
                            visible: !box.visible
                            anchors { left: nameText.right; leftMargin: 8; right: removeButton.left
                                      rightMargin: 4; verticalCenter: parent.verticalCenter }
                            wrapMode: Text.Wrap
                            maximumLineCount: 3
                            elide: Text.ElideRight
                            text: field.modelData.value
                            font.strikeout: field.removed
                            color: field.removed ? tool.theme.muted : tool.theme.ink
                            font.pixelSize: tool.theme.bodyPx
                            font.family: tool.theme.family
                            Accessible.role: Accessible.StaticText
                            Accessible.ignored: !visible
                            Accessible.name: field.removed ? qsTr("%1: %2, will be removed").arg(field.modelData.name).arg(text)
                                                           : qsTr("%1: %2").arg(field.modelData.name).arg(text)
                        }
                        // Remove one field, or keep it again.
                        Rectangle {
                            id: removeButton
                            readonly property bool shown: field.modelData.removable && !tool.removeAll
                            anchors { right: parent.right; verticalCenter: parent.verticalCenter }
                            width: shown ? 44 : 0
                            height: 44
                            visible: shown
                            radius: tool.theme.radiusSmall
                            color: removeArea.containsMouse ? tool.theme.surface : "transparent"
                            border.color: activeFocus ? tool.theme.focus : "transparent"
                            border.width: 2
                            activeFocusOnTab: shown
                            function press() {
                                if (field.removed)
                                    tool.keepField(field.modelData.key)
                                else
                                    tool.setField(field.modelData.key, null)
                            }
                            Accessible.role: Accessible.Button
                            Accessible.ignored: !shown
                            Accessible.name: field.removed ? qsTr("Keep %1").arg(field.modelData.name)
                                                           : qsTr("Remove %1").arg(field.modelData.name)
                            Accessible.onPressAction: press()
                            Keys.onShortcutOverride: event => event.accepted = event.key === Qt.Key_Space
                            Keys.onSpacePressed: press()
                            PivotIcon {
                                anchors.centerIn: parent
                                name: field.removed ? "undo" : "close"
                                size: 16 * tool.theme.textScale
                                color: tool.theme.muted
                            }
                            MouseArea {
                                id: removeArea
                                anchors.fill: parent
                                hoverEnabled: true
                                onClicked: removeButton.press()
                            }
                        }
                    }
                }
            }
        }
    }
}
