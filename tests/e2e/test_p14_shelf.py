# SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""E14-27: the Shelf's key opens only the Shelf (P14-T44)."""

import os


def test_E14_27_the_shelf_key_opens_only_the_shelf(app_factory, home):
    """Ctrl+Alt+Space runs `steward shelf`. Started that way, Steward shows
    the Shelf and no main window; opening a pinned folder from the Shelf
    brings the window, with that folder."""
    app = app_factory(args=["shelf"])
    app.wait_for(lambda: app.state()["shelf"]["open"], "the Shelf", timeout=15)
    app.wait_for(lambda: app.find_node("Shelf"), "the Shelf on screen", timeout=15)
    assert app.find_node("Steward", role="frame") is None, "no main window, only the Shelf"

    pins = app.state()["shelf"]["pins"]
    assert pins, "the Shelf offers the usual folders"
    first = pins[0]["path"]
    assert os.path.isdir(first)
    # Opened by its button, through the accessibility tree: a key press
    # needs the main window to have keyboard focus, and there is no main
    # window yet.
    first_pin = app.wait_for(
        lambda: next((n for n in app.a11y_names() if n.startswith("1: ")), None),
        "the first pin's button")
    app.a11y_click(first_pin, role="button", within="Shelf")
    app.wait_for(lambda: not app.state()["shelf"]["open"], "the Shelf to close")
    app.wait_for(lambda: app.find_node("Steward", role="frame"), "the main window", timeout=15)
    app.wait_for(lambda: app.folder()["path"] == first, "the main window on the first pinned folder")
