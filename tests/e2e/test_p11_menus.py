# SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Phase 11: right-click menus laid out like Windows 11's, with the real pointer.

The item menu has a row of large buttons on top (Cut, Copy, Rename, Share in
OneDrive folders, Move to Trash), then the rest with icons and shortcuts;
what does not apply to the selection is left out, and less common commands
open in submenus. The background menu groups View and Sort By as submenus.
"""

import pytest
from gi.repository import GLib

from harness.wait import WaitTimeout, wait_for
from test_p14_coverage import LANGUAGES, translations


def _menu_names(app):
    """Every showing item of the open menus: name -> enabled."""
    out = {}
    stack = [app.a11y_tree()]
    while stack:
        node = stack.pop()
        if node["showing"] and node["role"] == "menu item":
            out[node["name"]] = node["enabled"]
        stack.extend(node["children"])
    return out


ARCHIVES = (".zip", ".7z", ".rar", ".tar", ".gz", ".xz", ".bz2", ".zst", ".iso", ".deb")


def _first_file_on_screen(app):
    """A plain file (not an archive) whose card is on screen."""
    tree = app.a11y_tree()
    return next(n for n in app.folder()["items"]
                if "." in n and not n.lower().endswith(ARCHIVES) and app.find_node(n, role="list item", tree=tree))


def _right_click(app, name):
    app.mouse_click(name, role="list item", button="right")
    wait_for(lambda: app.find_node_role(("menu", "popup menu")), "the menu")


def test_E11_14_the_item_menu_adapts_to_the_selection(app):
    app.open_folder(app.home.path / "Downloads")
    name = _first_file_on_screen(app)
    _right_click(app, name)
    items = wait_for(lambda: (m := _menu_names(app)) and "Move to Trash" in m and m, "the quick buttons")
    # The quick buttons are menu items too, named for the command they run.
    for command in ("Cut", "Copy", "Rename…", "Move to Trash", "Open", "Duplicate"):
        assert items.get(command), f"{command} missing or disabled: {sorted(items)}"
    # Left out: OneDrive outside OneDrive, folder commands for a file, Extract
    # Here for something that is not an archive.
    for absent in ("Share…", "OneDrive", "Open in Terminal", "Pin to Shelf", "Extract Here"):
        assert absent not in items, f"{absent} shown for a plain file"
    app.mouse_click("Cut", role="menu item")
    wait_for(lambda: app.state()["ops"]["canPaste"], "something to paste after Cut")
    assert app.find_node_role(("menu", "popup menu")) is None, "a quick button closes the menu"

    # A folder gets the folder commands.
    app.open_folder(app.home.path / "Documents")
    _right_click(app, "Invoices")
    items = wait_for(lambda: (m := _menu_names(app)) and "Open in Terminal" in m and m, "the folder commands")
    assert items.get("Pin to Shelf") and items.get("Open in Editor")


def test_E11_15_add_to_workspace_is_a_submenu(app):
    app.action("win.workspace-create", GLib.Variant("s", "Menu test"))
    wid = wait_for(lambda: (w := app.state()["workspace"]) and w["open"] and w["id"], "the workspace")
    app.open_folder(app.home.path / "Downloads")
    name = _first_file_on_screen(app)
    _right_click(app, name)
    app.mouse_click("Add to Workspace", role="menu item")
    app.mouse_click("Menu test", role="menu item")
    app.action("win.workspace-open", GLib.Variant("s", str(wid)))
    wait_for(lambda: [i["name"] for i in app.state()["workspace"]["items"]] == [name], f"{name} in the workspace")


def test_E11_16_background_menu_view_and_sort_submenus(app):
    app.open_folder(app.home.path / "Documents")
    app.click_at(900, 760, button="right")
    app.mouse_click("View", role="menu item")
    app.mouse_click("List", role="menu item")
    wait_for(lambda: app.folder()["view_mode"] == "list", "the list view")
    app.click_at(900, 760, button="right")
    app.mouse_click("Sort By", role="menu item")
    app.mouse_click("Size", role="menu item")
    wait_for(lambda: app.folder()["sort"] == "size", "sorting by size")


def _quick_buttons(app, names):
    """The showing menu items with these names: name -> node."""
    out = {}
    stack = [app.a11y_tree()]
    while stack:
        node = stack.pop()
        if node["showing"] and node["role"] == "menu item" and node["name"] in names:
            out[node["name"]] = node
        stack.extend(node["children"])
    return out


@pytest.mark.parametrize("lang", ["en", "de"])
def test_E11_45_quick_button_labels_are_never_cut_short(app_factory, home, lang):
    """The large buttons on top of a menu are as wide as their labels need
    in the font in use, and a long label takes a second line, so none is cut
    short: "New F…" under Noto Sans on KDE, or German's longer words. A
    button whose label is cut carries the whole label as its description."""
    if lang == "en":
        app = app_factory()
        t = {}
    else:
        locale = f"{LANGUAGES[lang]}.UTF-8"
        app = app_factory(extra_env={"LANG": locale, "LC_ALL": locale, "LANGUAGE": lang})
        t = translations(lang)
    app.open_folder(home / "Downloads")

    def cut_short(names):
        """The buttons still cut short once the row has settled: the width
        follows the labels a frame after the menu opens."""
        names = [t.get(n, n) for n in names]
        wait_for(lambda: len(_quick_buttons(app, names)) == len(names), f"the quick buttons {names}")
        cut = {}

        def settled():
            cut.clear()
            cut.update({n: node["description"] for n, node in _quick_buttons(app, names).items()
                        if node["description"]})
            return not cut
        try:
            wait_for(settled, "every quick label whole", 5)
        except WaitTimeout:
            pass
        return cut

    app.mouse_click(t.get("Main menu", "Main menu"), role="button")
    assert not cut_short(["Undo", "Redo", "New Folder", "Paste", "Select All"])
    app.press("escape")
    wait_for(lambda: app.find_node_role(("menu", "popup menu")) is None, "the main menu to close")

    _right_click(app, _first_file_on_screen(app))
    assert not cut_short(["Cut", "Copy", "Rename…", "Move to Trash"])
