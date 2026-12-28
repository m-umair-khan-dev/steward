<!--
SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
SPDX-License-Identifier: GPL-3.0-or-later
-->

# Pivot Drag Wheel (GNOME Shell extension, P4)

While you drag files from any app (Files, the desktop, a browser's
downloads), press and release Shift: Pivot's wheel opens under the pointer.
Drop on a format to convert. The original stays.

## How it works

GNOME Shell sees every drag start and end, for Wayland and X11 apps alike,
but not what is being dragged. So the extension does only the gesture:

1. During a drag it reads Shift every 40 ms (`global.get_pointer()`); between
   drags it does nothing but keep two signal connections.
2. On a tap (Shift pressed and released within 450 ms) it calls
   `io.github.m_umair_khan_dev.pivot.Shell1.ShowDropTarget(x, y)` on the
   session bus (Pivot starts on demand) and moves Pivot's "Pivot Drop Wheel"
   window under the pointer, above other windows.
3. The drag enters that window, so Pivot learns which files they are and
   shows the formats that fit; the drop lands in Pivot, which converts.
4. When the drag ends anywhere else, `HideDropTarget` closes the window.

Without Pivot installed the D-Bus call fails quietly and nothing appears.

## Install (development)

```sh
make shell-install   # from pivot/: copies the extension to ~/.local/share/gnome-shell/extensions
gnome-extensions enable pivot@m-umair-khan-dev.github.io
```

On Wayland, GNOME Shell loads a new extension after you log out and in.

## Checked by a person (HUMAN)

The drag gesture needs a real GNOME session; it is listed in
`docs/tangerine-integration` and in Steward's `docs/progress/human-checks.md`.
