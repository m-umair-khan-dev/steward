# SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""PV3: Pivot inside Steward. Convert… opens the wheel for the selection, a
Shift tap during a drag opens it under the drag, the result is put in place
by the ops engine (so Undo sends it to the Trash), the wheel follows
Appearance, and Steward serves Pivot1 at …/steward/Pivot.

Most of these convert subtitles (SRT to VTT), which Pivot does itself: the
same path as a photo, minus the engine. PV3-08 converts a picture with vips,
which the dev image has for it; it has no ffmpeg."""

import json
import shutil
from pathlib import Path

from gi.repository import Gio, GLib

from harness.settings import steward
from harness.wait import wait_for

WHEEL = "Convert and edit"
MEDIA = Path(__file__).resolve().parents[1] / "fixtures" / "media"
# Pictures of the open wheel, kept to compare with the reference by eye.
OUT = Path(__file__).resolve().parents[2] / "artifacts" / "pivot"
BUS = "io.github.m_umair_khan_dev.steward"
PIVOT = "/io/github/m_umair_khan_dev/steward/Pivot"
PIVOT1 = "io.github.m_umair_khan_dev.Pivot1"
SRT = "1\n00:00:01,000 --> 00:00:02,500\nHello there.\n\n2\n00:00:03,000 --> 00:00:04,000\nBye.\n"


def subtitles(home, name="talk.srt"):
    folder = home / "Documents" / "subs"
    folder.mkdir(exist_ok=True)
    (folder / name).write_text(SRT)
    return folder


def open_with_selection(app, folder, name):
    app.open_folder(folder)
    wait_for(lambda: name in app.folder()["items"], f"{name} listed")
    app.select(name)
    wait_for(lambda: app.folder()["selection"] == [name], f"{name} selected")


def wheel_showing(app):
    return WHEEL in app.a11y_names()


def toast(app):
    return app.state()["last_toast"] or ""


def trashed(home):
    files = home / ".local" / "share" / "Trash" / "files"
    return [p.name for p in files.iterdir()] if files.exists() else []


def pivot1(app, method, signature, args, reply):
    result = app.bus.call_sync(BUS, PIVOT, PIVOT1, method,
                               GLib.Variant(signature, args) if signature else None,
                               GLib.VariantType(reply), Gio.DBusCallFlags.NONE, 10000, None)
    return result.unpack()


def prop(app, name):
    return app.bus.call_sync(BUS, PIVOT, "org.freedesktop.DBus.Properties", "Get",
                             GLib.Variant("(ss)", (PIVOT1, name)), GLib.VariantType("(v)"),
                             Gio.DBusCallFlags.NONE, 10000, None).unpack()[0]


def test_PV3_01_convert_from_the_menu_by_screen_reader_and_undo(app, home):
    folder = subtitles(home)
    open_with_selection(app, folder, "talk.srt")
    app.action("win.pivot-convert")
    wait_for(lambda: wheel_showing(app), "the wheel")
    # Every petal has a name a screen reader reads (PV3: screen reader names).
    names = app.a11y_names()
    assert {"Convert to VTT", "Convert to SRT"} & names == {"Convert to VTT"}, names
    # The petal, not the hub's label that names the lit petal too.
    app.a11y_click("Convert to VTT", role="menu item", within=WHEEL)
    out = folder / "talk.vtt"
    wait_for(lambda: out.exists(), "the VTT file", timeout=15)
    assert out.read_text().startswith("WEBVTT")
    assert (folder / "talk.srt").read_text() == SRT, "the original stays"
    wait_for(lambda: "Saved “talk.vtt”" in toast(app), "the toast")
    wait_for(lambda: not wheel_showing(app), "the wheel to close")
    assert not [p for p in folder.iterdir() if p.name.startswith(".pivot")], "no work folder left"

    app.action("win.undo")
    wait_for(lambda: not out.exists(), "Undo to remove the result")
    assert "talk.vtt" in trashed(home), "Undo trashes, never deletes"


def test_PV3_02_the_wheel_by_keyboard(app, home):
    folder = subtitles(home)
    open_with_selection(app, folder, "talk.srt")
    app.action("win.pivot-convert")
    wait_for(lambda: wheel_showing(app), "the wheel")
    # Arrows go round; Escape closes without doing anything.
    app.press("Right")
    app.press("Left")
    app.press("Escape")
    wait_for(lambda: not wheel_showing(app), "Escape to close the wheel")
    assert sorted(p.name for p in folder.iterdir()) == ["talk.srt"]
    # Enter picks the lit petal: the first, VTT for subtitles.
    app.action("win.pivot-convert")
    wait_for(lambda: wheel_showing(app), "the wheel again")
    app.press("Return")
    wait_for(lambda: (folder / "talk.vtt").exists(), "Enter to convert", timeout=15)


def glide(app, start, end, steps=8):
    """Moves the pointer from start to end in steps, as a hand would."""
    (x0, y0), (x1, y1) = start, end
    for step in range(1, steps + 1):
        app.point_at(x0 + (x1 - x0) * step / steps, y0 + (y1 - y0) * step / steps)
    return end


def centre(node):
    x, y, w, h = node["extents"]
    return x + w / 2, y + h / 2


def test_PV3_03_hold_a_drag_on_convert_then_drop_on_a_format(app, home):
    """In Steward: drag a file, hold it on the Convert pill, drop on VTT, and
    Undo removes the result. No key is needed, so it works on Wayland."""
    folder = subtitles(home)
    app.open_folder(folder)
    wait_for(lambda: "talk.srt" in app.folder()["items"], "the file listed")
    start = centre(wait_for(lambda: app.locate("talk.srt"), "the file's card"))
    app.pointer_down(*start)
    # Past Qt's drag threshold, in steps, so the drag starts.
    at = glide(app, start, (start[0] + 60, start[1] + 40))
    pill = wait_for(lambda: app.locate("Convert…", role="button"),
                    "the Convert pill while dragging")
    at = glide(app, at, centre(pill))
    wait_for(lambda: wheel_showing(app), "holding on the pill to open the wheel")
    petal = wait_for(lambda: app.locate("Convert to VTT", role="menu item", within=WHEEL),
                     "the VTT petal")
    glide(app, at, centre(petal))
    app.pointer_up()
    out = folder / "talk.vtt"
    wait_for(lambda: out.exists(), "the drop to convert", timeout=15)
    assert (folder / "talk.srt").exists(), "a drop on the wheel never moves the original"
    wait_for(lambda: "Convert…" not in app.a11y_names(), "the pill to go with the drag")
    app.action("win.undo")
    wait_for(lambda: not out.exists(), "Undo to remove it")


def test_PV3_04_the_wheel_follows_appearance_at_once(app, home):
    look_file = home / ".config" / "steward" / "appearance.json"
    wait_for(lambda: look_file.exists(), "Steward to write its look for Pivot", timeout=10)
    look = json.loads(look_file.read_text())
    assert look["schema"] == "pivot.appearance/1" and look["source"] == "steward"
    assert look["high_contrast"] is False
    steward(app, "set", "ui-strict-contrast", "true")
    wait_for(lambda: json.loads(look_file.read_text())["high_contrast"] is True,
             "Stronger contrast to reach the look at once")
    # Pivot1 clients see the same look.
    served = json.loads(pivot1(app, "GetAppearance", None, None, "(s)")[0])
    assert served["high_contrast"] is True and served["source"] == "steward"


def test_PV3_05_steward_serves_pivot1_and_its_results_undo(app, home):
    folder = subtitles(home)
    app.open_folder(folder)
    wait_for(lambda: "talk.srt" in app.folder()["items"], "the file listed")
    assert prop(app, "Host") == "steward"
    assert prop(app, "Version") == 2  # 2: Wheel, Tools and Read (PX-T03)
    uri = Gio.File.new_for_path(str(folder / "talk.srt")).get_uri()
    ops = json.loads(pivot1(app, "OperationsFor", "(as)", ([uri],), "(s)")[0])
    assert [o["id"] for o in ops][:1] == ["convert:text/vtt"]
    (path,) = pivot1(app, "Run", "(sasa{sv})", ("convert:text/vtt", [uri], {}), "(o)")
    assert path.startswith(PIVOT + "/job/")
    out = folder / "talk.vtt"
    wait_for(lambda: out.exists(), "the job's result", timeout=15)
    # Run through Pivot1 still lands in Steward's journal.
    app.action("win.undo")
    wait_for(lambda: not out.exists(), "Undo to remove the D-Bus job's result")


def test_PV3_06_off_in_preferences_means_no_convert(app, home):
    folder = subtitles(home)
    open_with_selection(app, folder, "talk.srt")
    steward(app, "set", "pivot-enabled", "false")
    app.action("win.pivot-convert")
    app.wait_idle()
    assert not wheel_showing(app), "the wheel stays shut"
    steward(app, "set", "pivot-enabled", "true")
    app.action("win.pivot-convert")
    wait_for(lambda: wheel_showing(app), "the wheel once it is on again")


def petals(app):
    """The wheel's petals in the order Pivot gives them, with their extents."""
    found = []

    def walk(node, inside):
        inside = inside or (node["showing"] and node["name"] == WHEEL)
        if inside and node["showing"] and node["role"] == "menu item" and node.get("extents"):
            found.append(node)
        for child in node["children"]:
            walk(child, inside)

    walk(app.a11y_tree(), False)
    return found


