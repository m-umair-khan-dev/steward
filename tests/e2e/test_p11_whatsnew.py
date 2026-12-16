# SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Phase 11: every version's changes in Preferences (P11-T33).

What's New showed once after an update, with that version's notes only.
Preferences now has a What's New page listing every version, newest first,
from the same release-notes files (site/src/content/changelog), and the
dialog's All Versions button opens it.
"""

import re
from pathlib import Path

from harness.wait import wait_for

REPO = Path(__file__).resolve().parents[2]
CHANGELOG = REPO / "site" / "src" / "content" / "changelog"


def versions() -> list[str]:
    """Every release's version, newest first."""
    found = [p.stem for p in CHANGELOG.glob("*.md")]
    return sorted(found, key=lambda v: [int(n) for n in v.split(".")], reverse=True)


def current() -> str:
    text = (REPO / "Cargo.toml").read_text()
    return re.search(r'\[workspace\.package\]\nversion = "([^"]+)"', text).group(1)


def dialog(app):
    window = app.state()["active_window"]
    return window["dialog"]["type"] if window["dialog"] else None


def test_E11_22_preferences_lists_every_version(app):
    assert versions()[0] == current(), "this version's notes exist and are the newest"

    # The tab, clicked with the real pointer, fits in the dialog with the others.
    app.action("app.preferences")
    wait_for(lambda: dialog(app) == "preferences", "Preferences to open")
    card = app.find_node("Preferences", "dialog")["extents"]
    tab = wait_for(lambda: app.find_node("What’s New", "button", within="Preferences pages"),
                   "the What's New tab")
    x, _, w, _ = tab["extents"]
    assert card[0] <= x and x + w <= card[0] + card[2], "the tab is inside the dialog, not cut off"
    app.mouse_click("What’s New", role="button", within="Preferences pages")

    # This version first, and every version down to the first release.
    wait_for(lambda: app.find_node(f"Steward {current()}", "heading") is not None,
             "this version's notes on the page")
    names = app.a11y_names(showing_only=False)
    missing = [v for v in versions() if f"Steward {v}" not in names]
    assert not missing, f"versions missing from the page: {missing}"
    assert dialog(app) == "preferences", "the page opened inside Preferences"

    # win.whats-new (the dialog's All Versions button) opens the same page.
    app.mouse_click("Close", role="button", within="Preferences")
    wait_for(lambda: dialog(app) is None, "Preferences to close")
    app.action("win.whats-new")
    wait_for(lambda: dialog(app) == "preferences", "Preferences to open on What's New")
    wait_for(lambda: app.find_node(f"Steward {current()}", "heading") is not None,
             "the What's New page")
