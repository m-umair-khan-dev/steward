# SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Phase 8 end-to-end scenarios: around the desktop (E8-01 onwards).
The phone scenarios (E8-08, E8-09) are on hold by the product owner's decision."""

import os
import time

import pytest
from gi.repository import GLib

pytestmark = pytest.mark.p8


def s(text: str) -> GLib.Variant:
    return GLib.Variant("s", text)


def shelf(app) -> dict:
    return app.state()["shelf"]


def open_shelf(app) -> dict:
    app.action("app.shelf")
    return app.wait_for(lambda: (sh := shelf(app)) and sh["open"] and sh, "the Shelf")


def pin(app, *folders) -> None:
    for folder in folders:
        app.action("win.shelf-pin", s(str(folder)))
    app.wait_for(lambda: [p["path"] for p in shelf(app)["pins"]][-len(folders):] == [str(f) for f in folders],
                 "the pins")


# --- the Shelf (E8-01 to E8-04) -----------------------------------------------------

def test_E8_01_the_shelf_and_its_number_keys(app, home):
    pins = shelf(app)["pins"]
    assert len(pins) >= 2, "the Shelf offers the usual folders before any are chosen"
    state = open_shelf(app)
    for got in state["pins"]:
        expected = len([n for n in os.listdir(got["path"]) if not n.startswith(".")])
        assert got["count"] == expected, got
    names = app.a11y_names()
    second = pins[1]["path"]
    assert any(n.startswith("2: ") for n in names), "the second pin is numbered"

    app.press("2")
    app.wait_for(lambda: app.folder()["path"] == second, "the main window to open the second folder")
    app.wait_for(lambda: not shelf(app)["open"], "the Shelf to close")


def test_E8_02_drop_on_a_pinned_folder_then_undo(app, home):
    invoices = home / "Documents" / "Invoices"
    pin(app, invoices)
    n = len(shelf(app)["pins"])
    open_shelf(app)
    # A file whose name is free in Invoices (Invoice-0923.pdf is in both).
    source = home / "Downloads" / "Boarding-pass.pdf"
    before = source.read_bytes()

    app.action("win.shelf-drop", s(f"{n}|move|{source.as_uri()}"))
    result = app.wait_for(lambda: (r := shelf(app)["result"]) and r["undo"] and r, "the result line")
    assert "Boarding-pass.pdf" in result["text"] and "Invoices" in result["text"], result
    moved = invoices / "Boarding-pass.pdf"
    assert not source.exists() and moved.read_bytes() == before
    assert result["text"] in app.a11y_names()

    app.action("win.shelf-undo")
    app.wait_for(lambda: source.exists() and not moved.exists(), "Undo to move it back")
    app.wait_for(lambda: (r := shelf(app)["result"]) and not r["undo"], "the result line to say so")
    assert source.read_bytes() == before


def test_E8_03_holding_survives_a_restart_and_moves_nothing(app, app_factory, home):
    first = home / "Downloads" / "Invoice-0923.pdf"
    second = home / "Documents" / "Invoices"
    before = home.snapshot(ignore_app_owned=True)
    app.action("win.shelf-hold", s(f"{first}\n{second.as_uri()}"))
    app.wait_for(lambda: shelf(app)["held"] == [str(first), str(second)], "two items in Holding")

    app.stop()
    again = app_factory()
    assert shelf(again)["held"] == [str(first), str(second)], "Holding remembers them"
    open_shelf(again)
    assert {"Invoice-0923.pdf", "Invoices"} <= again.a11y_names()
    again.a11y_click("Clear", role="button", within="Holding")
    again.wait_for(lambda: shelf(again)["held"] == [], "Holding to be empty")
    assert first.exists() and second.is_dir()
    assert home.snapshot(ignore_app_owned=True) == before, "nothing on disk changed"


def test_E8_04_latest_downloads(app, home):
    downloads = home / "Downloads"
    now = time.time()
    planted = {
        "new-1.pdf": 10, "new-2.jpg": 20, "new-3.zip": 30, "new-4.txt": 40, "new-5.odt": 50, "new-6.png": 60,
        ".hidden-newest": 1, "half.iso.part": 2, "half.deb.crdownload": 3,
    }
    for name, age in planted.items():
        path = downloads / name
        path.write_bytes(b"x")
        os.utime(path, (now - age, now - age))
    folder = downloads / "brand-new-folder"
    folder.mkdir()
    os.utime(folder, (now, now))
    app.wait_for(lambda: shelf(app)["latest"] == ["new-1.pdf", "new-2.jpg", "new-3.zip", "new-4.txt", "new-5.odt"],
                 "the five newest files")
    open_shelf(app)
    assert "new-1.pdf" in app.a11y_names()


# --- the Shelf's key (E8-07) ---------------------------------------------------------

MEDIA_KEYS = "org.gnome.settings-daemon.plugins.media-keys"
KEYBINDING = "/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings/steward-shelf/"