def test_PV3_07_right_to_left_large_text_motion_off_and_strict_contrast(app_factory, home):
    """The wheel opens and works in a right-to-left layout, grows with the text
    size, opens without motion when motion is off (as in every e2e run), and
    keeps its names under Stronger contrast.

    Every format this image can convert offers two choices, so the wheel has
    two petals, top and bottom, and their places can't show the direction.
    The right-to-left order is checked where it is computed, in Pivot's unit
    test `right_to_left_goes_the_other_way` (pivot-ui wheel.rs)."""
    folder = subtitles(home)
    app = app_factory(extra_env={"STEWARD_RTL": "1", "STEWARD_TEXT_SCALE": "1.5"})
    steward(app, "set", "ui-strict-contrast", "true")
    open_with_selection(app, folder, "talk.srt")
    look_file = home / ".config" / "steward" / "appearance.json"
    wait_for(lambda: look_file.exists() and json.loads(look_file.read_text())["high_contrast"],
             "the look with Stronger contrast")
    look = json.loads(look_file.read_text())
    assert look["text"]["scale"] == 1.5 and look["motion"]["enabled"] is False, look

    app.action("win.pivot-convert")
    wait_for(lambda: len(petals(app)) >= 2, "the wheel with its petals")
    first, second = petals(app)[:2]
    assert first["name"] == "Convert to VTT", first["name"]
    _, fy, _, fh = first["extents"]
    _, sy, _, _ = second["extents"]
    assert fy < sy, ("the first petal sits on top", first["extents"], second["extents"])
    # 1.5× text: petals at least 1.5 × 40 px high.
    assert fh >= 60, first["extents"]
    # It still converts: Enter picks the lit petal.
    app.press("Return")
    wait_for(lambda: (folder / "talk.vtt").exists(), "Enter to convert in RTL", timeout=15)
    wait_for(lambda: not wheel_showing(app), "the wheel to close")


