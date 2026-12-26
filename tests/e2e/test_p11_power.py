# SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Phase 11: power features from the best file managers (P11-T44 on).

Select Matching and Invert Selection, columns sized to fit, the command
palette, pinned tabs and moving a tab to its own window, browsing inside
archives, colour tags, the column view, and administrator access.
"""

import zipfile

from gi.repository import GLib

from harness.wait import wait_for


def s(value: str) -> GLib.Variant:
    return GLib.Variant("s", value)


def dialog(app):
    return (app.state()["active_window"]["dialog"] or {}).get("type")


def make(folder, *names):
    folder.mkdir(parents=True, exist_ok=True)
    for name in names:
        (folder / name).write_text(name)
    return folder


def test_E11_36_select_matching_and_invert(app, home):
    folder = make(home / "Documents" / "pick", "beach.jpg", "Sunset.JPG", "logo.png",
                  "notes.txt", "Q3 report.pdf")
    app.open_folder(folder)
    wait_for(lambda: len(app.folder()["items"]) == 5, "the files listed")

    app.press("ctrl+shift+s")
    wait_for(lambda: dialog(app) == "select-matching", "Select Matching")
    app.type_text("*.jpg")
    app.press("return")
    wait_for(lambda: sorted(app.folder()["selection"]) == ["Sunset.JPG", "beach.jpg"],
             "the pictures, whatever the case")
    assert dialog(app) is None

    # Several patterns, and a word alone.
    app.action("win.select-matching", s("*.png, report"))
    wait_for(lambda: sorted(app.folder()["selection"]) == ["Q3 report.pdf", "logo.png"], "two patterns")

    # Nothing matches: the dialog stays and says so; the selection stays.
    app.action("win.select-matching-ask")
    wait_for(lambda: dialog(app) == "select-matching", "Select Matching again")
    assert app.state()["dialog_data"]["pattern"] == "*.png, report", "the last pattern offered"
    app.action("win.select-matching", s("*.zip"))
    wait_for(lambda: app.state()["dialog_data"]["error"] != "", "nothing matches")
    assert "Nothing here matches." in app.a11y_names()
    assert sorted(app.folder()["selection"]) == ["Q3 report.pdf", "logo.png"]
    app.press("escape")
    wait_for(lambda: dialog(app) is None, "closed")

    app.press("ctrl+shift+i")
    wait_for(lambda: sorted(app.folder()["selection"]) == ["Sunset.JPG", "beach.jpg", "notes.txt"],
             "the others")
    app.action("win.select-all")
    app.action("win.invert-selection")
    wait_for(lambda: app.folder()["selection"] == [], "nothing")


def header_x(app, name):
    node = wait_for(lambda: app.find_node(name, within="Folder contents"), f"the {name} heading")
    return node["extents"][0]


def test_E11_37_list_columns_fit_and_drag(app, home):
    long_name = "A very long file name that a fixed Name column would cut off in the middle.txt"
    folder = make(home / "Documents" / "columns", long_name, "a.txt", "b.txt")
    app.open_folder(folder)
    app.action("win.view-mode", s("list"))
    wait_for(lambda: app.folder()["view_mode"] == "list", "the list view")
    before = header_x(app, "Kind")

    # Size Columns to Fit: Name grows to the long name, so Kind moves right.
    app.action("win.list-fit")
    wait_for(lambda: header_x(app, "Kind") > before + 60, "Kind after the long name")
    app.action("win.list-fit")
    wait_for(lambda: abs(header_x(app, "Kind") - before) < 3, "back to the default")

    # Dragging the divider before Kind moves it, and is kept.
    x, y, w, h = wait_for(lambda: app.find_node("Resize the Name column"), "the divider")["extents"]
    app.drag_at(x + w / 2, y + h / 2, x + w / 2 - 120, y + h / 2)
    wait_for(lambda: header_x(app, "Kind") < before - 80, "Kind where the divider was dropped")
    dropped = header_x(app, "Kind")
    app.open_folder(home / "Documents")
    app.open_folder(folder)
    wait_for(lambda: abs(header_x(app, "Kind") - dropped) < 3, "the width kept")


def test_E11_38_command_palette(app, home):
    app.open_folder(home / "Downloads")
    app.press("ctrl+p")
    wait_for(lambda: dialog(app) == "palette", "the palette")
    commands = {(c["action"], c["param"]): c for c in app.state()["dialog_data"]["commands"]}
    # Shortcut entries come with their keys; commands without one are there too.
    assert commands[("win.tidy", "")]["keys"] == ["Ctrl+Shift+O"]
    assert commands[("win.tips", "")]["keys"] == []
    assert ("win.tool-open", "starred") in commands
    assert not commands[("win.forward", "")]["enabled"], "nowhere to go forward to: Forward cannot run"

    # Typing narrows the list; Enter runs the first match.
    app.type_text("tidy this")
    wait_for(lambda: app.find_node("Tidy this folder", role="list item", within="Commands"), "the match")
    app.press("return")
    wait_for(lambda: dialog(app) == "tidy", "Tidy, run from the palette")
    app.action("win.tidy-cancel")
    wait_for(lambda: dialog(app) is None, "Tidy closed")

    # A command without a shortcut, picked with the arrow keys.
    app.press("ctrl+p")
    wait_for(lambda: dialog(app) == "palette", "the palette again")
    titles = [c["title"] for c in app.state()["dialog_data"]["commands"] if "files" in c["title"].lower()]
    app.type_text("files")
    wait_for(lambda: app.find_node("Starred files", role="list item", within="Commands"), "the matches")
    for _ in range(titles.index("Starred files")):
        app.press("down")
    app.press("return")
    wait_for(lambda: app.state()["tools"]["page"] == "starred", "the Starred page")

    # Nothing matches: it says so.
    app.press("ctrl+p")
    wait_for(lambda: dialog(app) == "palette", "the palette once more")
    app.type_text("zzzz")
    wait_for(lambda: "No command matches." in app.a11y_names(), "no match")
    app.press("escape")
    wait_for(lambda: dialog(app) is None, "closed")


def tabs(app):
    return app.state()["tabs"]


def quit_app(app):
    app.action("app.quit")
    app.wait_exit(10)


def test_E11_39_pinned_tabs_stay_and_come_back(app_factory, home):
    app = app_factory()
    app.open_folder(home / "Documents")
    app.press("ctrl+t")
    wait_for(lambda: len(tabs(app)) == 2, "a second tab")
    app.open_folder(home / "Downloads")

    # Pin the first tab: it stays first, and Ctrl+W, a middle click or the
    # menu cannot close it.
    app.action("win.tab-pin", s("1"))
    wait_for(lambda: tabs(app)[0]["pinned"] and tabs(app)[0]["title"] == "Downloads", "Downloads pinned, first")
    assert tabs(app)[0]["active"], "the tab on screen stays on screen"
    app.press("ctrl+w")
    wait_for(lambda: "Unpin the tab to close it" in app.a11y_names(), "the reason")
    assert len(tabs(app)) == 2
    app.action("win.tab-close", s("0"))
    app.wait_idle()
    assert len(tabs(app)) == 2

    # The pinned tab comes back at the next start, before the folder Steward
    # opens on.
    quit_app(app)
    again = app_factory()
    wait_for(lambda: len(tabs(again)) == 2, "two tabs after a restart")
    assert tabs(again)[0]["pinned"] and tabs(again)[0]["path"] == str(home / "Downloads")
    assert tabs(again)[1]["active"] and not tabs(again)[1]["pinned"]

    # Unpinned, it closes as any tab does, and is not kept.
    again.action("win.tab-pin", s("0"))
    wait_for(lambda: not tabs(again)[0]["pinned"], "unpinned")
    again.action("win.tab-close", s("0"))
    wait_for(lambda: tabs(again) == [], "closed")
    quit_app(again)
    third = app_factory()
    third.wait_idle()
    assert tabs(third) == []


def test_E11_39c_a_pinned_tab_comes_back_where_it_was_left(app_factory, home):
    """Found by the tabs model (E14-02): pin a tab, open another folder in
    it, restart. It came back at the folder it was pinned on."""
    app = app_factory()
    app.open_folder(home / "Documents")
    app.press("ctrl+t")
    wait_for(lambda: len(tabs(app)) == 2, "a second tab")
    app.action("win.tab-select", s("0"))
    wait_for(lambda: tabs(app)[0]["active"], "the first tab on screen")
    app.action("win.tab-pin", s("0"))
    wait_for(lambda: tabs(app)[0]["pinned"], "the first tab pinned")
    app.open_folder(home / "Pictures")
    wait_for(lambda: tabs(app)[0]["path"] == str(home / "Pictures"), "the pinned tab on Pictures")

    quit_app(app)
    again = app_factory()
    wait_for(lambda: tabs(again) and tabs(again)[0]["pinned"], "the pinned tab after a restart")
    assert tabs(again)[0]["path"] == str(home / "Pictures"), "it comes back where it was left"


def windows(path):
    """Second Steward windows open on `path` (their command lines)."""
    from pathlib import Path
    found = []
    for proc in Path("/proc").iterdir():
        try:
            argv = (proc / "cmdline").read_bytes().split(b"\0")
        except OSError:
            continue
        if b"--separate-window" in argv and any(str(path).encode() in a for a in argv):
            found.append(int(proc.name))
    return found


def test_E11_39b_move_a_tab_to_a_new_window(app, home):
    import os
    import signal
    target = home / "Documents"
    app.open_folder(home / "Downloads")
    app.press("ctrl+t")
    wait_for(lambda: len(tabs(app)) == 2, "a second tab")
    app.open_folder(target)
    try:
        app.action("win.tab-new-window", s("1"))
        wait_for(lambda: tabs(app) == [], "the tab gone from this window")
        assert app.folder()["path"] == str(home / "Downloads")
        pids = wait_for(lambda: windows(target), "a second Steward on Documents", timeout=10)
        assert len(pids) == 1
    finally:
        for pid in windows(target):
            os.kill(pid, signal.SIGTERM)


def archive_page(app):
    return app.state()["tools"].get("archive") or {}


def test_E11_40_look_inside_an_archive(app_factory, home):
    """P11-T48: an archive opens like a folder; a file inside opens as a
    copy in the cache with its usual app; Extract All unpacks it beside."""
    calls = home / "handler-calls.txt"
    apps = home / ".local" / "share" / "applications"
    apps.mkdir(parents=True, exist_ok=True)
    (apps / "steward-test-handler.desktop").write_text(
        "[Desktop Entry]\nType=Application\nName=Test Handler\nNoDisplay=true\n"
        "MimeType=text/plain;\n"
        f"Exec=/bin/sh -c 'printf \"%%s\\\\n\" \"$@\" >> {calls}' sh %U\n")
    (home / ".config" / "mimeapps.list").write_text(
        "[Default Applications]\ntext/plain=steward-test-handler.desktop\n")
    folder = home / "Documents" / "inside"
    folder.mkdir()
    with zipfile.ZipFile(folder / "kit.zip", "w") as archive:
        # No folder entries, as many ZIPs: "docs" is only implied.
        archive.writestr("docs/a note.txt", "inside")
        archive.writestr("readme.txt", "top")
    app = app_factory()
    app.open_folder(folder)
    wait_for(lambda: "kit.zip" in app.folder()["items"], "the archive listed")
    app.select("kit.zip")
    wait_for(lambda: app.folder()["selection"] == ["kit.zip"], "the archive selected")
    # The real right-click menu.
    app.mouse_click("kit.zip", role="list item", button="right")
    app.mouse_click("Look Inside", role="menu item")
    wait_for(lambda: app.state()["tools"]["page"] == "archive", "the archive page")
    wait_for(lambda: [i["name"] for i in archive_page(app).get("items", [])] == ["docs", "readme.txt"],
             "its top level, folders first")
    assert [c["name"] for c in archive_page(app)["crumbs"]] == ["kit.zip"]

    app.action("win.archive-open-entry", s("docs"))
    wait_for(lambda: archive_page(app)["inner"] == "docs", "into the folder")
    assert [c["name"] for c in archive_page(app)["crumbs"]] == ["kit.zip", "docs"]
    assert [i["name"] for i in archive_page(app)["items"]] == ["a note.txt"]
    assert "Inside the archive" in app.a11y_names()

    app.action("win.archive-open-entry", s("docs/a note.txt"))
    wait_for(lambda: calls.exists() and "a note.txt" in calls.read_text(), "the file opened")
    opened = calls.read_text()
    assert "/steward/archives/" in opened, "a copy in the cache, not the archive's folder"
    assert sorted(p.name for p in folder.iterdir()) == ["kit.zip"], "nothing unpacked beside it"

    app.action("win.archive-go", s(""))
    wait_for(lambda: archive_page(app)["inner"] == "", "back to the top")
    app.action("win.archive-extract-all")
    wait_for(lambda: (folder / "kit" / "docs" / "a note.txt").exists(), "Extract All")
    assert (folder / "kit" / "readme.txt").read_text() == "top"
    app.action("win.back")
    wait_for(lambda: app.state()["tools"]["page"] == "", "Back to the folder")


def folder_tags(app):
    return app.folder().get("tags") or {}


def blue_dot_on(app, name, tmp_path) -> bool:
    """Whether the card's top left corner, where its dots go, shows the
    blue tag's colour (Theme.qml: #3b82f6)."""
    from PIL import Image
    x, y, w, h = app.find_node(name, role="list item")["extents"]
    shot = Image.open(app.screenshot(tmp_path / "card.png")).convert("RGB")
    for dx in range(0, min(48, w)):
        for dy in range(0, min(48, h)):
            r, g, b = shot.getpixel((x + dx, y + dy))
            if abs(r - 0x3B) < 30 and abs(g - 0x82) < 30 and abs(b - 0xF6) < 30:
                return True
    return False


