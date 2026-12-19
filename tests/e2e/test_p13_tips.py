# SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Phase 13: Tips and What's New for the optional features (P13-T10).

The three optional features are off until turned on, so each tip's Try It
opens Preferences on the Optional page, where the switches are.
"""

from gi.repository import GLib

from harness.wait import wait_for
from test_p11_sidebar import reveal


def s(value: str) -> GLib.Variant:
    return GLib.Variant("s", value)


def dialog(app):
    return (app.state()["active_window"]["dialog"] or {}).get("type")


def tip(app):
    data = app.state()["dialog_data"]
    return data.get("current") if dialog(app) == "tips" else None


TIPS = [
    ("versions", "Safety and Space", "Previous Versions", "Bring back an earlier copy"),
    ("plain-search", "Finding Files", "Plain-Language Search", "Search the way you would ask"),
    ("assistants", "Safety and Space", "AI Assistant Gate", "Let an AI assistant help, safely"),
]


def test_E13_15_tips_for_the_optional_features_open_preferences(app):
    for tip_id, group, name, title in TIPS:
        app.action("win.tips", s(""))
        wait_for(lambda: tip(app) is not None, "Tips")
        # Tips opens on the first tip, so the feature's group is folded.
        app.mouse_click(group, role="button", within="Tips")
        app.mouse_click(name, role="list item", within="Tips")
        wait_for(lambda: tip(app) == tip_id, f"the {name} tip")
        assert title in app.a11y_names(), title
        # Try It: Preferences, on the Optional page.
        app.mouse_click("Open Optional Features", role="button", within="Tips")
        wait_for(lambda: dialog(app) == "preferences", "Preferences")
        assert app.state()["dialog_data"].get("page") == "optional"
        wait_for(lambda: app.find_node("Previous versions", within="Preferences"),
                 "the Optional page's switches")
        app.press("escape")
        wait_for(lambda: dialog(app) is None, "Preferences closed")


def test_E13_16_whats_new_names_the_optional_features(app):
    app.action("win.whats-new")
    wait_for(lambda: dialog(app) == "preferences", "Preferences › What's New")
    # 1.6.0 brought the optional features; newer notes sit above it, so
    # its notes are scrolled into view first: down to their last line, as
    # the heading alone can leave the lines under it out of view.
    reveal(app, "Steward 1.6.0", role="heading")
    reveal(app, "Tips for the three new features, each with a button that opens Preferences › Optional.")
    wait_for(lambda: any("Previous versions" in n for n in app.a11y_names()),
             "the 1.6.0 notes list Previous versions")
    names = " ".join(app.a11y_names())
    assert "Plain-language search" in names
    assert "AI assistant gate" in names
