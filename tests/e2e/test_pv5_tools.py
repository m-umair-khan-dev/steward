# SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""PV5: Pivot's tools inside Steward. Tools… opens the tools wheel for the
selection; a petal opens that tool's window with its options; the result is
put in place by the ops engine, so Undo sends it to the Trash. Compress
runs vips, which the dev image has for Pivot."""

import shutil
from pathlib import Path

from gi.repository import GLib

from harness.wait import wait_for

TOOLS = "File tools"
MEDIA = Path(__file__).resolve().parents[1] / "fixtures" / "media"
OUT = Path(__file__).resolve().parents[2] / "artifacts" / "pivot"


def picture(home, name="holiday.jpg"):
    folder = home / "Pictures" / "tools"
    folder.mkdir(parents=True, exist_ok=True)
    shutil.copy(MEDIA / "mountains.jpg", folder / name)
    return folder


def open_with_selection(app, folder, name):
    app.open_folder(folder)
    wait_for(lambda: name in app.folder()["items"], f"{name} listed")
    app.select(name)
    wait_for(lambda: app.folder()["selection"] == [name], f"{name} selected")


def names_starting(app, prefix):
    return [n for n in app.a11y_names() if n.startswith(prefix)]


def trashed(home):
    files = home / ".local" / "share" / "Trash" / "files"
    return [p.name for p in files.iterdir()] if files.exists() else []


def open_compress(app):
    app.action("win.pivot-tools")
    wait_for(lambda: TOOLS in app.a11y_names(), "the tools wheel")
    app.a11y_click("Compress", role="menu item", within=TOOLS)
    wait_for(lambda: names_starting(app, "holiday.jpg · "), "the Compress window")


def test_PV5_01_compress_from_the_tools_wheel_by_screen_reader_and_undo(app, home):
    folder = picture(home)
    original = (folder / "holiday.jpg").stat().st_size
    open_with_selection(app, folder, "holiday.jpg")
    open_compress(app)
    # Its options, from Pivot's capabilities, each with a name.
    names = app.a11y_names()
    assert {"A little, best quality", "Balanced", "As small as possible",
            "Remove hidden details such as location and camera"} <= names, names
    app.a11y_click("As small as possible", role="radio button")
    app.a11y_click("Compress", role="button", within="Compress")

    out = folder / "holiday (compressed).jpg"
    wait_for(lambda: out.exists(), "the smaller copy", timeout=30)
    assert out.read_bytes()[:3] == b"\xff\xd8\xff"
    assert out.stat().st_size < original
    assert (folder / "holiday.jpg").stat().st_size == original, "the original stays"
    saved = wait_for(lambda: names_starting(app, "Saved holiday (compressed).jpg"), "the result row")
    assert "smaller" in saved[0], saved
    assert not [p for p in folder.iterdir() if p.name.startswith(".pivot")], "no work folder left"
    wait_for(lambda: "Saved “holiday (compressed).jpg”" in (app.state()["last_toast"] or ""),
             "the toast")

    # Pictures of the window in both looks, to compare by eye.
    app.screenshot(OUT / "tool-light.png")
    app.action("app.color-scheme", GLib.Variant("s", "dark"))
    app.wait_idle()
    app.screenshot(OUT / "tool-dark.png")

    app.press("Escape")
    wait_for(lambda: not names_starting(app, "Saved holiday"), "Escape to close the window")
    app.action("win.undo")
    wait_for(lambda: not out.exists(), "Undo to remove the result")
    assert "holiday (compressed).jpg" in trashed(home), "Undo trashes, never deletes"


def test_PV5_02_the_tool_window_by_keyboard(app, home):
    folder = picture(home)
    open_with_selection(app, folder, "holiday.jpg")
    # Enter on the wheel picks the lit petal; Escape in the window leaves
    # nothing behind.
    app.action("win.pivot-tools")
    wait_for(lambda: TOOLS in app.a11y_names(), "the tools wheel")
    app.press("Return")
    wait_for(lambda: names_starting(app, "holiday.jpg · "), "Enter to open the window")
    app.press("Escape")
    wait_for(lambda: not names_starting(app, "holiday.jpg · "), "Escape to close it")
    assert sorted(p.name for p in folder.iterdir()) == ["holiday.jpg"]

    # The main button has focus: Enter runs Compress with its defaults, and
    # Enter again closes the window.
    open_compress(app)
    app.press("Return")
    out = folder / "holiday (compressed).jpg"
    wait_for(lambda: out.exists(), "Enter to compress", timeout=30)
    wait_for(lambda: names_starting(app, "Saved holiday (compressed).jpg"), "the result row")
    app.press("Return")
    wait_for(lambda: not names_starting(app, "Saved holiday"), "Enter on Done to close")


def test_PV5_03_files_no_tool_takes_are_told_so(app, home):
    folder = home / "Documents" / "notes"
    folder.mkdir(parents=True)
    (folder / "talk.srt").write_text("1\n00:00:01,000 --> 00:00:02,000\nHi.\n")
    (folder / "fake.jpg").write_text("not a picture")
    open_with_selection(app, folder, "talk.srt")
    app.action("win.pivot-tools")
    wait_for(lambda: "No tool works on this file yet." in app.a11y_names(), "the note")
    assert TOOLS not in app.a11y_names(), "no empty wheel"
    open_with_selection(app, folder, "fake.jpg")
    app.action("win.pivot-tools")
    wait_for(lambda: "Pivot cannot work with “fake.jpg”." in app.a11y_names(),
             "the note naming the file")
