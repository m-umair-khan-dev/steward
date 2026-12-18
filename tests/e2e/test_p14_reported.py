# SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Issues people reported on GitHub (P14-T29, P14-T30)."""

from gi.repository import GLib

from harness.wait import wait_for


def s(text):
    return GLib.Variant("s", text)


def test_E14_22_preview_contents_open(app, home):
    """Issue #34: a line in the preview's contents goes straight to it. A
    folder opens; a file is selected in its folder."""
    (home / "Reported" / "Inner").mkdir(parents=True)
    (home / "Reported" / "note.txt").write_text("hello\n")
    app.action("win.toggle-preview")
    app.open_folder(home.path)

    app.select("Reported")
    wait_for(lambda: "Inner" in app.state()["preview"]["children"], "the preview's contents")
    app.mouse_click("Inner", role="button", within="Preview")
    wait_for(lambda: app.folder()["path"] == str(home / "Reported" / "Inner"), "the subfolder to open")
    assert app.state()["navigation"]["can_go_back"]
    app.action("win.back")
    wait_for(lambda: app.folder()["path"] == str(home.path), "back to the home folder")

    app.select("Reported")
    wait_for(lambda: "note.txt" in app.state()["preview"]["children"], "the preview's contents")
    app.mouse_click("note.txt", role="button", within="Preview")
    wait_for(lambda: app.folder()["path"] == str(home / "Reported")
             and app.folder()["selection"] == ["note.txt"], "the file, selected in its folder")

