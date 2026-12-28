// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

// Pivot's drag wheel for GNOME Shell (P4).
//
// The Shell sees every drag start and end (Main.xdndHandler, for Wayland
// and X11 apps alike) but not what is dragged. So the extension only does
// the gesture: while a drag runs it watches Shift, and on a tap (pressed and
// released within TAP_MS) it asks Pivot over D-Bus for its drop wheel and
// moves that window under the pointer. The drop then lands in Pivot, which
// receives the files and converts them.
//
// Idle cost: two signal connections. The Shift watch runs only during a
// drag. Without Pivot installed the D-Bus call fails quietly.

import GLib from 'gi://GLib';
import Gio from 'gi://Gio';
import Clutter from 'gi://Clutter';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';
import {Extension} from 'resource:///org/gnome/shell/extensions/extension.js';

const BUS_NAME = 'io.github.m_umair_khan_dev.pivot';
const OBJECT_PATH = '/io/github/m_umair_khan_dev/pivot';
const SHELL1 = 'io.github.m_umair_khan_dev.pivot.Shell1';
// Pivot's drop wheel window (pivot-app, Main.qml).
const WHEEL_APP_ID = 'io.github.m_umair_khan_dev.pivot';
const WHEEL_TITLE = 'Pivot Drop Wheel';
const POLL_MS = 40;
const TAP_MS = 450;

export default class PivotDragWheel extends Extension {
    enable() {
        this._signals = [
            [Main.xdndHandler, Main.xdndHandler.connect('drag-begin', () => this._dragBegan())],
            [Main.xdndHandler, Main.xdndHandler.connect('drag-end', () => this._dragEnded())],
            [global.display, global.display.connect('window-created', (_d, win) => this._place(win))],
        ];
        this._poll = 0;
        this._point = null;
    }

    disable() {
        for (const [object, id] of this._signals)
            object.disconnect(id);
        this._signals = [];
        this._stopWatching();
        if (this._point)
            this._call('HideDropTarget', null);
        this._point = null;
    }

    _dragBegan() {
        this._stopWatching();
        let shiftWas = false;
        let pressedAt = 0;
        this._poll = GLib.timeout_add(GLib.PRIORITY_DEFAULT, POLL_MS, () => {
            const [x, y, mods] = global.get_pointer();
            const down = (mods & Clutter.ModifierType.SHIFT_MASK) !== 0;
            const now = GLib.get_monotonic_time() / 1000;
            if (down && !shiftWas)
                pressedAt = now;
            else if (!down && shiftWas && now - pressedAt < TAP_MS)
                this._show(x, y);
            shiftWas = down;
            return GLib.SOURCE_CONTINUE;
        });
    }

    _dragEnded() {
        this._stopWatching();
        if (!this._point)
            return;
        this._point = null;
        // Let Pivot take the drop first; it hides the wheel itself after one.
        GLib.timeout_add(GLib.PRIORITY_DEFAULT, 300, () => {
            this._call('HideDropTarget', null);
            return GLib.SOURCE_REMOVE;
        });
    }

    _stopWatching() {
        if (this._poll) {
            GLib.source_remove(this._poll);
            this._poll = 0;
        }
    }

    _show(x, y) {
        this._point = [x, y];
        // The window may exist already (hidden after the last drag).
        for (const actor of global.get_window_actors()) {
            if (this._isWheel(actor.meta_window))
                this._move(actor.meta_window);
        }
        this._call('ShowDropTarget', new GLib.Variant('(ii)', [x, y]));
    }

    _isWheel(win) {
        return win && win.get_title() === WHEEL_TITLE &&
            (win.get_gtk_application_id() === WHEEL_APP_ID ||
             win.get_wm_class() === WHEEL_APP_ID || win.get_wm_class() === 'pivot-app');
    }

    _place(win) {
        if (!this._point)
            return;
        // The title arrives with the first frame on Wayland.
        const tryMove = () => {
            if (this._isWheel(win))
                this._move(win);
        };
        tryMove();
        const id = win.connect('notify::title', () => {
            tryMove();
            win.disconnect(id);
        });
    }

    _move(win) {
        if (!this._point)
            return;
        const [x, y] = this._point;
        const rect = win.get_frame_rect();
        win.move_frame(true, Math.round(x - rect.width / 2), Math.round(y - rect.height / 2));
        win.make_above();
    }

    _call(method, args) {
        Gio.DBus.session.call(BUS_NAME, OBJECT_PATH, SHELL1, method, args, null,
            Gio.DBusCallFlags.NONE, 5000, null, (connection, result) => {
                try {
                    connection.call_finish(result);
                } catch (e) {
                    // Pivot is not installed or not answering: stay quiet.
                }
            });
    }
}
