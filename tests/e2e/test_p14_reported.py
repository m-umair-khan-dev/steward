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


def test_E14_23_back_returns_to_tool_pages(app, home):
    """Issue #33: Back returns to a tool page left for a folder, and Forward
    goes the other way."""
    docs = str(home / "Documents")
    app.open_folder(home.path)
    page = lambda: app.state()["tools"]["page"]
    path = lambda: app.folder()["path"]

    app.action("win.tool-open", s("starred"))
    wait_for(lambda: page() == "starred", "the Starred page")
    app.action("win.go-to", s(docs))
    wait_for(lambda: path() == docs and page() == "", "Documents")

    app.action("win.back")
    wait_for(lambda: page() == "starred" and path() == str(home.path), "back to the Starred page")
    assert app.state()["navigation"]["can_go_forward"]
    app.action("win.back")
    wait_for(lambda: page() == "" and path() == str(home.path), "back to the home folder under it")

    app.action("win.forward")
    wait_for(lambda: page() == "starred", "forward to the Starred page")
    app.action("win.forward")
    wait_for(lambda: page() == "" and path() == docs, "forward to Documents")
    assert not app.state()["navigation"]["can_go_forward"]

    # Opening a page is a new step: what was ahead is dropped.
    app.action("win.back")
    wait_for(lambda: page() == "starred", "back to the Starred page")
    app.action("win.tool-open", s("recent"))
    wait_for(lambda: page() == "recent", "the Recent page")
    assert not app.state()["navigation"]["can_go_forward"]
