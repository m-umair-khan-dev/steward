# SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Phase 14: the window does not wait for the indexer to start, and what
it shows about the disk stays current (P14-T62).

At login the indexer's service takes several seconds to come up. The
window used to wait for it, up to 7 s, then took the slow start for a
missing indexer and started a second copy of its own.
"""

import os
from pathlib import Path

from gi.repository import Gio, GLib

from harness.app import DEFAULT_BIN
from harness.wait import wait_for

SERVICE = "io.github.m_umair_khan_dev.steward.Indexer"


def test_E14_31_a_slow_indexer_service_is_waited_for_not_replaced(app_factory, home, session):
    # An indexer service like the installed one, but 10 s slow to start.
    indexer = Path(os.environ.get("STEWARD_BIN", DEFAULT_BIN)).parent / "steward-indexer"
    pid_file = home.path.parent / "slow-indexer.pid"
    script = home.path.parent / "slow-indexer"
    script.write_text(
        "#!/bin/sh\n"
        f"echo $$ > '{pid_file}'\n"
        "sleep 10\n"
        f"exec env STEWARD_E2E=1 STEWARD_LOG=debug '{indexer}'\n")
    script.chmod(0o755)
    services = home.path / ".local" / "share" / "dbus-1" / "services"
    services.mkdir(parents=True, exist_ok=True)
    (services / f"{SERVICE}.service").write_text(
        f"[D-BUS Service]\nName={SERVICE}\nExec={script}\n")
    # The test's bus started before this folder existed, so it is told to
    # read its service folders again (the harness points it at the test
    # home's); it answers once it has.
    bus = Gio.DBusConnection.new_for_address_sync(
        session.bus_address,
        Gio.DBusConnectionFlags.AUTHENTICATION_CLIENT
        | Gio.DBusConnectionFlags.MESSAGE_BUS_CONNECTION, None, None)
    bus.call_sync("org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus",
                  "ReloadConfig", None, None, Gio.DBusCallFlags.NONE, 5000, None)
    bus.close_sync(None)

    app = app_factory()
    # The window answers while the service is still starting.
    assert app.state()["index"] is not None
    wait_for(pid_file.exists, "the bus to start the slow service")

    # The indexer that comes up is the service's, not a copy of the app's own.
    started = int(pid_file.read_text())
    status = wait_for(lambda: (s := app.index_status()) and s, "the slow indexer", timeout=40)
    assert status["pid"] == started, "the app started a second indexer"

    log = app.log_text()
    assert "steward-indexer not found" not in log
    assert "has not responded" not in log


def test_E14_32_free_space_follows_changes_made_by_other_programs(app, home):
    # The sidebar's disk bar was read once, when the window opened, and
    # showed that figure for the rest of the session (P14-T62).
    def usage():
        return app.state()["sidebar"]["usage"]

    before = wait_for(lambda: usage() or None, "the disk use in the sidebar")
    # Another program takes 256 MB of the disk.
    with open(home.path / "e14-32.bin", "wb") as big:
        os.posix_fallocate(big.fileno(), 0, 256 * 1024 * 1024)
    wait_for(lambda: usage() > before, "the sidebar to show the disk filling", timeout=45)


def _names(app) -> list[str]:
    """Every name in the window's accessibility tree, shown or hidden."""
    out, stack = [], [app.a11y_tree()]
    while stack:
        node = stack.pop()
        out.append(node["name"])
        stack.extend(node["children"])
    return out


def _shown_inside(app, role: str, name: str, child: str) -> bool:
    """A shown `child` inside the shown node with this role and name (a view
    is named like the header's button that picks it)."""
    def walk(node, inside):
        if not node["showing"]:
            return False
        inside = inside or (node["role"] == role and node["name"] == name)
        if inside and node["name"] == child:
            return True
        return any(walk(c, inside) for c in node["children"])
    return walk(app.a11y_tree(), False)


