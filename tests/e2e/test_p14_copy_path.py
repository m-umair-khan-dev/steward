# SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""E14-24: Copy as Path (P14-T31, discussion #91)."""

from harness.wait import wait_for


def test_E14_24_copy_as_path(app, home):
    downloads = home / "Downloads"
    app.open_folder(downloads)
    copied = lambda: app.state()["last_copied"]

    # From the item's menu, as the discussion asks.
    app.select("notes.txt")
    app.mouse_click("notes.txt", role="list item", button="right")
    wait_for(lambda: app.find_node_role(("menu", "popup menu")), "the menu")
    app.mouse_click("Copy as Path", role="menu item")
    wait_for(lambda: copied() == str(downloads / "notes.txt"), "the file's path copied")
    wait_for(lambda: app.state()["last_toast"] == "Copied the path", "the toast")

    # Several items with the shortcut: one path per line, in view order.
    app.select("notes.txt", "export.csv")
    app.press("ctrl+shift+c")
    want = sorted([str(downloads / "notes.txt"), str(downloads / "export.csv")])
    wait_for(lambda: sorted((copied() or "").split("\n")) == want, "both paths, one per line")
    wait_for(lambda: app.state()["last_toast"] == "Copied 2 paths", "the toast")
