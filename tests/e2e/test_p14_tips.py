# SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Phase 14: the Tips list in groups that fold (P14-T45).

Seventeen tips in one list were too many to take in, so they sit in four
groups. The group of the tip on screen is open; the others fold away, and
Previous/Next still walk through every tip, opening each group in turn.
"""

from gi.repository import GLib

from harness.wait import wait_for


def s(value: str) -> GLib.Variant:
    return GLib.Variant("s", value)


def tip(app):
    data = app.state()["dialog_data"]
    dialog = (app.state()["active_window"]["dialog"] or {}).get("type")
    return data.get("current") if dialog == "tips" else None


def showing(app, name):
    return app.find_node(name, role="list item", within="Tips") is not None


def test_E14_28_tips_fold_into_groups(app):
    app.action("win.tips", s(""))
    wait_for(lambda: tip(app) == "tabs", "Tips on the first tip")

    # Every tip has a group, and the five headers are on screen (Group by
    # Kind joined in P14-T71, the "Make It Yours" group in P14-T73).
    tips = app.state()["dialog_data"]["tips"]
    assert len(tips) == 21
    assert [t["group"] for t in tips].count("around") == 4
    assert [t["group"] for t in tips].count("yours") == 3
    for header in ("Getting Around", "Finding Files", "Organising", "Safety and Space", "Make It Yours"):
        assert app.find_node(header, role="button", within="Tips"), header

    # Only the first group is open.
    wait_for(lambda: showing(app, "Tabs"), "the Getting Around tips")
    assert not showing(app, "Peek")
    assert not showing(app, "Undo")

    # A header opens its group; a second click folds it again.
    app.mouse_click("Organising", role="button", within="Tips")
    wait_for(lambda: showing(app, "Tidy"), "the Organising tips")
    assert showing(app, "Tabs"), "opening one group leaves the other open"
    app.mouse_click("Organising", role="button", within="Tips")
    wait_for(lambda: not showing(app, "Tidy"), "Organising folded")

    # Next walks out of a group into the next one, which opens by itself
    # while the one left behind folds.
    app.action("win.tips", s("palette"))
    wait_for(lambda: tip(app) == "palette", "the last tip of the first group")
    app.mouse_click("Next tip", role="button", within="Tips")
    wait_for(lambda: tip(app) == "find", "the first tip of Finding Files")
    wait_for(lambda: showing(app, "Peek"), "Finding Files opened by itself")
    wait_for(lambda: not showing(app, "Tabs"), "Getting Around folded")

    # Folding the group of the tip on screen is allowed; moving on opens it.
    app.mouse_click("Finding Files", role="button", within="Tips")
    wait_for(lambda: not showing(app, "Peek"), "Finding Files folded")
    app.press("right")
    wait_for(lambda: tip(app) == "peek", "the next tip")
    wait_for(lambda: showing(app, "Peek"), "its group open again")
