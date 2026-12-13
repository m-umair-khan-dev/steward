"""Phase 11: power features from the best file managers (P11-T44 on).

Select Matching and Invert Selection, columns sized to fit, the command
palette, pinned tabs and moving a tab to its own window, browsing inside
archives, colour tags, the column view, and administrator access.
"""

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
    assert not commands[("win.paste", "")]["enabled"], "nothing copied: Paste cannot run"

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
