# SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Phase 11: the everyday basics other file managers have (P11-T35 to T41).

Tabs, Compress, Properties, New Document, Delete Permanently, and the
Recent and Starred pages, and Tips. Every change to files goes through the
operations engine; the checks read the real files.
"""

import stat
import time
import zipfile
from xml.sax.saxutils import quoteattr

from gi.repository import GLib

from harness.qt import reports_disabled
from harness.wait import wait_for


def s(value: str) -> GLib.Variant:
    return GLib.Variant("s", value)


def dialog(app):
    return (app.state()["active_window"]["dialog"] or {}).get("type")


def tabs(app):
    return app.state()["tabs"]


def listed(app):
    """The names on the Recent or Starred page."""
    return app.state()["tools"].get("files", [])


def tabs_on_screen(app):
    """The tabs the bar shows, as a screen reader finds them."""
    found = []

    def walk(node):
        if node["role"] == "page tab" and node["showing"]:
            found.append(node["name"])
        for child in node["children"]:
            walk(child)

    walk(app.a11y_tree())
    return found


def selected(app, folder, *names):
    app.select(*names)
    wait_for(lambda: sorted(app.folder()["selection"]) == sorted(names), f"{names} selected")


def test_E11_28_tabs_keep_their_folder_and_selection(app, home):
    first = home / "Documents" / "tab-one"
    first.mkdir()
    (first / "keep.txt").write_text("x")
    (first / "other.txt").write_text("y")
    app.open_folder(first)
    wait_for(lambda: "keep.txt" in app.folder()["items"], "the files listed")
    selected(app, first, "keep.txt")
    assert tabs(app) == [], "one tab: no tab bar"

    app.press("ctrl+t")
    wait_for(lambda: len(tabs(app)) == 2, "a second tab")
    assert [t["active"] for t in tabs(app)] == [False, True]
    # The first Ctrl+T shows both tabs, not an empty bar (P11-T43 fix).
    wait_for(lambda: len(tabs_on_screen(app)) == 2, "two tabs on the bar")
    assert app.folder()["path"] == str(first), "a new tab opens on this folder"
    app.open_folder(home / "Downloads")
    wait_for(lambda: tabs(app)[1]["title"] == "Downloads", "the tab follows its folder")
    assert "Tabs" in app.a11y_names(), "the tab bar shows"

    app.action("win.tab-select", s("0"))
    wait_for(lambda: app.folder()["path"] == str(first), "the first tab again")
    wait_for(lambda: app.folder()["selection"] == ["keep.txt"], "its selection back")

    app.press("ctrl+tab")
    wait_for(lambda: app.folder()["path"] == str(home / "Downloads"), "Ctrl+Tab to the next tab")
    app.press("ctrl+w")
    wait_for(lambda: tabs(app) == [], "one tab left: no tab bar")
    wait_for(lambda: app.folder()["path"] == str(first), "the tab left is on screen")


def test_E11_28b_open_a_folder_in_a_new_tab(app, home):
    app.open_folder(home.path)
    wait_for(lambda: "Documents" in app.folder()["items"], "home listed")
    selected(app, home.path, "Documents")
    app.action("win.open-in-new-tab", s(""))
    wait_for(lambda: len(tabs(app)) == 2, "a second tab")
    wait_for(lambda: app.folder()["path"] == str(home / "Documents"), "the folder in the new tab")
    app.action("win.tab-close", s("0"))
    wait_for(lambda: tabs(app) == [], "closing the other tab")
    assert app.folder()["path"] == str(home / "Documents")


def test_E11_28c_tabs_move_with_motion_on(app_factory, home):
    """P11-T43: with animations on, tabs keep their ids as they move, so
    the bar animates only what changed; the bar opens and shuts."""
    app = app_factory(extra_env={"STEWARD_MOTION": "1"})
    app.open_folder(home / "Documents")
    wait_for(lambda: app.folder()["path"] == str(home / "Documents"), "Documents")
    app.press("ctrl+t")
    wait_for(lambda: len(tabs(app)) == 2, "a second tab")
    first, second = [t["id"] for t in tabs(app)]
    assert first != second
    wait_for(lambda: "Tabs" in app.a11y_names(), "the tab bar")
    wait_for(lambda: tabs_on_screen(app) == ["Documents", "Documents"], "both tabs on the bar")
    app.press("ctrl+t")
    wait_for(lambda: len(tabs(app)) == 3, "a third tab")
    wait_for(lambda: len(tabs_on_screen(app)) == 3, "three tabs on the bar")
    ids = [t["id"] for t in tabs(app)]
    assert ids[:2] == [first, second] and ids[2] not in (first, second), "the new tab after this one"
    app.action("win.tab-select", s("0"))
    wait_for(lambda: tabs(app)[0]["active"], "the first tab")
    assert [t["id"] for t in tabs(app)] == ids, "switching keeps every tab's id"
    app.action("win.tab-close", s("1"))
    wait_for(lambda: [t["id"] for t in tabs(app)] == [ids[0], ids[2]], "the middle tab closed")
    app.press("ctrl+w")
    wait_for(lambda: tabs(app) == [], "one tab: no bar")
    wait_for(lambda: "Close tab Documents" not in app.a11y_names(), "the bar shut")
    assert app.folder()["path"] == str(home / "Documents")


def test_E11_29_compress_and_undo(app, home):
    folder = home / "Documents" / "pack"
    folder.mkdir()
    (folder / "a.txt").write_text("one")
    (folder / "b.txt").write_text("two")
    app.open_folder(folder)
    wait_for(lambda: "b.txt" in app.folder()["items"], "the files listed")
    selected(app, folder, "a.txt", "b.txt")
    app.action("win.compress-ask")
    wait_for(lambda: dialog(app) == "compress", "the Compress dialog")
    assert app.state()["dialog_data"]["formats"] == [".zip", ".tar.xz", ".7z"]
    app.action("win.compress", s("bundle.zip"))
    out = folder / "bundle.zip"
    wait_for(lambda: out.exists() and zipfile.is_zipfile(out), "the archive")
    assert sorted(zipfile.ZipFile(out).namelist()) == ["a.txt", "b.txt"]
    assert dialog(app) is None
    assert not [p for p in folder.iterdir() if "steward-compress" in p.name], "no staging left"
    wait_for(lambda: "Compressed into “bundle.zip”" in (app.state()["last_toast"] or ""), "the toast")
    app.action("win.undo")
    wait_for(lambda: not out.exists(), "Undo to remove the archive")
    trash = home / ".local" / "share" / "Trash" / "files"
    assert "bundle.zip" in [p.name for p in trash.iterdir()], "Undo trashes, never deletes"
    assert (folder / "a.txt").read_text() == "one", "the originals stay"


def test_E11_30_properties_change_permissions_with_undo(app, home):
    folder = home / "Documents"
    script = folder / "run.sh"
    script.write_text("#!/bin/sh\necho hi\n")
    script.chmod(0o644)
    app.open_folder(folder)
    wait_for(lambda: "run.sh" in app.folder()["items"], "the script listed")
    selected(app, folder, "run.sh")
    app.press("ctrl+i")
    wait_for(lambda: dialog(app) == "properties", "the Properties dialog")
    data = app.state()["dialog_data"]
    assert data["name"] == "run.sh" and data["mode"] == 0o644 and data["canChange"]
    assert data["owner"], "the owner is shown"

    # "Allow running as a program": what the tick box sends.
    app.action("win.set-mode", s("755"))
    wait_for(lambda: stat.S_IMODE(script.stat().st_mode) == 0o755, "the script runnable")
    wait_for(lambda: app.state()["dialog_data"]["mode"] == 0o755, "the dialog shows it")
    app.action("win.undo")
    wait_for(lambda: stat.S_IMODE(script.stat().st_mode) == 0o644, "Undo puts the mode back")
    app.action("win.redo")
    wait_for(lambda: stat.S_IMODE(script.stat().st_mode) == 0o755, "Redo makes it runnable again")


def test_E11_31_new_document_empty_and_from_a_template(app, home):
    folder = home / "Documents" / "drafts"
    folder.mkdir()
    (home / "Templates" / "Letter.txt").write_text("Dear …")
    app.open_folder(folder)
    wait_for(lambda: app.folder()["state"] != "loading", "the folder listed")
    templates = app.folder()["templates"]
    assert [t["label"] for t in templates] == ["Letter"]

    app.action("win.new-file", s(""))
    empty = folder / "untitled document"
    wait_for(empty.exists, "an empty document")
    assert empty.read_bytes() == b""
    wait_for(lambda: app.state()["ops"]["renaming"], "named for editing at once")
    app.press("escape")
    # Keys arrive a moment after direct actions: let Escape end this edit
    # before the next document starts its own.
    wait_for(lambda: not app.state()["ops"]["renaming"], "the edit ended")

    app.action("win.new-file", s(templates[0]["path"]))
    letter = folder / "Letter.txt"
    # The copy is made and then filled: wait for what it holds.
    wait_for(lambda: letter.exists() and letter.read_text() == "Dear …", "a copy of the template")
    # The name edit starts once the copy is listed: Escape before that ends nothing.
    wait_for(lambda: (app.state()["ops"]["renaming"] or "").endswith("/Letter.txt"), "the copy named for editing")
    app.press("escape")
    wait_for(lambda: not app.state()["ops"]["renaming"], "the edit ended")
    app.action("win.undo")
    wait_for(lambda: not letter.exists(), "Undo trashes the new document")
    assert (home / "Templates" / "Letter.txt").exists(), "the template stays"

    # Only files from the Templates folder can be copied this way.
    app.action("win.new-file", s(str(home / ".bashrc")))
    app.wait_idle()
    assert not (folder / ".bashrc").exists()


def test_E11_32_delete_permanently_asks_and_skips_the_trash(app, home):
    folder = home / "Documents"
    doomed = folder / "doomed.txt"
    doomed.write_text("bye")
    app.open_folder(folder)
    wait_for(lambda: "doomed.txt" in app.folder()["items"], "the file listed")
    selected(app, folder, "doomed.txt")
    app.press("shift+delete")
    wait_for(lambda: dialog(app) == "delete", "the question first")
    assert doomed.exists(), "nothing is deleted before Delete is pressed"
    app.action("win.delete-confirm")
    wait_for(lambda: not doomed.exists(), "deleted")
    trash = home / ".local" / "share" / "Trash" / "files"
    assert not trash.exists() or "doomed.txt" not in [p.name for p in trash.iterdir()], \
        "not in the Trash"
    wait_for(lambda: "Deleted for good" in (app.state()["last_toast"] or ""), "the toast")
    # The confirmation cannot be sent on its own.
    (folder / "safe.txt").write_text("stay")
    wait_for(lambda: "safe.txt" in app.folder()["items"], "the new file listed")
    selected(app, folder, "safe.txt")
    app.action("win.delete-confirm")
    app.wait_idle()
    assert (folder / "safe.txt").exists()


def test_E11_33_recent_and_starred(app, home):
    report = home / "Documents" / "report.txt"
    report.write_text("numbers")
    xbel = home / ".local" / "share" / "recently-used.xbel"
    xbel.parent.mkdir(parents=True, exist_ok=True)
    stamp = time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())
    xbel.write_text(
        '<?xml version="1.0" encoding="UTF-8"?>\n<xbel version="1.0">\n'
        f"  <bookmark href={quoteattr(report.as_uri())} added={quoteattr(stamp)} "
        f"modified={quoteattr(stamp)} visited={quoteattr(stamp)}/>\n"
        '  <bookmark href="file:///nowhere/gone.txt" added="2020-01-01T00:00:00Z" '
        'modified="2020-01-01T00:00:00Z" visited="2020-01-01T00:00:00Z"/>\n'
        "</xbel>\n")

    app.action("win.tool-open", s("recent"))
    wait_for(lambda: app.state()["tools"]["page"] == "recent", "the Recent page")
    # The page's own rows (the folder view under it has names too).
    wait_for(lambda: "report.txt" in listed(app), "the recent file listed")
    assert "gone.txt" not in listed(app), "files that are gone are left out"

    app.action("win.files-reveal", s(str(report)))
    wait_for(lambda: app.folder()["path"] == str(report.parent), "Show in folder")
    wait_for(lambda: app.folder()["selection"] == ["report.txt"], "with the file selected")

    app.press("ctrl+d")
    wait_for(lambda: app.folder()["selection_starred"], "starred")
    app.action("win.tool-open", s("starred"))
    wait_for(lambda: app.state()["tools"]["page"] == "starred", "the Starred page")
    wait_for(lambda: listed(app) == ["report.txt"], "the starred file listed")
    assert "report.txt" in app.a11y_names(), "its row is on screen"
    app.action("win.unstar", s(str(report)))
    wait_for(lambda: listed(app) == [], "unstarred")
    assert report.exists(), "unstarring leaves the file alone"


def tip(app):
    data = app.state()["dialog_data"]
    return data.get("current") if dialog(app) == "tips" else None


def goes_nowhere(app, button, stays):
    """`button` is off: it says so where Qt can (harness.qt), and pressing it,
    with the pointer or a screen reader, leaves Tips on `stays`."""
    if reports_disabled():
        assert not app.find_node(button, role="button", within="Tips")["enabled"], button
    app.mouse_click(button, role="button", within="Tips")
    app.a11y_click(button, role="button", within="Tips")
    app.wait_idle()
    assert tip(app) == stays, f"{button} moved to {tip(app)}"


def test_E11_34_tips_walk_through_and_try_it(app, home):
    app.open_folder(home / "Documents")
    # From the main menu, on the first tip.
    app.mouse_click("Main menu", role="button")
    app.mouse_click("Tips", role="menu item")
    wait_for(lambda: tip(app) == "tabs", "Tips on the first tip")
    ids = [t["id"] for t in app.state()["dialog_data"]["tips"]]
    # In their groups since P14-T45: getting around, finding, organising,
    # safety and space, and (P14-T73) making Steward fit you.
    assert ids == ["tabs", "dual-pane", "columns", "palette",
                   "find", "peek", "select", "plain-search",
                   "shelf", "tidy", "kinds", "tags", "starred", "archives",
                   "undo", "versions", "clean", "assistants",
                   "keyboard", "readable", "default-app"]
    goes_nowhere(app, "Previous tip", "tabs")  # nothing before the first
    # Opened from the menu: no "Don't show at start-up" box.
    assert not app.state()["dialog_data"]["atStart"]
    assert not app.find_node("Don’t show Tips at start-up", within="Tips")

    # Next, and the arrow keys, move along.
    app.mouse_click("Next tip", role="button", within="Tips")
    wait_for(lambda: tip(app) == "dual-pane", "the second tip")
    app.press("right")
    wait_for(lambda: tip(app) == "columns", "Right: the third tip")
    app.press("left")
    wait_for(lambda: tip(app) == "dual-pane", "Left: back to the second")

    # Each tip has its title, steps and shortcut on screen. Peek is in a
    # folded group: open it first.
    app.mouse_click("Finding Files", role="button", within="Tips")
    app.mouse_click("Peek", role="list item", within="Tips")
    wait_for(lambda: tip(app) == "peek", "the Peek tip from the list")
    names = app.a11y_names()
    assert "Look inside without opening" in names
    assert "1. Select a file." in names
    assert "Shortcut: Space" in names
    # Peek needs a file chosen first, so it has no Try It.
    assert not app.find_node("Open a New Tab", role="button", within="Tips")

    # Motion is off here (the desktop's reduced-motion setting, as in every
    # run without STEWARD_MOTION): the scene stands still, so there is
    # nothing to pause.
    assert not app.find_node("Pause the animation", role="button", within="Tips")

    # Try It closes Tips and does it.
    app.mouse_click("Organising", role="button", within="Tips")
    app.mouse_click("Starred and Recent", role="list item", within="Tips")
    wait_for(lambda: tip(app) == "starred", "the Starred tip")
    app.mouse_click("Show Starred", role="button", within="Tips")
    wait_for(lambda: dialog(app) is None, "Tips closed")
    wait_for(lambda: app.state()["tools"]["page"] == "starred", "the Starred page")

    app.action("win.tool-close")
    app.action("win.tips", s("tabs"))
    wait_for(lambda: tip(app) == "tabs", "Tips on the Tabs tip")
    app.mouse_click("Open a New Tab", role="button", within="Tips")
    wait_for(lambda: len(tabs(app)) == 2, "a new tab")
    assert dialog(app) is None

    # The power features have tips too (P11-T52): the last one in the list,
    # and Try It on the column view.
    app.action("win.tips", s(""))
    wait_for(lambda: dialog(app) == "tips", "Tips again")
    app.mouse_click("Organising", role="button", within="Tips")
    app.mouse_click("Colour Tags", role="list item", within="Tips")
    wait_for(lambda: tip(app) == "tags", "the Colour Tags tip")
    assert "Mark files with a colour" in app.a11y_names()
    # The default file manager's tip (P14-T73) comes last.
    app.mouse_click("Make It Yours", role="button", within="Tips")
    app.mouse_click("Default File Manager", role="list item", within="Tips")
    wait_for(lambda: tip(app) == "default-app", "the last tip")
    goes_nowhere(app, "Next tip", "default-app")  # nothing after the last
    app.action("win.tips", s("columns"))
    wait_for(lambda: tip(app) == "columns", "the Column View tip")
    app.mouse_click("Show Columns", role="button", within="Tips")
    wait_for(lambda: app.folder()["view_mode"] == "columns", "the column view")
    assert dialog(app) is None
    app.action("win.view-mode", s("grid"))
    wait_for(lambda: app.folder()["view_mode"] == "grid", "back to the grid")

    # An unknown tip opens the first one; Escape closes.
    app.action("win.tips", s("no-such-tip"))
    wait_for(lambda: tip(app) == "tabs", "the first tip")
    app.press("escape")
    wait_for(lambda: dialog(app) is None, "Escape closes Tips")


def test_E11_34b_the_tip_animation_can_be_paused(app_factory):
    app = app_factory(extra_env={"STEWARD_MOTION": "1"})
    app.action("win.tips", s("tidy"))
    wait_for(lambda: tip(app) == "tidy", "the Tidy tip")
    # Looked up inside the dialog, not by reading the whole window: while the
    # animation plays, a full read can take longer than a minute on CI.
    assert app.locate("Animation: Tidy a messy folder in one step", within="Tips")
    app.mouse_click("Pause the animation", role="button", within="Tips")
    wait_for(lambda: app.locate("Play the animation", role="button", within="Tips"), "paused")
    app.mouse_click("Play the animation", role="button", within="Tips")
    wait_for(lambda: app.locate("Pause the animation", role="button", within="Tips"), "playing again")


# Settings in a key file the test can write; the welcome and What's New
# already seen (last-version far ahead), so only Tips can show at start.
SEEN = "[io/github/m_umair_khan_dev/steward]\nwelcome-shown=true\nlast-version='999.0.0'\n"
STARTS = {"STEWARD_NO_WELCOME": "", "GSETTINGS_BACKEND": "keyfile"}


def quit_app(app):
    app.action("app.quit")
    app.wait_exit(10)


def test_E11_35_tips_open_at_start_from_the_third_open_until_turned_off(home, app_factory):
    keyfile = home / ".config" / "glib-2.0" / "settings" / "keyfile"
    keyfile.parent.mkdir(parents=True, exist_ok=True)
    keyfile.write_text(SEEN)
    for start in (1, 2):
        app = app_factory(extra_env=STARTS)
        app.wait_idle()
        assert dialog(app) is None, f"start {start}: straight to the window"
        quit_app(app)

    app = app_factory(extra_env=STARTS)
    wait_for(lambda: tip(app) == "tabs", "Tips by itself on the third open")
    data = app.state()["dialog_data"]
    assert data["atStart"] and data["showAtStart"]
    app.mouse_click("Next tip", role="button", within="Tips")
    wait_for(lambda: tip(app) == "dual-pane", "the next tip")
    assert app.state()["dialog_data"]["atStart"], "moving keeps the box"
    app.mouse_click("Don’t show Tips at start-up", within="Tips")
    wait_for(lambda: not app.state()["dialog_data"]["showAtStart"], "the box ticked")
    app.press("escape")
    wait_for(lambda: dialog(app) is None, "Tips closed")
    quit_app(app)

    app = app_factory(extra_env=STARTS)
    app.wait_idle()
    assert dialog(app) is None, "not again once turned off"
    # The menu still opens it, without the box.
    app.action("win.tips", s(""))
    wait_for(lambda: tip(app) == "tabs", "Tips from the menu")
    assert not app.state()["dialog_data"]["atStart"]


def test_E11_35b_the_welcome_points_to_tips(app_factory):
    app = app_factory(extra_env={"STEWARD_NO_WELCOME": ""})
    wait_for(lambda: dialog(app) == "welcome", "the welcome")
    app.action("win.welcome-step", s("next"))
    wait_for(lambda: app.state()["welcome"]["step"] == "tour", "the four keys")
    assert "More tips any time: Main menu › Tips." in app.a11y_names()
    app.mouse_click("Show Tips", role="button", within="Welcome to Steward")
    wait_for(lambda: tip(app) == "tabs", "Tips")
    assert app.state()["welcome"]["shown"], "the welcome counts as seen"
    assert not app.state()["dialog_data"]["atStart"]