def gsettings(app, *args: str) -> str:
    import subprocess
    done = subprocess.run(["gsettings", *args], env=app.env(), capture_output=True, text=True, timeout=10)
    assert done.returncode == 0, done.stderr
    return done.stdout.strip()


def keybindings(app) -> str:
    return gsettings(app, "get", MEDIA_KEYS, "custom-keybindings")


def test_E8_07_the_shelf_key_without_a_portal(app, home):
    # The test session has no desktop portal: the custom keybinding route.
    assert KEYBINDING not in keybindings(app), "nothing is written until the user asks"
    app.action("app.preferences")
    app.wait_for(lambda: (d := app.state()["active_window"]["dialog"]) and d["type"] == "preferences", "Preferences")
    app.a11y_click("Shelf and Tray", within="Preferences")
    app.a11y_click("Open the Shelf with a key", within="Preferences")
    app.wait_for(lambda: KEYBINDING in keybindings(app), "the keybinding to be added")
    entry = f"{MEDIA_KEYS}.custom-keybinding:{KEYBINDING}"
    assert gsettings(app, "get", entry, "binding") == "'<Control><Alt>space'"
    assert gsettings(app, "get", entry, "command").endswith(" shelf'")
    assert gsettings(app, "get", entry, "name") == "'Steward Shelf'"

    app.a11y_click("Open the Shelf with a key", within="Preferences")
    app.wait_for(lambda: KEYBINDING not in keybindings(app), "the keybinding to be removed")
    assert gsettings(app, "get", entry, "binding") == "''", "its key is reset too"


# --- the tray icon and open at login (E8-06) -------------------------------------------

def has_owner(app, name: str) -> bool:
    from gi.repository import Gio
    reply = app.bus.call_sync("org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus",
                              "NameHasOwner", GLib.Variant("(s)", (name,)), None,
                              Gio.DBusCallFlags.NONE, 2000, None)
    return reply.unpack()[0]


def shelf_and_tray(app) -> None:
    app.action("app.preferences")
    app.wait_for(lambda: (d := app.state()["active_window"]["dialog"]) and d["type"] == "preferences", "Preferences")
    app.a11y_click("Shelf and Tray", within="Preferences")