def test_PV3_08_the_wheel_on_a_picture_and_a_wedge_converts(app, home):
    """A picture opens a wheel of picture formats. Its centre pill reads the
    file's size until a wedge is picked, then that choice. A click anywhere
    in a wedge, not only on its label, picks it. Pictures of the open wheel,
    light and dark, go to artifacts/pivot/."""
    folder = home / "Pictures" / "convert"
    folder.mkdir(parents=True, exist_ok=True)
    shutil.copy(MEDIA / "mountains.jpg", folder / "mountains.jpg")
    OUT.mkdir(parents=True, exist_ok=True)
    open_with_selection(app, folder, "mountains.jpg")
    for scheme in ("light", "dark"):
        app.action("app.color-scheme", GLib.Variant("s", scheme))
        app.action("win.pivot-convert")
        wait_for(lambda: any(p["name"] == "Convert to PNG" for p in petals(app)),
                 "the wheel of picture formats", timeout=15)
        assert len(petals(app)) >= 3, [p["name"] for p in petals(app)]
        wait_for(lambda: "53 kB" in app.a11y_names(), "the pill to read the size")
        app.press("Right")
        second = petals(app)[1]["name"]
        wait_for(lambda: second in app.a11y_names() and "53 kB" not in app.a11y_names(),
                 "the pill to name the choice")
        app.screenshot(OUT / f"wheel-{scheme}.png")
        if scheme == "light":
            app.press("Escape")
            wait_for(lambda: not wheel_showing(app), "Escape to close the wheel")
    # Pick PNG by its wedge, outside its label: the labels sit evenly round
    # the centre, so their mean is the centre; go 1.2 times as far out.
    marks = [centre(p) for p in petals(app)]
    cx = sum(x for x, _ in marks) / len(marks)
    cy = sum(y for _, y in marks) / len(marks)
    px, py = centre(next(p for p in petals(app) if p["name"] == "Convert to PNG"))
    app.click_at(cx + (px - cx) * 1.2, cy + (py - cy) * 1.2)
    wait_for(lambda: (folder / "mountains.png").exists(), "a click on the wedge to convert", timeout=30)
