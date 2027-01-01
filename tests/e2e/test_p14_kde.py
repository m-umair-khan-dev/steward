# SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""E14-65: under KDE Plasma a desktop launcher shows its own name and icon,
as Plasma's file manager shows it; on GNOME it stays the plain file that
GNOME Files shows (P14-T109)."""

import struct
import zlib

import pytest

from harness.wait import wait_for


def _png(path, rgb=(200, 80, 40), size=16):
    """A small, real PNG of one colour."""
    row = b"\x00" + bytes(rgb) * size
    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(b"\x89PNG\r\n\x1a\n"
                     + chunk(b"IHDR", struct.pack(">IIBBBBB", size, size, 8, 2, 0, 0, 0))
                     + chunk(b"IDAT", zlib.compress(row * size))
                     + chunk(b"IEND", b""))


@pytest.mark.parametrize("desktop", ["KDE", "GNOME"])
def test_E14_65_desktop_launchers_under_kde(app_factory, home, desktop):
    folder = home.path / "Launchers"
    folder.mkdir()
    # One icon given as a path, one looked up by name in the hicolor theme.
    logo = home.path / "Pictures" / "launcher-logo.png"
    _png(logo)
    themed = home.path / ".icons" / "hicolor" / "48x48" / "apps" / "steward-e2e-launcher.png"
    _png(themed, rgb=(40, 90, 200))
    (folder / "try-it.desktop").write_text(
        f"[Desktop Entry]\nType=Application\nName=Try It\nName[de]=Probier es\nIcon={logo}\nExec=true\n")
    (folder / "themed.desktop").write_text(
        "[Desktop Entry]\nType=Application\nName=Themed Launcher\nIcon=steward-e2e-launcher\nExec=true\n")
    (folder / "notes.txt").write_text("[Desktop Entry]\nName=Not a launcher\n")

    app = app_factory(extra_env={"XDG_CURRENT_DESKTOP": desktop})
    app.open_folder(folder)
    # The files themselves keep their names: menus, rename and search use them.
    assert sorted(app.folder()["items"]) == ["notes.txt", "themed.desktop", "try-it.desktop"]

    if desktop == "KDE":
        launchers = wait_for(lambda: (l := app.folder()["launchers"]) and len(l) == 2 and l, "the launchers read")
        assert launchers == {
            "try-it.desktop": {"name": "Try It", "icon": str(logo)},
            "themed.desktop": {"name": "Themed Launcher", "icon": str(themed)},
        }
        wait_for(lambda: app.find_node("Try It", role="list item"), "the launcher shown by its name")
        assert app.find_node("Themed Launcher", role="list item")
        assert not app.find_node("try-it.desktop", role="list item")
        assert app.find_node("notes.txt", role="list item"), "other files are shown as they are"
        # Renaming works on the file's own name: the stem is replaced and
        # ".desktop" kept, and the card keeps showing the launcher's name.
        app.select("try-it.desktop")
        app.press("f2")
        wait_for(lambda: app.state()["ops"]["renaming"], "the rename editor")
        app.type_text("renamed")
        app.press("return")
        wait_for(lambda: (folder / "renamed.desktop").exists(), "renamed on disk")
        wait_for(lambda: app.folder()["launchers"].get("renamed.desktop", {}).get("name") == "Try It",
                 "the renamed launcher read again")
    else:
        assert app.folder()["launchers"] == {}
        wait_for(lambda: app.find_node("try-it.desktop", role="list item"), "the launcher shown as a file")
        assert not app.find_node("Try It", role="list item")
