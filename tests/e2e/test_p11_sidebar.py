# SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Phase 11: the sidebar (GitHub issue #4), with the real pointer.

A Favorites entry hidden from its right-click menu says where to bring it
back and offers Undo; Preferences › General lists every entry with a switch
and restores the sidebar; the slide-out sidebar can be kept open.
"""

from harness.wait import wait_for


def labels(app):
    return [e["label"] for e in app.state()["sidebar"]["entries"]]


def hide_from_menu(app, label):
    app.mouse_click(label, role="button", within="Sidebar", button="right")
    app.mouse_click("Hide", role="menu item")
    wait_for(lambda: label not in labels(app), f"{label} to leave the sidebar")


def general_preferences(app):
    app.action("app.preferences")
    wait_for(lambda: app.state()["dialog"] == "preferences", "Preferences")


def reveal(app, name, role=None):
    """Scrolls Preferences until `name` sits inside the visible part of the
    page and has stopped moving (the list glides after a wheel turn), so a
    click lands on it. Accessibility reports clipped rows as showing too."""
    dialog = app.find_node("Preferences", role="dialog")["extents"]
    # The page starts under the title row; the page list sits on the left
    # (P14-T16), so nothing else sits above it any more.
    top, bottom = dialog[1] + 55, dialog[1] + dialog[3] - 20
    cx, cy = dialog[0] + dialog[2] / 2, (top + bottom) / 2
    last = None
    # Room for long pages: What's New grows by a section each release.
    for _ in range(90):
        node = app.find_node(name, role=role)
        ext = node["extents"] if node else None
        if ext and top <= ext[1] and ext[1] + ext[3] <= bottom:
            if ext == last:
                return
            last = ext
            app.wait_idle()
            continue
        last = None
        below = not ext or ext[1] + ext[3] > bottom
        app.scroll_at(cx, cy, 3 if below else -3)
    raise AssertionError(f"could not scroll {name!r} into view")


def click_pref(app, name, role=None):
    reveal(app, name, role)
    app.mouse_click(name, role=role)


def test_E11_01_hidden_entry_toast_says_where_and_undo_brings_it_back(app):
    hide_from_menu(app, "Music")
    toast = wait_for(lambda: app.state()["last_toast"], "the toast")
    assert "Music hidden" in toast and "Preferences › General" in toast
    app.mouse_click("Undo", role="button")
    wait_for(lambda: "Music" in labels(app), "Music back after Undo")


def test_E11_02_preferences_switch_brings_one_entry_back(app):
    hide_from_menu(app, "Music")
    hide_from_menu(app, "Videos")
    general_preferences(app)
    click_pref(app, "Show in sidebar: Music")
    wait_for(lambda: "Music" in labels(app), "Music back from Preferences")
    assert "Videos" not in labels(app), "only the one switched on comes back"
    assert app.state()["dialog"] == "preferences", "Preferences stays open"
    # And off again from Preferences.
    click_pref(app, "Show in sidebar: Home")
    wait_for(lambda: "Home" not in labels(app), "Home hidden from Preferences")


def test_E11_03_restore_sidebar_in_preferences(app):
    hide_from_menu(app, "Music")
    app.mouse_click("Documents", role="button", within="Sidebar", button="right")
    app.mouse_click("Move Up", role="menu item")
    wait_for(lambda: labels(app).index("Documents") < labels(app).index("Desktop"), "the new order")
    general_preferences(app)
    click_pref(app, "Restore Sidebar", role="button")
    wait_for(lambda: "Music" in labels(app)
             and labels(app).index("Desktop") < labels(app).index("Documents"), "the default sidebar")


def test_E11_03b_a_left_click_opens_the_place_and_only_a_right_click_the_menu(app, home):
    """Reported on a 24.04 laptop: a click on a Favorites entry opened its
    Move Up / Move Down menu as if it were a right click (Qt 6.4)."""
    app.mouse_click("Documents", role="button", within="Sidebar")
    wait_for(lambda: app.folder()["path"] == str(home / "Documents"), "Documents opened")
    assert not app.find_node("Move Up", role="menu item"), "a left click opens no menu"
    app.mouse_click("Downloads", role="button", within="Sidebar", button="right")
    wait_for(lambda: app.find_node("Move Up", role="menu item"), "the menu on a right click")
    assert app.folder()["path"] == str(home / "Documents"), "a right click does not open the place"


def test_E11_04_slide_out_sidebar_can_be_kept_open(app):
    app.mouse_click("Collapse sidebar", role="button")
    wait_for(lambda: not app.state()["sidebar"]["expanded"], "the sidebar to collapse")
    # Point at the rail: the sidebar slides out, with a button to keep it.
    app.point_at(20, 400)
    app.mouse_click("Keep sidebar open", role="button", timeout=10)
    wait_for(lambda: app.state()["sidebar"]["expanded"], "the sidebar to stay open")


def test_E11_05_keep_sidebar_open_switch_in_preferences(app):
    general_preferences(app)
    click_pref(app, "Keep sidebar open")
    wait_for(lambda: not app.state()["sidebar"]["expanded"], "the sidebar to hide")
    click_pref(app, "Keep sidebar open")
    wait_for(lambda: app.state()["sidebar"]["expanded"], "the sidebar to stay open")