def test_E11_41_colour_tags(app, home, tmp_path):
    """P11-T49: colour dots in the item menu tag and untag; the dots show
    on the item; the sidebar's dot opens everything with that colour; a
    rename keeps the tags; nothing is written to the files."""
    folder = make(home / "Documents" / "tags", "plan.txt", "photo.jpg")
    before = (folder / "plan.txt").stat().st_mtime_ns
    app.open_folder(folder)
    wait_for(lambda: len(app.folder()["items"]) == 2, "the files listed")
    app.select("plan.txt")
    wait_for(lambda: app.folder()["selection"] == ["plan.txt"], "plan.txt selected")

    # The real right-click menu: the blue dot.
    app.mouse_click("plan.txt", role="list item", button="right")
    app.mouse_click("Tag: Blue", role="menu item")
    wait_for(lambda: folder_tags(app) == {"plan.txt": ["blue"]}, "a blue dot on plan.txt")
    # And on screen, at once: the card is drawn again with its dot (the
    # cards once kept the old picture until the folder was opened again).
    wait_for(lambda: blue_dot_on(app, "plan.txt", tmp_path), "the blue dot drawn on the card")
    app.action("win.tag", s("red"))
    wait_for(lambda: folder_tags(app).get("plan.txt") == ["red", "blue"], "red too, in colour order")
    assert app.folder()["selection_tags"] == ["red", "blue"]
    assert (folder / "plan.txt").stat().st_mtime_ns == before, "tags do not touch the file"

    # A dot already on the item takes the colour off.
    app.action("win.tag", s("red"))
    wait_for(lambda: folder_tags(app).get("plan.txt") == ["blue"], "red taken off")

    # The sidebar: every colour, with how many items carry it.
    counts = {t["id"]: t["count"] for t in app.state()["tags"]}
    assert counts["blue"] == 1 and counts["red"] == 0
    assert "Tag: Blue" in app.a11y_names()
    app.a11y_click("Tag: Blue", role="button", within="Colour tags")
    wait_for(lambda: app.state()["tools"]["page"] == "tagged", "the Blue page")
    wait_for(lambda: app.state()["tools"].get("files") == ["plan.txt"], "plan.txt on it")
    app.action("win.back")
    wait_for(lambda: app.state()["tools"]["page"] == "", "back to the folder")

    # A rename keeps the tag.
    app.select("plan.txt")
    app.press("f2")
    wait_for(lambda: app.state()["ops"]["renaming"], "the rename editor")
    app.type_text("roadmap")
    app.press("return")
    wait_for(lambda: (folder / "roadmap.txt").exists(), "renamed")
    wait_for(lambda: folder_tags(app) == {"roadmap.txt": ["blue"]}, "the tag kept")

    app.select("roadmap.txt")
    wait_for(lambda: app.folder()["selection"] == ["roadmap.txt"], "roadmap.txt selected")
    app.action("win.tag-clear")
    wait_for(lambda: folder_tags(app) == {}, "Remove Tags")