def test_E14_58_hidden_parts_are_made_when_first_opened(app, home):
    """P14-T84: the window no longer makes every page, the second pane,
    Search, Peek and the menus as it opens; each is made the first time it
    is needed, and shows as it always did, this time and the next."""
    names = _names(app)
    for part in ("Right pane", "Find anything", "Markdown text"):
        assert part not in names, f"{part} was made before it was opened"
    assert names.count("Folder contents") == 1, "only the grid is made at start"
    assert not any(n.startswith("Peek: ") for n in names), "Peek was made before it was opened"

    # The list and the columns, each the first time.
    app.open_folder(home.path / "Documents")
    for mode, role, view in (("list", "list", "Folder contents"), ("columns", "panel", "Columns")):
        app.action("win.view-mode", GLib.Variant("s", mode))
        wait_for(lambda: _shown_inside(app, role, view, "Invoices"), f"Invoices in the {mode} view")
    app.action("win.view-mode", GLib.Variant("s", "grid"))
    wait_for(lambda: app.folder()["page"] == "grid", "the grid again")

    # The second pane.
    app.action("win.dual-pane")
    wait_for(lambda: app.find_node("Right pane"), "the right pane")
    app.action("win.dual-pane")
    wait_for(lambda: not app.find_node("Right pane"), "the right pane to close")

    # Search, with the keyboard in its field the first time.
    app.action("win.search")
    wait_for(lambda: app.find_node("Find anything"), "Search")
    app.type_text("invoice")
    wait_for(lambda: app.state()["search"].get("query") == "invoice", "the query typed into Search")
    app.press("Escape")
    wait_for(lambda: not app.state()["search"]["open"], "Search to close")

    # Peek at a file.
    app.open_folder(home.path / "Downloads")
    name = next(n for n in app.folder()["items"] if n.endswith(".pdf"))
    app.select(name)
    app.action("win.peek")
    wait_for(lambda: app.find_node("Peek: " + name), "Peek")
    app.press("Escape")
    wait_for(lambda: not app.state()["peek"]["open"], "Peek to close")

    # A tool page, closed and opened again.
    for _ in range(2):
        app.action("win.tool-open", GLib.Variant("s", "installed"))
        wait_for(lambda: app.find_node("Installed", within="Installed"), "the Installed page")
        app.action("win.tool-close")
        wait_for(lambda: not app.state()["tools"]["page"], "the page to close")

    # The Markdown page holds the file's text the first time it opens.
    notes = home.path / "Documents" / "first-open.md"
    original = "# First open\n\nThe editor has this text.\n"
    notes.write_text(original)
    app.open_folder(notes.parent)
    app.select(notes.name)
    app.press("return")
    wait_for(lambda: app.state()["tools"]["page"] == "markdown", "the Markdown page")
    # Typed at its end, the text is the file's plus what was typed: the
    # editor had the file in it (made on first use, it once came up empty).
    app.a11y_click("Edit", within="View")
    wait_for(lambda: app.state()["markdown"]["mode"] == "edit", "Edit")
    app.a11y_focus("Markdown text")
    app.press("ctrl+end")
    app.type_text("More.\n")
    wait_for(lambda: app.state()["markdown"]["buffer"] == original + "More.\n", "the typed text after the file's")
    app.action("win.md-revert")
    app.action("win.tool-close")
    wait_for(lambda: not app.state()["tools"]["page"], "the Markdown page to close")

    # Both menus, the first time each opens.
    app.open_folder(home.path / "Documents")
    app.mouse_click("Invoices", role="list item", button="right")
    wait_for(lambda: app.find_node("Move to Trash", role="menu item"), "the item menu")
    app.press("Escape")
    wait_for(lambda: not app.find_node_role(("menu", "popup menu")), "the item menu to close")
    # Another folder, nothing selected: Shift+F10 opens the folder's own menu.
    app.open_folder(home.path / "Music")
    wait_for(lambda: not app.folder()["selection"], "nothing selected")
    app.press("shift+F10")
    wait_for(lambda: app.find_node("Sort By", role="menu item"), "the folder's menu")
    app.press("Escape")
