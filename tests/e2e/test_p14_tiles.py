# SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""E14-25: Steward in tiled windows (P14-T34).

The window starts at the sizes a tiled window gets on common screens (half
and quarter of 1366 x 768 and of a 1080p laptop at 125 %, half of 1280 x 720)
and down to its minimum. At each, the window has that size, every control
in the toolbar lies inside it, and the parts that fold away have. A picture
of each goes to artifacts/tiles/ to look at.
"""

from pathlib import Path

import pytest

from harness.settings import steward
from harness.wait import wait_for

OUT = Path(__file__).resolve().parents[2] / "artifacts" / "tiles"

# (width, height): a full-HD half, a 1080p-at-125 % half and quarter, a
# 1366 x 768 half and quarter, a 1280 x 720 half, and the minimum.
SIZES = [(928, 1048), (736, 832), (736, 416), (651, 736), (651, 368), (608, 688), (480, 294)]


def toolbar_parts(app):
    toolbar = app.find_node("Main toolbar")
    found = []
    stack = [toolbar] if toolbar else []
    while stack:
        node = stack.pop()
        if node["showing"] and node.get("extents") and node["extents"][2] > 0 and node["name"]:
            found.append(node)
        stack.extend(node["children"])
    return found


@pytest.mark.screen("1920x1200")
def test_E14_25_tiled_windows(app_factory, home):
    OUT.mkdir(parents=True, exist_ok=True)
    app = app_factory()
    for width, height in SIZES:
        app.stop()
        steward(app, "set", "window-width", str(width))
        steward(app, "set", "window-height", str(height))
        steward(app, "set", "window-maximized", "false")
        app = app_factory()
        app.open_folder(home / "Documents")
        size = wait_for(lambda: (w := app.state()["window"]) and (w["width"], w["height"]) == (width, height) and w,
                        f"the window at {width} x {height}", 10)
        app.wait_idle()
        app.screenshot(OUT / f"{width}x{height}.png")

        names = {}
        for node in toolbar_parts(app):
            x, y, w, h = node["extents"]
            assert x >= 0 and x + w <= size["width"] + 1, f"{node['name']!r} outside a {width}-wide window: {node['extents']}"
            names[node["name"]] = node
        # What folds away has, and the rest is still there. The toolbar is
        # the window less the sidebar, or less its rail under 900.
        bar = width - (262 + 16 if width >= 900 else 58 + 16)
        assert ("Group by" in names) == (bar >= 820), sorted(names)
        assert ("Preview pane" in names) == (bar >= 640), sorted(names)
        assert ("Grid" in names) == (bar >= 560), sorted(names)
        for always in ("Back", "Main menu"):
            assert always in names, f"{always} missing at {width} x {height}: {sorted(names)}"
        # The smallest windows keep only navigation (P14-T40): Sort moves
        # into the main menu, the filter folds away, and the folder's name
        # is shown whole.
        assert ("Sort and size" in names) == (bar >= 460), sorted(names)
        assert ("Filter this folder" in names) == (bar >= 460), sorted(names)
        title = names.get("Documents")
        assert title and title["extents"][2] >= 80, f"the folder's name at {width} x {height}: {title}"
        # The rail's places stop above Computer at its foot.
        if width < 900:
            rail = app.find_node("Sidebar rail")
            computer = app.find_node("Computer", within="Sidebar rail")
            assert rail and computer, "the rail and its Computer button"
            assert computer["extents"][1] + computer["extents"][3] <= rail["extents"][1] + rail["extents"][3]
    # Only navigation: the main menu offers Sort and View, and Filter This
    # Folder opens the filter.
    # By the accessibility actions: the real pointer's coordinates assume the
    # window at the top left of a 1280 x 800 screen, and here it is not.
    app.a11y_click("Main menu", role="button")
    wait_for(lambda: app.find_node("Sort and View", role="menu item"), "Sort and View in the main menu")
    app.a11y_click("Filter This Folder…", role="menu item")
    field = wait_for(lambda: (n := app.find_node("Filter this folder")) and n["extents"][2] > 100 and n,
                     "the filter open")
    assert field["extents"][0] + field["extents"][2] <= 480 + 1, field