def columns(app):
    return app.folder().get("columns") or {}


def titles(app):
    return [c["title"] for c in columns(app).get("before", [])]


def test_E11_42_column_view(app, home):
    """P11-T50: the folders above as columns, this folder to work in, the
    selected folder's contents after it; Left and Right walk the columns;
    a click in another column selects there; the view stays on."""
    proj = home / "Documents" / "proj"
    make(proj / "src", "a.rs", "b.rs")
    make(proj / "docs", "guide.md")
    (proj / "readme.md").write_text("hi")
    make(home / "Documents" / "other", "x.txt")
    # A folder of its own shown as a list: the column view still keeps it.
    app.open_folder(proj / "docs")
    app.action("win.view-mode", s("list"))
    wait_for(lambda: app.folder()["view_mode"] == "list", "docs as a list")

    app.open_folder(proj)
    app.press("ctrl+3")
    wait_for(lambda: app.folder()["view_mode"] == "columns", "the column view")
    wait_for(lambda: titles(app) == ["Home", "Documents"], "Home and Documents to the left")
    docs_column = columns(app)["before"][1]
    assert [i["name"] for i in docs_column["items"] if i["on"]] == ["proj"], "the way down marked"
    assert columns(app)["peek"] is None

    app.select("src")
    wait_for(lambda: (columns(app).get("peek") or {}).get("title") == "src", "src's column")
    assert [i["name"] for i in columns(app)["peek"]["items"]] == ["a.rs", "b.rs"]

    app.press("right")
    wait_for(lambda: app.folder()["path"] == str(proj / "src"), "Right goes into src")
    wait_for(lambda: titles(app) == ["Home", "Documents", "proj"], "proj joins the left")
    app.press("left")
    wait_for(lambda: app.folder()["path"] == str(proj), "Left goes back up")
    wait_for(lambda: app.folder()["selection"] == ["src"], "with src selected")

    # A click in a column to the left: that item, selected in its folder.
    app.action("win.column-pick", s(str(home / "Documents" / "other")))
    wait_for(lambda: app.folder()["path"] == str(home / "Documents"), "Documents is the working column")
    wait_for(lambda: app.folder()["selection"] == ["other"], "other selected")
    wait_for(lambda: [i["name"] for i in (columns(app).get("peek") or {}).get("items", [])] == ["x.txt"],
             "its contents after it")

    # The real pointer in the working column.
    app.mouse_click("proj", role="list item")
    wait_for(lambda: app.folder()["selection"] == ["proj"], "proj selected by a click")
    wait_for(lambda: (columns(app).get("peek") or {}).get("title") == "proj", "proj's column")

    app.action("win.column-pick", s(str(proj / "docs" / "guide.md")))
    wait_for(lambda: app.folder()["path"] == str(proj / "docs"), "down two columns")
    wait_for(lambda: app.folder()["selection"] == ["guide.md"], "guide.md selected")
    assert app.folder()["view_mode"] == "columns", "the column view stays on"

    app.press("ctrl+1")
    wait_for(lambda: app.folder()["view_mode"] == "grid", "back to the grid")
    assert app.folder()["columns"] is None