def test_E8_06_the_tray_icon(session, home, app_factory, tmp_path):
    import subprocess
    import sys
    from pathlib import Path
    from gi.repository import Gio
    log = tmp_path / "watcher.log"
    log.write_text("")
    watcher = subprocess.Popen(
        [sys.executable, "-I", str(Path(__file__).parent / "harness" / "sni_watcher.py"), str(log)],
        env=session.base_env(), stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    try:
        app_ready = lambda: "READY" in log.read_text()  # noqa: E731
        from harness.wait import wait_for
        wait_for(app_ready, "the stand-in panel", timeout=10)
        app = app_factory()
        app.wait_idle()
        assert log.read_text().split() == ["READY"], "no icon until the user turns it on"

        shelf_and_tray(app)
        app.a11y_click("Show an icon in the top bar", within="Preferences")
        item = app.wait_for(lambda: next((l for l in log.read_text().split() if l != "READY"), None),
                            "the item to register", timeout=10)
        assert item.startswith("org.kde.StatusNotifierItem-")
        app.press("escape")

        def call(method: str, *args):
            return app.bus.call_sync(item, "/StatusNotifierItem", "org.kde.StatusNotifierItem", method,
                                     GLib.Variant("(ii)", args) if args else None, None,
                                     Gio.DBusCallFlags.NONE, 3000, None)

        icon = app.bus.call_sync(item, "/StatusNotifierItem", "org.freedesktop.DBus.Properties", "Get",
                                 GLib.Variant("(ss)", ("org.kde.StatusNotifierItem", "IconName")), None,
                                 Gio.DBusCallFlags.NONE, 3000, None).unpack()[0]
        assert icon == "io.github.m_umair_khan_dev.steward-symbolic"
        call("Activate", 0, 0)
        app.wait_for(lambda: app.state()["shelf"]["open"], "a click to open the Shelf")
        call("Activate", 0, 0)
        app.wait_for(lambda: not app.state()["shelf"]["open"], "a second click to close it")

        shelf_and_tray(app)
        app.a11y_click("Show an icon in the top bar", within="Preferences")
        app.wait_for(lambda: not has_owner(app, item), "the icon to go away")
    finally:
        watcher.terminate()


def test_open_at_login_writes_an_autostart_entry(app, home):
    entry = home / ".config" / "autostart" / "io.github.m_umair_khan_dev.steward.desktop"
    assert not entry.exists()
    shelf_and_tray(app)
    app.a11y_click("Open at login", within="Preferences")
    app.wait_for(lambda: entry.exists(), "the autostart entry")
    text = entry.read_text()
    assert "--background" in text and text.startswith("[Desktop Entry]")
    app.a11y_click("Open at login", within="Preferences")
    app.wait_for(lambda: not entry.exists(), "the entry to be removed")


# --- Activities search (E8-05) ---------------------------------------------------------

def provider(app, method: str, args: GLib.Variant, reply: str):
    from gi.repository import Gio
    result = app.bus.call_sync("io.github.m_umair_khan_dev.steward", "/io/github/m_umair_khan_dev/steward/SearchProvider",
                               "org.gnome.Shell.SearchProvider2", method, args,
                               GLib.VariantType(reply) if reply else None, Gio.DBusCallFlags.NONE, 5000, None)
    return result.unpack() if result is not None else None


def test_E8_05_activities_search_finds_a_workspace(app, home):
    app.action("win.workspace-create", s("Taxes 2026"))
    app.wait_for(lambda: app.state()["workspace"]["open"], "the workspace")
    wid = app.state()["workspace"]["id"]
    app.action("win.workspace-close")
    app.wait_for(lambda: not app.state()["workspace"]["open"], "back to the folder")
    app.action("win.bookmark-add", s("http://127.0.0.1:9/tax-guide"))
    app.wait_for(lambda: app.state()["bookmarks"]["all"], "a link")

    (results,) = provider(app, "GetInitialResultSet", GLib.Variant("(as)", (["taxes"],)), "(as)")
    assert f"ws:{wid}" in results, results
    (narrower,) = provider(app, "GetSubsearchResultSet", GLib.Variant("(asas)", (results, ["taxes", "2026"])), "(as)")
    assert narrower == [f"ws:{wid}"]
    (metas,) = provider(app, "GetResultMetas", GLib.Variant("(as)", ([f"ws:{wid}"],)), "(aa{sv})")
    assert metas[0]["name"] == "Taxes 2026" and metas[0]["id"] == f"ws:{wid}"
    (links,) = provider(app, "GetInitialResultSet", GLib.Variant("(as)", (["tax-guide"],)), "(as)")
    assert any(r.startswith("link:") for r in links), links

    provider(app, "ActivateResult", GLib.Variant("(sasu)", (f"ws:{wid}", ["taxes"], 0)), "")
    app.wait_for(lambda: app.state()["workspace"]["open"] and app.state()["workspace"]["id"] == wid,
                 "the workspace to open")

    # Each kind has its own switch.
    app.action("app.preferences")
    app.wait_for(lambda: (d := app.state()["active_window"]["dialog"]) and d["type"] == "preferences", "Preferences")
    app.a11y_click("Search and Index", within="Preferences")
    app.a11y_click("Workspaces in Activities search", within="Preferences")
    app.wait_for(lambda: f"ws:{wid}" not in provider(app, "GetInitialResultSet",
                                                      GLib.Variant("(as)", (["taxes"],)), "(as)")[0],
                 "no workspaces with the switch off")


# --- Colour (product owner's request, 2026-11-22) --------------------------------------

def has_accent_key(app) -> bool:
    """GNOME 47 and later keep Settings › Appearance's accent in
    `accent-color`; Ubuntu 24.04 (GNOME 46) has no such key and keeps it in
    the Yaru theme's name, which Steward reads there (core::desktop)."""
    return "accent-color" in gsettings(app, "list-keys", "org.gnome.desktop.interface").split()


def set_accent(app, gnome47: bool, accent: str, yaru: str) -> None:
    if gnome47:
        gsettings(app, "set", "org.gnome.desktop.interface", "accent-color", accent)
    else:
        gsettings(app, "set", "org.gnome.desktop.interface", "gtk-theme", yaru)


def test_the_colour_follows_ubuntu_with_the_system_style(app, home):
    """Style "System" takes Ubuntu's accent (Settings › Appearance), live;
    Light and Dark offer Steward's own colours."""
    gnome47 = has_accent_key(app)
    set_accent(app, gnome47, "teal", "Yaru-prussiangreen")
    teal = "#2190a4" if gnome47 else "#308280"
    app.wait_for(lambda: app.state()["appearance"]["system_accent"] == teal, "Ubuntu's teal")
    app.action("app.preferences")
    app.wait_for(lambda: (d := app.state()["active_window"]["dialog"]) and d["type"] == "preferences", "Preferences")
    app.a11y_click("Appearance", within="Preferences")
    assert "Ubuntu’s accent colour, from Settings › Appearance" in app.a11y_names()
    set_accent(app, gnome47, "pink", "Yaru-magenta")
    pink = "#d56199" if gnome47 else "#b34cb3"
    app.wait_for(lambda: app.state()["appearance"]["system_accent"] == pink, "a change in Settings, live")

    app.a11y_click("Light", within="Preferences")
    app.wait_for(lambda: app.state()["appearance"]["style"] == "light", "Light")
    app.wait_for(lambda: "Orange" in app.a11y_names(), "Steward's own colours")
    app.a11y_click("Orange", within="Preferences")
    app.wait_for(lambda: app.state()["appearance"]["accent"] == "orange", "orange chosen")
