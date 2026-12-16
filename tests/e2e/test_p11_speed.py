# SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Phase 11: opening a folder rebuilds only what changed (P11-T21).

Opening a folder from the sidebar took about 2 s on a real desktop: every
refresh built every part of the window, so the preferences, and with them
the sidebar and a new GIO volume monitor (about 0.5 s of D-Bus calls each),
were rebuilt several times per folder. Now only the parts that changed are
built, and one volume monitor lives as long as the app.
"""


def test_E11_19_opening_folders_rebuilds_neither_prefs_nor_sidebar(app, home):
    app.open_folder(home / "Documents")
    app.wait_idle()
    before = app.state()["builds"]

    for name in ("Downloads", "Pictures", "Documents"):
        app.open_folder(home / name)
    app.wait_idle()

    after = app.state()["builds"]
    assert after["prefs"] == before["prefs"], f"opening folders rebuilt the preferences: {before} -> {after}"
    assert after["sidebar"] == before["sidebar"], f"opening folders read the sidebar again: {before} -> {after}"

    # The preferences still update when something in them changes.
    app.action("win.show-hidden")
    app.wait_for(lambda: app.state()["builds"]["prefs"] > after["prefs"], "the preferences to be rebuilt")
