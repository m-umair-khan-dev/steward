# SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Phase 11: the window's state through every kind of move (P11-T34).

What belongs to a folder (its view, sort and grouping) goes with the folder;
what belongs to one visit (a filter, a pending rename) ends with the visit;
what belongs to the window (the preview pane, hidden files) stays. Back,
Forward and Up return to where you were, and the grouping animation plays
only when you switch to By kind, not every time a grouped folder opens.
"""

from gi.repository import GLib

from harness.wait import wait_for


def s(text: str) -> GLib.Variant:
    return GLib.Variant("s", text)


def at(app, path) -> dict:
    """Waits until `path` is open and listed."""
    path = str(path)
    return wait_for(lambda: app.folder() if app.folder()["path"] == path
                    and app.folder()["state"] != "loading" else None, f"{path} to be listed", 15)


def selected(app, path, names: list[str]) -> None:
    at(app, path)
    wait_for(lambda: sorted(app.folder()["selection"]) == sorted(names),
             f"{names} selected in {path}")


def by_kind(app) -> bool:
    return any(h.startswith("By kind") for h in app.folder()["grid_headers"])


def sidebar_key(app, label: str) -> str:
    return next(e["key"] for e in app.state()["sidebar"]["entries"] if e["label"] == label)


def test_E11_23_only_switching_to_kind_animates(session, home, app_factory):
    app = app_factory(extra_env={"STEWARD_MOTION": "1"})
    assert app.state()["motion"]
    app.open_folder(home / "Downloads")
    app.wait_idle()
    app.action("win.group-by", s("kind"))
    wait_for(lambda: by_kind(app) and app.state()["flying"] == 0, "Downloads grouped by kind", 10)
    flights = app.state()["flights"]
    assert flights > 0, "switching to By kind in place animates"

    # Opening the grouped folder again, in every way, shows it at once.
    app.open_folder(home / "Documents")
    app.open_folder(home / "Downloads")
    wait_for(lambda: by_kind(app), "Downloads by kind")
    app.action("win.back")
    at(app, home / "Documents")
    app.action("win.forward")
    at(app, home / "Downloads")
    wait_for(lambda: by_kind(app), "Downloads by kind")
    app.wait_idle()
    assert app.state()["flights"] == flights, "opening a folder grouped by kind animated it"

    # Switching in place still does.
    app.action("win.group-by", s("none"))
    wait_for(lambda: not by_kind(app), "Downloads ungrouped")
    app.action("win.group-by", s("kind"))
    wait_for(lambda: app.state()["flights"] > flights, "the switch to By kind to animate", 5)


def test_E11_24_back_forward_and_up_return_to_where_you_were(app, home):
    app.open_folder(home.path)
    app.select("Documents")
    app.action("win.open-selected")
    at(app, home / "Documents")
    assert app.folder()["selection"] == [], "a folder opened afresh starts with nothing selected"
    app.select("Invoices")
    app.action("win.open-selected")
    at(app, home / "Documents" / "Invoices")

    app.action("win.back")
    selected(app, home / "Documents", ["Invoices"])
    app.action("win.back")
    selected(app, home.path, ["Documents"])
    app.action("win.forward")
    selected(app, home / "Documents", ["Invoices"])
    app.action("win.up")
    selected(app, home.path, ["Documents"])

    # Items gone meanwhile are skipped; the rest is selected again.
    (home / "keep.txt").write_text("keep")
    (home / "gone.txt").write_text("gone")
    wait_for(lambda: {"keep.txt", "gone.txt"} <= set(app.folder()["items"]), "the new files")
    app.select("keep.txt", "gone.txt")
    app.open_folder(home / "Pictures")
    (home / "gone.txt").unlink()
    app.action("win.back")
    selected(app, home.path, ["keep.txt"])

    # The item Back returns to is brought on screen, however far down.
    many = home / "many"
    (many / "sub").mkdir(parents=True)
    for n in range(400):
        (many / f"file-{n:03d}.txt").touch()
    app.open_folder(many)
    app.select("file-390.txt")
    app.open_folder(many / "sub")
    app.action("win.back")
    selected(app, many, ["file-390.txt"])
    wait_for(lambda: any(c["name"] == "file-390.txt" for c in app.folder()["cards"]),
             "file-390.txt on screen")


def test_E11_25_what_belongs_to_a_folder_a_visit_and_the_window(app, home):
    # The folder's own: view, sort and grouping.
    app.open_folder(home / "Downloads")
    app.action("win.group-by", s("kind"))
    app.action("win.sort-by", s("size"))
    app.open_folder(home / "Documents")
    app.action("win.view-mode", s("list"))
    wait_for(lambda: app.folder()["view_mode"] == "list", "Documents as a list")
    app.open_folder(home / "Downloads")
    folder = app.folder()
    assert (folder["group_by"], folder["sort"]) == ("kind", "size"), folder
    app.action("win.back")
    assert at(app, home / "Documents")["view_mode"] == "list"
    app.action("win.forward")
    folder = at(app, home / "Downloads")
    assert (folder["group_by"], folder["sort"]) == ("kind", "size"), folder

    # The visit's own: the filters end when you leave.
    app.action("win.filter-kind", s("images"))
    wait_for(lambda: app.folder()["filter_kind"] == "images", "the Images filter")
    app.open_folder(home / "Documents")
    app.action("win.back")
    folder = at(app, home / "Downloads")
    assert folder["filter_kind"] == "all" and folder["name_filter"] == "", folder

    # The window's own: the preview pane and hidden files stay as set.
    app.action("win.toggle-preview")
    app.action("win.show-hidden")
    wait_for(lambda: app.state()["preview"]["visible"], "the preview pane")
    for name in ("Documents", "Pictures"):
        app.open_folder(home / name)
        assert app.state()["preview"]["visible"], f"the preview pane closed in {name}"
        assert app.state()["folder"]["show_hidden"], f"hidden files hid again in {name}"
    app.open_folder(home.path)
    assert ".config" in app.folder()["items"]


def test_E11_26_every_way_of_moving_updates_the_whole_window(app, home):
    def matches(path, label: str | None):
        folder = at(app, path)
        state = app.state()
        wait_for(lambda: app.state()["path_bar"]["segments"][-1] == path.name,
                 f"the path bar to end at {path.name}")
        assert folder["title"] == (label or path.name), folder["title"]
        key = sidebar_key(app, label) if label else None
        assert state["sidebar"]["selected"] == key, (state["sidebar"]["selected"], key)
        return state

    app.mouse_click("Documents", role="button", within="Sidebar")
    matches(home / "Documents", "Documents")
    app.open_folder(home / "Documents" / "Invoices")
    state = matches(home / "Documents" / "Invoices", None)
    assert state["navigation"] == {"can_go_back": True, "can_go_forward": False, "can_go_up": True}
    app.action("win.back")
    state = matches(home / "Documents", "Documents")
    assert state["navigation"]["can_go_forward"]
    app.action("win.up")
    matches(home.path, "Home")
    app.press("ctrl+l")
    wait_for(lambda: app.state()["path_bar"]["editing"], "the path field")
    app.type_text("~/Pictures")
    app.press("return")
    state = matches(home / "Pictures", "Pictures")
    assert not state["navigation"]["can_go_forward"], "a new place clears Forward"
    assert not state["path_bar"]["editing"]


def test_E11_27_pages_and_dialogs_leave_the_folder_as_it_was(app, home):
    app.open_folder(home / "Downloads")
    app.select("Statement-0923.pdf")
    selected(app, home / "Downloads", ["Statement-0923.pdf"])

    # A tool page covers the folder; Back uncovers it unchanged.
    app.action("win.tool-open", s("about"))
    wait_for(lambda: app.state()["tools"]["page"] == "about", "About This Computer")
    app.action("win.back")
    wait_for(lambda: app.state()["tools"]["page"] == "", "the folder again")
    selected(app, home / "Downloads", ["Statement-0923.pdf"])

    # Preferences opens and closes over it, unchanged.
    app.action("app.preferences")
    wait_for(lambda: (app.state()["active_window"]["dialog"] or {}).get("type") == "preferences",
             "Preferences")
    app.mouse_click("Close", role="button", within="Preferences")
    wait_for(lambda: app.state()["active_window"]["dialog"] is None, "Preferences to close")
    selected(app, home / "Downloads", ["Statement-0923.pdf"])
    assert app.folder()["filter_kind"] == "all", "the click on Close reached a chip behind the dialog"
    # The keyboard is back in the folder: Home moves the selection to the
    # first item (a folder; folders come first).
    app.wait_idle()
    app.press("home")
    wait_for(lambda: len(app.folder()["selection"]) == 1
             and app.folder()["selection"] != ["Statement-0923.pdf"], "Home to move the selection")

    # Going to a folder from a tool page closes the page.
    app.action("win.tool-open", s("about"))
    wait_for(lambda: app.state()["tools"]["page"] == "about", "About This Computer")
    app.open_folder(home / "Documents")
    assert app.state()["tools"]["page"] == ""

    # What waits to be selected or renamed stays with its folder: New
    # Folder, then away at once and back, starts no rename later.
    app.action("win.new-folder")
    app.open_folder(home / "Pictures")
    app.wait_idle()
    assert not app.state()["ops"]["renaming"], "the new folder's rename followed to Pictures"
    app.action("win.back")
    at(app, home / "Documents")
    wait_for(lambda: "untitled folder" in app.folder()["items"], "the new folder")
    app.wait_idle()
    assert not app.state()["ops"]["renaming"], "a rename from an earlier visit started"
