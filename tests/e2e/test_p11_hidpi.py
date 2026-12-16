# SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Phase 11: as sharp as the screen (P11-T22).

On an ordinary screen thumbnails stay at the usual FreeDesktop "large"
size (256 px). On a high-DPI screen a card or the preview needs more device
pixels than that, so the bigger sizes (x-large 512, xx-large 1024) are made
and shown, the smaller one staying on screen until the bigger is ready.
QML reports the screen's pixel ratio through win.pixel-ratio.
"""

from gi.repository import GLib


def s(text: str) -> GLib.Variant:
    return GLib.Variant("s", text)


def test_E11_20_high_dpi_screens_get_bigger_thumbnails(app, home):
    folder = home / "Pictures" / "Holiday 2026"
    app.open_folder(folder)
    app.wait_for(lambda: (cards := app.folder()["cards"]) and all(c["thumbnail"] for c in cards),
                 "previews on every card", timeout=30)
    thumbs = app.state()["thumbnails"]
    assert thumbs["size"] == 256, "an ordinary screen keeps the usual size"
    assert thumbs["shown"] and set(thumbs["shown"]) == {256}

    # A 125% screen: medium cards and the preview need about 400 pixels.
    app.action("win.pixel-ratio", s("1.25"))
    app.wait_for(lambda: app.state()["thumbnails"]["size"] == 512, "x-large thumbnails at 125%")

    # A 200% screen: the biggest size, made for every card on screen.
    app.action("win.pixel-ratio", s("2"))
    app.wait_for(lambda: app.state()["thumbnails"]["size"] == 1024, "xx-large thumbnails at 200%")
    app.wait_for(lambda: (shown := app.state()["thumbnails"]["shown"]) and set(shown) == {1024},
                 "xx-large previews on every card", timeout=60)
    assert len(list((home / ".cache" / "thumbnails" / "xx-large").glob("*.png"))) >= 5

    # Back on an ordinary screen: the usual size is made again; the bigger
    # thumbnails already shown stay (they are only sharper).
    app.action("win.pixel-ratio", s("1"))
    app.wait_for(lambda: app.state()["thumbnails"]["size"] == 256, "the usual size again")
