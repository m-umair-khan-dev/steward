// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick

// The keyboard focus ring (UX_GUIDELINES F2, T7): a 2 px ring in
// Theme.focusRing, 3:1 or more on every surface (WCAG 2.4.7, 1.4.11).
// Buttons take focus only from the keyboard (their TapHandlers never take
// it), so a ring on activeFocus is a ring for keyboard focus only.
Rectangle {
    property Item target: parent
    property real gap: 3
    anchors.fill: target
    anchors.margins: -gap
    radius: (target && target.radius !== undefined ? target.radius : 0) + gap
    color: "transparent"
    border.color: Theme.focusRing
    border.width: 2
    visible: !!target && target.activeFocus
    z: 100
}
