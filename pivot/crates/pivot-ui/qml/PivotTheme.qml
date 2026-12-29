// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

// The look Pivot's components draw with: exactly the token names in
// interfaces/appearance.schema.json. The standalone app uses this one; an
// app that embeds Pivot (Steward) passes an object with the same properties
// made from its own theme, and Pivot then matches it.
//
// The accent is Pivot's own until the name and colour are decided (HUMAN):
// not Steward's aubergine, and never orange.
import QtQuick

QtObject {
    id: theme

    property bool dark: false
    property bool highContrast: false

    property color accent: dark ? "#6cc4d4" : "#1f6f7d"
    // Not onAccent or onSurface: QML reads on + capital as a signal handler,
    // so such a property reads as nothing and text falls back to black.
    property color accentInk: dark ? "#0b2328" : "#ffffff"
    property color surface: dark ? "#1d1b20" : "#faf7f2"
    property color surfaceRaised: dark ? "#29262d" : "#ffffff"
    property color ink: dark ? "#f3eff6" : "#1c1a1f"
    property color muted: highContrast ? ink : (dark ? "#bdb6c4" : "#57515c")
    property color outline: highContrast ? ink : (dark ? "#4a4550" : "#d6cfc7")
    property color focus: accent
    property color danger: dark ? "#ff9b91" : "#b3261e"
    property color scrim: dark ? "#99000000" : "#59000000"

    property real textScale: 1.0
    property real bodyPx: 14 * textScale
    property real smallPx: 12.5 * textScale
    property string family: Qt.application.font.family

    property real radius: 14
    property real radiusSmall: 9

    property bool motion: true
    property int duration: 120

    // Fills a theme from a JSON snapshot (appearance.schema.json), as sent
    // by Pivot1.GetAppearance or written by Steward.
    function apply(snapshot) {
        const s = typeof snapshot === "string" ? JSON.parse(snapshot) : snapshot
        if (!s || s.schema !== "pivot.appearance/1")
            return false
        dark = !!s.dark
        highContrast = !!s.high_contrast
        const c = s.colors || {}
        const names = { accent: "accent", on_accent: "accentInk", surface: "surface",
                        surface_raised: "surfaceRaised", on_surface: "ink",
                        muted: "muted", outline: "outline", focus: "focus",
                        danger: "danger", scrim: "scrim" }
        for (const key in names)
            if (c[key]) theme[names[key]] = c[key]
        if (s.text) {
            if (s.text.scale) textScale = s.text.scale
            if (s.text.family) family = s.text.family
        }
        if (s.shape && s.shape.radius_px) radius = s.shape.radius_px
        if (s.shape && s.shape.radius_small_px) radiusSmall = s.shape.radius_small_px
        if (s.motion) {
            motion = s.motion.enabled !== false
            if (s.motion.duration_ms) duration = s.motion.duration_ms
        }
        return true
    }
}