def test_E11_43_open_as_administrator(app_factory, home):
    """P11-T51: a file opens in its usual app as admin:// (the app then
    reads and saves it with administrator rights); a folder opens at
    admin:// under a warning bar, and Leave goes back to it as yourself.
    The admin backend and its password prompt need a real desktop (HUMAN);
    the test image has neither, so the folder is opened without mounting."""
    calls = home / "handler-calls.txt"
    apps = home / ".local" / "share" / "applications"
    apps.mkdir(parents=True, exist_ok=True)
    (apps / "steward-test-handler.desktop").write_text(
        "[Desktop Entry]\nType=Application\nName=Test Handler\nNoDisplay=true\n"
        "MimeType=text/plain;\n"
        f"Exec=/bin/sh -c 'printf \"%%s\\\\n\" \"$@\" >> {calls}' sh %U\n")
    (home / ".config" / "mimeapps.list").write_text(
        "[Default Applications]\ntext/plain=steward-test-handler.desktop\n")
    folder = make(home / "Documents" / "system", "hosts.txt")
    app = app_factory(extra_env={"STEWARD_ADMIN_NO_MOUNT": "1"})
    app.open_folder(folder)
    wait_for(lambda: "hosts.txt" in app.folder()["items"], "the file listed")
    app.select("hosts.txt")
    wait_for(lambda: app.folder()["selection"] == ["hosts.txt"], "hosts.txt selected")

    # The real right-click menu.
    app.mouse_click("hosts.txt", role="list item", button="right")
    app.mouse_click("Open as Administrator", role="menu item")
    wanted = "admin://" + str(folder / "hosts.txt")
    wait_for(lambda: calls.exists() and wanted in calls.read_text(), "the app given the admin:// file")

    app.action("win.admin-open", s(str(folder)))
    wait_for(lambda: app.folder()["uri"] == "admin://" + str(folder), "the folder at admin://")
    assert app.folder()["admin"]
    wait_for(lambda: "Administrator mode" in app.a11y_names(), "the warning bar")
    app.a11y_click("Leave", role="button", within="Administrator mode")
    wait_for(lambda: app.folder()["path"] == str(folder) and not app.folder()["admin"],
             "back as yourself")


