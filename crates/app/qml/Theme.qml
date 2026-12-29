// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

pragma Singleton
import QtQuick

// Colour, size and motion tokens (DESIGN.md §3.6, ADR 0008).
//
// Colours are roles, named for what they do (ink, muted, danger, accentInk),
// never for how they look; QML elsewhere uses only these (P11-T04). Every
// text role meets WCAG 2.2 AA on every surface, 4.5:1, and every icon and
// control colour 3:1 (P11-T03). Colours that depend on the accent or the
// system's colour are worked out here at run time, in OKLCH, so lighter and
// darker shades keep their hue and look evenly spaced across hues (P11-T05).
QtObject {
    id: theme
    property bool dark: false
    property bool systemAccent: false
    property color systemAccentColor: "#77216f"
    // The app's own colours (Preferences › Appearance › Colour). Each has a
    // shade for light and for dark: [accent light, accent dark, text light, text dark].
    // "steward" is the default and matches the app icon: aubergine on warm
    // cream, with the icon's orange and amber layers.
    property string accentName: "steward"
    readonly property var accents: ({
        steward:  ["#77216f", "#b45aa9", "#661c5f", "#e3a6db"],
        blue:     ["#2f6fdb", "#4d8af0", "#2459b8", "#8ab4f8"],
        teal:     ["#12858f", "#2aa5ad", "#0d6d75", "#6fd0d6"],
        green:    ["#2e8b57", "#45a96f", "#23704a", "#82d1a2"],
        orange:   ["#d9690f", "#ef8a33", "#b4560a", "#f6b37a"],
        rose:     ["#cc3d6e", "#e25b8a", "#ab2d5a", "#f19ab9"],
        graphite: ["#4f5563", "#8a90a0", "#3e4350", "#c3c7d1"]
    })
    // The featured colour (Preferences › Appearance), over any other choice:
    // "aqua-splash" (Aqua Splash, the colour of the year 2027) or "" for none.
    property string featured: ""
    readonly property bool aqua: featured === "aqua-splash"
    // Aqua Splash itself: the swatch and decoration. Too pale for text or
    // focus on light surfaces (1.6:1), which take the deeper shades.
    readonly property color aquaSplash: "#85ced1"
    // Aqua Splash's six palettes, each a whole theme around the colour: its
    // surfaces and text in [light, dark]; marks = [accent light, accent dark,
    // accent text light, accent text dark] (the Aqua accent is the same in
    // every palette); kinds = the file-type colours, from the palette's own
    // range (red stays for danger); chart = its series colour; preview = the
    // palette's colours, for the chooser.
    // Surf & Turf (sand and ocean) is the default. Every shade is checked by
    // tests/theme/test_theme_contrast.py.
    property string palette: "surf-turf"
    readonly property var palettes: ({
        "surf-turf": {
            bg: ["#fcf3e4", "#011019"],
            pane: ["#ffffff", "#071922"],
            sidebar: ["#faf1e2", "#04161e"],
            card: ["#ffffff", "#10222b"],
            sunken: ["#f7eedf", "#162832"],
            paneSide: ["#fff7eb", "#05171f"],
            ink: ["#021b2b", "#e2f0fa"],
            muted: ["#395366", "#a5b2bc"],
            faint: ["#536e82", "#849099"],
            disabled: ["#738fa4", "#66727b"],
            segment: ["#eee5d6", "#1d3039"],
            toastBg: ["#172933", "#23363f"],
            marks: ["#1a8d93", "#85ced1", "#04556d", "#98cde3"],
            kinds: { images: "#846c5a", documents: "#467896", pdfs: "#b29985", videos: "#73a6c6", audio: "#a0b388", archives: "#5b8dac", code: "#7c8e65", installers: "#687951", other: "#898488" },
            chart: "#846c5a",
            preview: ["#b3c69b", "#b3c9c1", "#85ced1", "#5587a6", "#e6dac5", "#ebd1bc", "#c2a68d", "#9c979b"]
        },
        "space": {
            bg: ["#f3f3fe", "#050e1f"],
            pane: ["#ffffff", "#0c1628"],
            sidebar: ["#f1f1fe", "#091325"],
            card: ["#ffffff", "#151f32"],
            sunken: ["#eeeefc", "#1b2539"],
            paneSide: ["#f8f8fc", "#0a1426"],
            ink: ["#0d172f", "#e6eefd"],
            muted: ["#42506c", "#a9b0be"],
            faint: ["#5c6a88", "#888e9c"],
            disabled: ["#7c8baa", "#6a707d"],
            segment: ["#e4e5f2", "#222d41"],
            toastBg: ["#1f2735", "#2a3342"],
            marks: ["#1a8d93", "#85ced1", "#2a4a88", "#a9c5f7"],
            kinds: { images: "#d28faf", documents: "#36598a", pdfs: "#995b7a", videos: "#b06aa4", audio: "#a7a8c1", archives: "#6388bc", code: "#62738a", installers: "#7ba0d6", other: "#91818a" },
            chart: "#d28faf",
            preview: ["#85ced1", "#2b4d7d", "#aaabc4", "#74859d", "#74606c", "#924e87", "#d28faf", "#c6174d"]
        },
        "medley": {
            bg: ["#fcf3e1", "#150c05"],
            pane: ["#ffffff", "#1d140b"],
            sidebar: ["#faf1df", "#1a1109"],
            card: ["#ffffff", "#271d14"],
            sunken: ["#f8efdc", "#2d231a"],
            paneSide: ["#fef8eb", "#1b120a"],
            ink: ["#261404", "#f8ebe0"],
            muted: ["#614b3a", "#baada4"],
            faint: ["#7c6553", "#988c82"],
            disabled: ["#9e8673", "#796e65"],
            segment: ["#eee5d3", "#352b21"],
            toastBg: ["#312417", "#3e3022"],
            marks: ["#1a8d93", "#85ced1", "#6c4302", "#dfbe98"],
            kinds: { images: "#d39b41", documents: "#806789", pdfs: "#a8583b", videos: "#ae93b8", audio: "#da8567", archives: "#7c920b", code: "#94ab34", installers: "#767709", other: "#8c8290" },
            chart: "#d39b41",
            preview: ["#85ced1", "#9eb540", "#d5d617", "#9b803b", "#a086aa", "#f9a182", "#d39b41", "#815e2d"]
        },
        "destinations": {
            bg: ["#fbf2ed", "#170a0a"],
            pane: ["#ffffff", "#1f1212"],
            sidebar: ["#f9f0eb", "#1c0f0f"],
            card: ["#ffffff", "#291b1b"],
            sunken: ["#f6eee8", "#2f2121"],
            paneSide: ["#fdf7f3", "#1d1010"],
            ink: ["#271210", "#f8eae8"],
            muted: ["#624946", "#baacab"],
            faint: ["#7f6462", "#988b89"],
            disabled: ["#9f8380", "#796d6b"],
            segment: ["#ede4df", "#372828"],
            toastBg: ["#342120", "#412d2c"],
            marks: ["#1a8d93", "#85ced1", "#035379", "#9acbed"],
            kinds: { images: "#a0601a", documents: "#2a6c98", pdfs: "#d18d4d", videos: "#4d8dbb", audio: "#a19e9b", archives: "#787624", code: "#65a6d5", installers: "#b0af60", other: "#898582" },
            chart: "#a0601a",
            preview: ["#987c61", "#ad6c29", "#bb5b40", "#782b39", "#c8c4c1", "#85ced1", "#2a6c98", "#b0af60"]
        },
        "birds": {
            bg: ["#faf3ea", "#001213"],
            pane: ["#ffffff", "#051a1b"],
            sidebar: ["#f8f1e8", "#021718"],
            card: ["#ffffff", "#0d2325"],
            sunken: ["#f5eee5", "#142a2b"],
            paneSide: ["#fef7ee", "#031819"],
            ink: ["#001d20", "#e0f1f3"],
            muted: ["#34565a", "#a3b3b5"],
            faint: ["#4d6f73", "#829293"],
            disabled: ["#6f9296", "#647375"],
            segment: ["#ece5dc", "#1b3132"],
            toastBg: ["#132b2c", "#1f3739"],
            marks: ["#1a8d93", "#85ced1", "#055959", "#94d1d1"],
            kinds: { images: "#a79d8f", documents: "#324bb5", pdfs: "#c1991f", videos: "#4967d3", audio: "#7798fd", archives: "#56b486", code: "#54acc4", installers: "#817137", other: "#8f8477" },
            chart: "#a79d8f",
            preview: ["#b8ad9f", "#85ced1", "#1f7f96", "#2f47b0", "#ba9212", "#3a9a6e", "#5f8a7c", "#9b8b51"]
        },
        "pool": {
            bg: ["#edf7f6", "#090c1f"],
            pane: ["#ffffff", "#111428"],
            sidebar: ["#ebf5f4", "#0e1125"],
            card: ["#ffffff", "#1a1e32"],
            sunken: ["#e8f2f1", "#202439"],
            paneSide: ["#f1fbfa", "#0f1226"],
            ink: ["#10172f", "#e8edfb"],
            muted: ["#454f6c", "#abb0bd"],
            faint: ["#5f6988", "#898e9b"],
            disabled: ["#7f8aaa", "#6b707c"],
            segment: ["#dfe8e8", "#272b41"],
            toastBg: ["#222635", "#2e3242"],
            marks: ["#1a8d93", "#85ced1", "#3b4392", "#b3c0fd"],
            kinds: { images: "#ff741f", documents: "#606bb0", pdfs: "#d75b00", videos: "#7e387b", audio: "#b54564", archives: "#6cb52a", code: "#8b99e1", installers: "#b9af03", other: "#828596" },
            chart: "#ff741f",
            preview: ["#ede236", "#ff741f", "#ce5c79", "#bc152b", "#7ec942", "#85ced1", "#606bb0", "#7a3477"]
        }
    })
    readonly property var paletteSet: palettes[palette] || palettes["surf-turf"]
    readonly property var accentSet: aqua ? paletteSet.marks : (accents[accentName] || accents.steward)
    property bool motion: true

    // --- text size --------------------------------------------------------------
    // The system's text size (GNOME's Large Text and text-scaling-factor, or
    // STEWARD_TEXT_SCALE in tests), from the controller. Every UI font size
    // goes through px(), so Steward's text grows with everyone else's
    // (WCAG 1.4.4; UX_GUIDELINES F1). A lint keeps new literals out.
    property real textScale: 1.0
    // The layout switches (UX_GUIDELINES T48), from Preferences; on = the
    // design from the UX pass, off = the one before it.
    property bool popovers: true
    property bool wrapNames: true
    property bool quietFolders: true
    property bool homeInPath: true
    property bool shortStatus: true
    property bool groupLabel: false
    function px(n) { return Math.round(n * textScale) }
    // The type roles, for new and shared components.
    readonly property int textCaption: px(11)
    readonly property int textBody: px(13)
    readonly property int textBodyLarge: px(14)
    readonly property int textTitle: px(17)
    readonly property int textHeadline: px(20)
    readonly property int textDisplay: px(22)

    // --- spacing and shape -----------------------------------------------------
    // A 4 px grid and four corner sizes (UX_GUIDELINES F10).
    readonly property int space1: 4
    readonly property int space2: 8
    readonly property int space3: 12
    readonly property int space4: 16
    readonly property int space5: 24
    readonly property int space6: 32
    readonly property int radiusSmall: 4
    readonly property int radiusMedium: 8
    readonly property int radiusLarge: 12
    readonly property int radiusCard: 14
    // Dialogs and sheets: the largest surface gets the roundest corner.
    readonly property int radiusDialog: 18

    // --- surfaces ---------------------------------------------------------------
    // The default colours take the icon's warm cream; Ubuntu's accent and the
    // other colours sit on plain neutrals; Aqua Splash takes the surfaces and
    // text of its chosen palette (below). sunken is the darkest light
    // surface (lightest dark one): text roles are measured against it.
    readonly property bool warm: !aqua && !systemAccent && accentName === "steward"
    function pick(role, warmLight, warmDark, plainLight, plainDark) {
        if (aqua) return paletteSet[role][dark ? 1 : 0]
        return warm ? (dark ? warmDark : warmLight) : (dark ? plainDark : plainLight)
    }
    readonly property color bg: pick("bg", "#f6f1ea", "#120d11", "#f4f4f6", "#0e0e10")
    readonly property color pane: pick("pane", "#fffdf9", "#1b1519", "#ffffff", "#161618")
    readonly property color sidebar: pick("sidebar", "#f3ede5", "#171215", "#f2f2f4", "#131315")
    readonly property color card: pick("card", "#fffdf9", "#241d22", "#ffffff", "#1f1f22")
    readonly property color sunken: pick("sunken", "#f0e9e0", "#2a2228", "#efeff2", "#252528")
    readonly property color paneSide: pick("paneSide", "#f9f5ef", "#191417", "#f8f8fa", "#141416")

    // --- text -------------------------------------------------------------------
    // Three levels, all readable: ink 13:1 and more, muted about 7:1, faint
    // about 4.6:1 on sunken. disabled is for controls that cannot be used
    // (WCAG exempts them) and nothing else.
    readonly property color ink: pick("ink", "#26191f", "#f3ede8", "#18181c", "#ededf0")
    readonly property color mutedBase: pick("muted", "#57494f", "#b8acb1", "#4f4f57", "#afafb7")
    readonly property color faintBase: pick("faint", "#71656d", "#96898f", "#6b6b73", "#8d8d97")
    // "Stronger contrast" (UX_GUIDELINES T39, off by default): secondary text
    // to 7:1 (WCAG 1.4.6, AAA) and control edges and the focus ring to 4.5:1.
    property bool strictContrast: false
    // Preferences › Appearance › Show sizes on folders (folder-sizes), off
    // by default: folder cards show how many items, not how much space.
    property bool folderSizes: false
    // An assistive tool is on (screen reader, magnifier, on-screen keyboard):
    // controls otherwise shown only on hover stay shown (UX_GUIDELINES E3).
    property bool assistive: false
    readonly property real textMinimum: strictContrast ? 7.0 : 1.0
    readonly property color muted: ensureContrast(mutedBase, sunken, textMinimum)
    readonly property color faint: ensureContrast(faintBase, sunken, textMinimum)
    readonly property color disabled: pick("disabled", "#958890", "#7f7379", "#8a8a92", "#6f6f78")

    readonly property color line: dark ? Qt.rgba(1, 1, 1, 0.07) : alpha(ink, 0.08)
    readonly property color track: dark ? Qt.rgba(1, 1, 1, 0.06) : alpha(ink, 0.05)
    readonly property color hover: dark ? Qt.rgba(1, 1, 1, 0.05) : alpha(ink, 0.04)
    // The edge of a control when the edge is what shows it is there (a
    // secondary button, a text field): 3:1 on every surface (WCAG 1.4.11).
    // line stays for dividers, which are decoration.
    readonly property color controlEdge: ensureContrast(disabled, sunken, strictContrast ? 4.5 : 3.0)
    // The keyboard focus ring: the accent, at least 3:1 on every surface.
    readonly property color focusRing: ensureContrast(accent, sunken, strictContrast ? 4.5 : 3.0)
    // The pill behind a segmented control's choice.
    readonly property color segment: pick("segment", "#ece6dd", "#2e262c", "#ececf2", "#2c2a3d")

    // --- accent -----------------------------------------------------------------
    // accent marks the selection and focus; accentText is the accent as text;
    // accentFill is the accent behind white (accentInk) text and icons. The
    // system's colour comes as one value, so its shades are worked out here
    // (libadwaita does the same): Ubuntu's orange as text would be 3.6:1.
    // The featured colour wins over Ubuntu's accent too.
    readonly property bool useSystem: systemAccent && !aqua
    readonly property color accent: useSystem ? systemAccentColor : accentSet[dark ? 1 : 0]
    readonly property color accentText: ensureContrast(useSystem ? systemAccentColor : accentSet[dark ? 3 : 2],
                                                       sunken, 4.5)
    readonly property color accentFill: ensureContrast(accent, accentInk, 4.6)
    readonly property color accentFillHover: shiftLightness(accentFill, -0.05)
    readonly property color accentInk: "#ffffff"

    // --- meaning ----------------------------------------------------------------
    // danger is only for destroying things (Empty Trash, Delete) and errors:
    // no file kind or decoration uses red, so red keeps its warning.
    readonly property color danger: "#c01c28"
    readonly property color dangerHover: "#a7011a"
    readonly property color dangerText: dark ? "#f25352" : "#c01c28"
    readonly property color success: dark ? "#409c68" : "#147948"
    readonly property color successFill: alpha("#2c8a57", dark ? 0.22 : 0.12)
    readonly property color successLine: alpha("#2c8a57", 0.35)
    readonly property color successText: dark ? "#8fd6ad" : "#1f6b42"
    readonly property color warning: dark ? "#c07c1b" : "#965d04"
    // Markdown alerts (P11-T18): Note and Important, beside success,
    // warning and danger; text on cards at 4.5:1 or more.
    readonly property color infoText: dark ? "#7cb4ff" : "#0b5cad"
    readonly property color importantText: dark ? "#c4a5f7" : "#6e3fb5"
    // Usage charts (AI Agents): one series colour.
    readonly property color chart: aqua ? paletteSet.chart : "#d97757"

    // --- overlays and effects ---------------------------------------------------
    // The dimmed backdrop behind dialogs, search and Peek, at a strength.
    function scrim(strength) { return Qt.rgba(0.05, 0.04, 0.1, strength) }
    // White on a coloured fill (folder glass, chips over a picture), at a strength.
    function fillInk(strength) { return Qt.rgba(1, 1, 1, strength) }
    readonly property color caption: Qt.rgba(0.1, 0.1, 0.15, 0.7)   // text box over a picture
    readonly property color shadow: "#1a1240"
    readonly property color toastBg: pick("toastBg", "#2e2128", "#3a2e36", "#26262b", "#323238")
    readonly property color paper: "#efedf8"                         // a sheet peeking out of a folder
    // The scenes in Tips (P11-T41): a page, the marks on it, the pointer,
    // a picture's sky [top, bottom] and sun, and a star.
    readonly property color tipPage: dark ? "#f3ede8" : "#ffffff"
    readonly property color tipPageMark: "#26191f"
    readonly property color tipPointer: "#ffffff"
    readonly property color tipPointerEdge: "#1d1418"
    readonly property var tipSky: dark ? ["#3c4d7a", "#a2617a"] : ["#9cc3ef", "#f6c9a4"]
    readonly property color tipSun: "#fff2c4"
    readonly property color star: "#e0a325"
    // Colour tags (P11-T49), bright enough to read on light and dark.
    readonly property var tagColours: ({
        red: "#e5484d", orange: "#f08c2e", yellow: "#e9c13a", green: "#46a758",
        blue: "#3b82f6", purple: "#a35ad8", grey: "#8e8c99"
    })
    function tag(id) { return tagColours[id] || tagColours.grey }
    // Preferences › Optional Features: each card's own colour (the icon
    // tile, and a wash while the feature is on). Search uses the accent.
    readonly property var featureTints: ({ versions: "#3f7fd9", gate: "#d26a2e" })
    function feature(id) { return featureTints[id] || accent }
    // The drawn computer on About This Computer: [body, screen top, screen bottom, stand].
    readonly property var device: dark ? ["#2b2840", "#55536a", "#3a384c", "#55536a"]
                                       : ["#2b2840", "#d9d8e2", "#b9b7c6", "#c9c7d4"]

    // A link without a picture: a gradient from its hue (degrees), dark
    // enough that the white initial on it reads as large text (3:1).
    function placeholder(hue, step) {
        const L = (dark ? 0.42 : 0.62) - step * 0.06
        return fromOklch(L, 0.13, (hue % 360) * Math.PI / 180)
    }

    // Accepts a colour or a colour name ("#6bbe91"): names have no r, g, b.
    function alpha(c, a) { const k = Qt.lighter(c, 1.0); return Qt.rgba(k.r, k.g, k.b, a) }
    // A colour laid over the pane, made opaque, as #rrggbb (the Markdown
    // renderer takes plain colours, P11-T18); tint() at a given strength.
    function solid(c) {
        const b = pane
        return Qt.rgba(c.r * c.a + b.r * (1 - c.a), c.g * c.a + b.g * (1 - c.a), c.b * c.a + b.b * (1 - c.a), 1).toString()
    }
    function tint(c, a) { return solid(alpha(c, a)) }

    // --- file kinds -------------------------------------------------------------
    // [deep, light]. Folders take the chosen colour; the other kinds keep
    // theirs. light is the same hue at one OKLCH lightness for every kind, so
    // the light tints look equally light. In dark mode a deep colour that
    // would sink into the cards (under 3:1) is lifted until it shows.
    // PDFs are terracotta, not red: red is kept for danger.
    readonly property color folderDeep: useSystem ? systemAccentColor : accentSet[0]
    readonly property var kindBase: ({
        folders: folderDeep, images: "#dc7409", videos: "#13778a", audio: "#be3d77",
        pdfs: "#b4532a", documents: "#2c6cd6", archives: "#2c8a57", installers: "#4c5361",
        code: "#3a49b5", other: "#7a7d86"
    })
    // Aqua Splash: folders take Aqua Splash (a shade deep enough for the
    // glass), the other kinds the palette's colours.
    readonly property color aquaFolder: "#45b3b8"
    readonly property var kindColours: aqua
        ? Object.assign({}, kindBase, paletteSet.kinds, { folders: aquaFolder })
        : kindBase
    readonly property var tints: {
        const out = {}
        for (const kind in kindColours) {
            const base = Qt.lighter(kindColours[kind], 1.0)
            const deep = dark ? ensureContrast(base, card, 3.0) : base
            const lch = toOklch(base)
            const light = fromOklch(0.78, lch[1] * 0.75, lch[2])
            // [deep, light, badge, glass]: badge carries white text (4.5:1);
            // glass is the ink on a folder's light glass front (P11-T30).
            out[kind] = [deep, light, ensureContrast(base, accentInk, 4.5),
                         ensureContrast(base, glassDarkest(light, deep), 4.8)]
        }
        return out
    }
    // The darkest spot behind a folder's count (dark text is measured
    // against the darkest spot, W3C F83): the light tint at 70%
    // (GlassFolder.qml) over the folder's deep back, where no sheet of paper
    // shows through. 4.8:1 there leaves room for the blur and antialiasing
    // (a screenshot measured 4.4 where the sum said 4.5).
    function glassDarkest(light, deep) {
        return Qt.rgba(light.r * 0.7 + deep.r * 0.3, light.g * 0.7 + deep.g * 0.3,
                       light.b * 0.7 + deep.b * 0.3, 1)
    }
    function deep(kind) { return (tints[kind] || tints.other)[0] }
    function light(kind) { return (tints[kind] || tints.other)[1] }
    // A kind's colour behind white text or a white glyph (file badges, chips).
    function badge(kind) { return (tints[kind] || tints.other)[2] }
    // Text and marks on a folder's light glass front: the kind's colour,
    // darkened just enough for 4.5:1 there (white was about 2:1).
    function glass(kind) { return (tints[kind] || tints.other)[3] }

    // --- colour maths (WCAG 2.2 contrast, OKLCH) --------------------------------
    function _lin(c) { return c <= 0.04045 ? c / 12.92 : Math.pow((c + 0.055) / 1.055, 2.4) }
    function _gam(c) { return c <= 0.0031308 ? 12.92 * c : 1.055 * Math.pow(c, 1 / 2.4) - 0.055 }
    function luminance(c) {
        const k = Qt.lighter(c, 1.0)
        return 0.2126 * _lin(k.r) + 0.7152 * _lin(k.g) + 0.0722 * _lin(k.b)
    }
    function contrast(a, b) {
        const x = luminance(a), y = luminance(b)
        return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05)
    }
    // [L, C, h] (Björn Ottosson's OKLab, in polar form).
    function toOklch(c) {
        const k = Qt.lighter(c, 1.0)
        const r = _lin(k.r), g = _lin(k.g), b = _lin(k.b)
        const l = Math.cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b)
        const m = Math.cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b)
        const s = Math.cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b)
        const L = 0.2104542553 * l + 0.7936177850 * m - 0.0040720468 * s
        const A = 1.9779984951 * l - 2.4285922050 * m + 0.4505937099 * s
        const B = 0.0259040371 * l + 0.7827717662 * m - 0.8086757660 * s
        return [L, Math.sqrt(A * A + B * B), Math.atan2(B, A)]
    }
    function _rgb(L, C, h) {
        const A = C * Math.cos(h), B = C * Math.sin(h)
        const l = Math.pow(L + 0.3963377774 * A + 0.2158037573 * B, 3)
        const m = Math.pow(L - 0.1055613458 * A - 0.0638541728 * B, 3)
        const s = Math.pow(L - 0.0894841775 * A - 1.2914855480 * B, 3)
        return [4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s,
                -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s,
                -0.0041960863 * l - 0.7034186147 * m + 1.7076147010 * s]
    }
    // A colour from OKLCH; out of the screen's range, chroma is lowered
    // (the hue and lightness stay) until it fits.
    function fromOklch(L, C, h) {
        let rgb = _rgb(L, C, h)
        while (C > 0 && rgb.some(v => v < -0.0001 || v > 1.0001)) {
            C = Math.max(0, C - 0.004)
            rgb = _rgb(L, C, h)
        }
        const clamp = v => Math.min(1, Math.max(0, _gam(Math.min(1, Math.max(0, v)))))
        return Qt.rgba(clamp(rgb[0]), clamp(rgb[1]), clamp(rgb[2]), 1)
    }
    // The same colour, lighter (+) or darker (-) in OKLCH lightness.
    function shiftLightness(c, delta) {
        const lch = toOklch(c)
        return fromOklch(Math.min(1, Math.max(0, lch[0] + delta)), lch[1], lch[2])
    }
    // c, moved in lightness only (away from `against`) until it has at
    // least `ratio` contrast with it. Unchanged if it already has.
    function ensureContrast(c, against, ratio) {
        if (contrast(c, against) >= ratio) return c
        const lighten = luminance(against) < 0.18
        const lch = toOklch(c)
        let L = lch[0], out = c
        for (let i = 0; i < 200 && contrast(out, against) < ratio; i++) {
            L = lighten ? Math.min(1, L + 0.005) : Math.max(0, L - 0.005)
            out = fromOklch(L, lch[1], lch[2])
            if (L <= 0 || L >= 1) break
        }
        return out
    }

    // QtQuick.Effects (blur, shadows, GPU tinting) is in Qt 6.5+. Ubuntu
    // 24.04 has Qt 6.4: Main.qml checks at start-up and sets this; without it
    // the Fx* components and Icon.qml use their fallbacks.
    property bool effects: false
    // The icon tint (fx/Tint.qml, QtQuick.Effects), made once for every icon
    // to share; only with effects, so Qt 6.4 never loads it (P14-T84).
    readonly property Component tintEffect: effects ? Qt.createComponent("qrc:/fx/Tint.qml") : null

    readonly property int radius: 12
    readonly property int springMs: 220
}