def sidebar(app):
    return app.state()["sidebar"]


def test_E11_44_turn_off_features(app, home):
    """P11-T53: Preferences › General › Features turns sidebar features
    off and on. Off, a feature leaves the sidebar (colour tags also leave
    the files and the item menu); Restore Sidebar brings everything back;
    nothing the feature knew is deleted."""
    folder = make(home / "Documents" / "features", "plan.txt")
    app.open_folder(folder)
    app.select("plan.txt")
    wait_for(lambda: app.folder()["selection"] == ["plan.txt"], "plan.txt selected")
    app.action("win.tag", s("green"))
    wait_for(lambda: folder_tags(app) == {"plan.txt": ["green"]}, "a green dot")
    assert {"clean", "installed", "agents"} <= set(sidebar(app)["tools"])
    assert all(sidebar(app)["features"].values()), "every feature starts on"

    # The real switch in Preferences.
    app.action("app.preferences")
    wait_for(lambda: app.state()["dialog"] == "preferences", "Preferences")
    # The Features switches are below the fold: scroll down to them.
    for _ in range(30):
        if app.find_node("Feature: Free Up Space"):
            break
        # The page list stays put on the left; the page beside it scrolls.
        x, y, w, h = app.find_node("General", role="button", within="Preferences pages")["extents"]
        app.scroll_at(x + w + 150, y + 200, 3)
    wait_for(lambda: app.find_node("Feature: Free Up Space") is not None, "the Features switches")
    app.a11y_click("Feature: Free Up Space")
    wait_for(lambda: "clean" not in sidebar(app)["tools"], "Free Up Space off")
    assert sidebar(app)["features"]["clean"] is False
    assert "feature:clean" in sidebar(app)["hidden"]
    assert app.state()["dialog"] == "preferences", "Preferences stays open"
    app.press("escape")
    wait_for(lambda: not app.state()["dialog"], "Preferences closed")
    assert app.find_node("Free Up Space", within="Sidebar") is None

    # AI Agents and colour tags, through the action the switch uses.
    app.action("win.sidebar-hide", s("feature:agents"))
    wait_for(lambda: "agents" not in sidebar(app)["tools"], "AI Agents off")
    assert app.find_node("AI Agents", within="Sidebar") is None
    app.action("win.sidebar-hide", s("feature:tags"))
    wait_for(lambda: folder_tags(app) == {}, "no tag dots on the files")
    wait_for(lambda: "Colour tags" not in app.a11y_names(), "the sidebar's tags gone")
    app.mouse_click("plan.txt", role="list item", button="right")
    wait_for(lambda: app.find_node("Open", role="menu item") is not None, "the item menu")
    assert app.find_node("Tag: Green", role="menu item") is None, "no tag dots in the menu"
    app.press("escape")

    # One back on, then Restore Sidebar for the rest; the tag was kept.
    app.action("win.sidebar-show", s("feature:tags"))
    wait_for(lambda: folder_tags(app) == {"plan.txt": ["green"]}, "the green dot back")
    app.action("win.sidebar-reset")
    wait_for(lambda: {"clean", "installed", "agents"} <= set(sidebar(app)["tools"]), "the tools back")
    assert all(sidebar(app)["features"].values())
    assert "Installed" in app.a11y_names()
