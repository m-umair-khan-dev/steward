# SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""A visual audit: screenshots of the screens the site's shots leave out
(menus, dialogs, list view, many tabs, an empty folder), in light and dark,
with a geometry check of each from the accessibility tree: controls outside
the window, buttons overlapping other controls, and unnamed controls.

    docker compose --project-directory . -f docker/compose.desktop.yaml run --rm e2e \\
        docker/scripts/run-e2e python3 tests/spikes/ui_audit.py

Writes artifacts/audit/<screen>-<theme>.png and artifacts/audit/report.json.
"""

import json
import subprocess
import sys
import tempfile
import traceback
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(REPO / "tests" / "e2e"))

from gi.repository import GLib  # noqa: E402

from harness import App, Home, Session, wait_for  # noqa: E402

OUT = REPO / "artifacts" / "audit"
OUT.mkdir(parents=True, exist_ok=True)
WIDTH, HEIGHT = 1280, 800
# AUDIT_ONLY=preferences,tab: only the screens whose names start so.
ONLY = [o for o in __import__("os").environ.get("AUDIT_ONLY", "").split(",") if o]
CONTROLS = {"push button", "toggle button", "check box", "radio button", "combo box", "text",
            "entry", "page tab", "menu item", "slider", "spin button", "link"}


def s(text: str) -> GLib.Variant:
    return GLib.Variant("s", text)


def walk(node, out):
    if node.get("showing") and node.get("extents"):
        out.append(node)
    for child in node.get("children", []):
        walk(child, out)
    return out


def geometry(app) -> list[str]:
    """Problems a person would see: off-window controls, overlapping
    buttons, unnamed controls."""
    nodes = [n for n in walk(app.a11y_tree(), []) if n["role"] in CONTROLS]
    problems = []
    for n in nodes:
        x, y, w, h = n["extents"]
        if w <= 0 or h <= 0:
            continue
        if x < -1 or y < -1 or x + w > WIDTH + 1 or y + h > HEIGHT + 1:
            problems.append(f"outside the window: {n['role']} {n.get('name')!r} at {n['extents']}")
        if not (n.get("name") or "").strip() and n["role"] in ("push button", "toggle button", "check box", "link"):
            problems.append(f"no name: {n['role']} at {n['extents']}")
    buttons = [n for n in nodes if n["role"] in ("push button", "toggle button", "page tab") and n["extents"][2] > 0]
    for i, a in enumerate(buttons):
        ax, ay, aw, ah = a["extents"]
        for b in buttons[i + 1:]:
            bx, by, bw, bh = b["extents"]
            ox = min(ax + aw, bx + bw) - max(ax, bx)
            oy = min(ay + ah, by + bh) - max(ay, by)
            if ox > 3 and oy > 3:
                inner = (ax >= bx and ay >= by and ax + aw <= bx + bw and ay + ah <= by + bh) or \
                        (bx >= ax and by >= ay and bx + bw <= ax + aw and by + bh <= ay + ah)
                if not inner:  # a button inside another (a close button on a tab) is by design
                    problems.append(f"overlap: {a['role']} {a.get('name')!r} {a['extents']} and "
                                    f"{b['role']} {b.get('name')!r} {b['extents']}")
    return problems


def settle(app):
    app.wait_idle()
    try:
        wait_for(lambda: app.find_node_role(("alert",)) is None, "messages gone", 6)
    except AssertionError:
        pass
    app.wait_idle()


def centre(app, name, role=None):
    node = wait_for(lambda: app.find_node(name, role=role), f"{name!r} on screen", 10)
    x, y, w, h = node["extents"]
    return x + w / 2, y + h / 2


def screens(app, home):
    def folder_grid():
        app.open_folder(home / "Downloads")

    def list_view():
        app.open_folder(home / "Downloads")
        app.action("win.view-mode", s("list"))

    def main_menu():
        app.action("win.view-mode", s("grid"))
        app.open_folder(home / "Documents")
        app.a11y_click("Main menu", role="push button")
        wait_for(lambda: app.find_node("Preferences", role="menu item") or app.find_node("Preferences"),
                 "the main menu", 10)

    def context_menu():
        app.open_folder(home / "Downloads")
        app.select("Invoice-0923.pdf")
        x, y = centre(app, "Invoice-0923.pdf")
        app.click_at(x, y, "right")
        wait_for(lambda: app.find_node_role(("menu item",)), "the item's menu", 10)

    def preferences():
        app.action("app.preferences")
        wait_for(lambda: app.find_node("Preferences"), "Preferences", 10)

    def software_update():
        app.action("win.update-check")
        wait_for(lambda: app.state()["dialog"] == "update", "Software Update", 10)

    def tips():
        app.action("win.tips", s(""))
        wait_for(lambda: app.find_node("Tips"), "Tips", 10)

    def whats_new():
        app.action("win.whats-new")
        wait_for(lambda: app.state()["dialog"], "What's New", 10)

    def properties():
        app.open_folder(home / "Downloads")
        app.select("Invoice-0923.pdf")
        app.action("win.properties")
        wait_for(lambda: app.find_node("Properties"), "Properties", 10)

    def shortcuts():
        app.action("win.show-help-overlay")
        wait_for(lambda: app.find_node("Keyboard Shortcuts"), "Keyboard Shortcuts", 10)

    def tab_nodes():
        found = []
        walk(app.a11y_tree(), found)
        return sorted((n for n in found if n.get("role") == "page tab"), key=lambda n: n["extents"][0])

    def point_at_tab(index):
        x, y, w, h = tab_nodes()[index]["extents"]
        app.point_at(x + w / 2, y + h / 2)
        return x, y, w, h

    def many_tabs():
        app.open_folder(home.path)
        for folder in ("Documents", "Downloads", "Pictures", "Music", "Videos", "Desktop", "Projects"):
            target = home / folder
            if not target.exists():
                target = home / "Documents"
            app.action("win.new-tab")
            wait_for(lambda: app.state()["tabs"], "a tab", 10)
            app.open_folder(target)
        app.action("win.tab-pin", s("0"))

    # The tab strip in its other states: a hovered tab with its close
    # button, a pinned tab's name on hover, both right-click menus, a long
    # name cut in the middle, and so many tabs that they shrink.
    def tab_hover():
        point_at_tab(3)

    def tab_pinned_tooltip():
        point_at_tab(0)
        try:  # the screenshot shows whether the name appeared; the tree may lag
            wait_for(lambda: app.find_node_role(("tool tip",)), "the pinned tab's name", 5)
        except Exception:  # noqa: BLE001
            report["tab-pinned-tooltip-note"] = ["no tool tip in the accessibility tree after 5 s"]

    def tab_menu():
        x, y, w, h = tab_nodes()[3]["extents"]
        app.click_at(x + w / 2, y + h / 2, button="right")
        wait_for(lambda: app.find_node("Move Tab to New Window"), "the tab menu", 5)

    def tab_pinned_menu():
        app.press("Escape")
        x, y, w, h = tab_nodes()[0]["extents"]
        app.click_at(x + w / 2, y + h / 2, button="right")
        wait_for(lambda: app.find_node("Unpin Tab"), "the pinned tab's menu", 5)

    def tab_long_name():
        app.press("Escape")
        long = home.path / "Quarterly reports, invoices and receipts for the Islamabad office (2026)"
        long.mkdir(exist_ok=True)
        app.action("win.new-tab")
        wait_for(lambda: len(app.state()["tabs"]) >= 9, "a ninth tab", 10)
        app.open_folder(long)

    def tabs_crowded():
        for _ in range(11):
            app.action("win.new-tab")
        wait_for(lambda: len(app.state()["tabs"]) >= 20, "twenty tabs", 10)
        app.point_at(WIDTH / 2, HEIGHT / 2)

    def tabs_back_to_one():
        for _ in range(40):
            tabs = app.state()["tabs"]
            if len(tabs) <= 1:
                break
            if tabs[0].get("pinned"):
                app.action("win.tab-pin", s("0"))
            app.action("win.tab-close", s(str(len(tabs) - 1)))
        wait_for(lambda: len(app.state()["tabs"]) <= 1, "one tab", 10)

    def empty_folder():
        tabs_back_to_one()
        app.open_folder(home / "Empty")

    def select_matching():
        app.open_folder(home / "Downloads")
        app.action("win.select-matching-ask")
        wait_for(lambda: app.find_node("Select Matching"), "Select Matching", 10)

    def rename():
        app.open_folder(home / "Downloads")
        app.select("Invoice-0923.pdf")
        app.action("win.rename")

    def search():
        app.open_folder(home.path)
        app.action("win.search")
        app.wait_idle()
        app.type_text("invoice") if hasattr(app, "type_text") else None

    return [("folder-grid", folder_grid), ("list-view", list_view), ("main-menu", main_menu),
            ("context-menu", context_menu), ("preferences", preferences), ("software-update", software_update),
            ("tips", tips), ("whats-new", whats_new), ("properties", properties), ("shortcuts", shortcuts),
            ("many-tabs", many_tabs), ("tab-hover", tab_hover), ("tab-pinned-tooltip", tab_pinned_tooltip),
            ("tab-menu", tab_menu), ("tab-pinned-menu", tab_pinned_menu), ("tab-long-name", tab_long_name),
            ("tabs-crowded", tabs_crowded), ("empty-folder", empty_folder), ("select-matching", select_matching),
            ("rename", rename), ("search", search)]


PAGES = [("general", "General"), ("appearance", "Appearance"), ("shortcuts", "Shortcuts"),
         ("shelf", "Shelf and Tray"), ("search", "Search and Index"), ("cloud", "Cloud"),
         ("optional", "Optional"), ("news", "What’s New")]


def preference_pages(app, theme):
    """Each Preferences page: its top, and further down when it scrolls."""
    dialog = wait_for(lambda: app.find_node("Preferences"), "Preferences", 10)
    dx, dy, dw, dh = dialog["extents"]
    for page, label in PAGES:
        key = f"preferences-{page}-{theme}"
        try:
            button = app.find_node(label, role="button", within="Preferences pages") \
                or app.find_node("Optional Features", role="button", within="Preferences pages")
            if button is None:
                report[key] = [f"no page button {label!r} (Cloud is left out where it is not supported)"]
                continue
            x, y, w, h = button["extents"]
            app.click_at(x + w / 2, y + h / 2)
            settle(app)
            app.screenshot(OUT / f"{key}.png")
            report[key] = geometry(app)
            before = (OUT / f"{key}.png").read_bytes()
            app.scroll_at(dx + dw / 2, dy + dh * 0.7, 12)
            settle(app)
            app.screenshot(OUT / f"{key}-scrolled.png")
            if (OUT / f"{key}-scrolled.png").read_bytes() == before:
                (OUT / f"{key}-scrolled.png").unlink()  # the page fits: nothing more to see
            else:
                report[f"{key}-scrolled"] = geometry(app)
            app.scroll_at(dx + dw / 2, dy + dh * 0.7, -40)
            settle(app)
        except Exception as error:  # noqa: BLE001
            report[key] = [f"could not capture: {error!r}"]
            traceback.print_exc()
        print(f"{key}: {len(report.get(key, []))} finding(s)", flush=True)


report = {}
with tempfile.TemporaryDirectory() as tmp:
    work = Path(tmp)
    subprocess.run([sys.executable, "-I", str(REPO / "docker/scripts/make-fixture-home"),
                    str(work / "home")], check=True, capture_output=True)
    home = Home(work / "home")
    (home.path / "Empty").mkdir(exist_ok=True)
    for theme in ("light", "dark"):
        session = Session(work / f"session-{theme}", home.path)
        session.start()
        app = App(session, home, extra_env={"STEWARD_MOTION": "1"})
        try:
            app.launch()
            app.dismiss_welcome() if hasattr(app, "dismiss_welcome") else None
            app.action("app.color-scheme", s(theme))
            wait_for(lambda: app.state()["dark"] == (theme == "dark"), f"the {theme} style", 10)
            for name, go in screens(app, home):
                if ONLY and not any(name.startswith(o) for o in ONLY):
                    continue
                key = f"{name}-{theme}"
                try:
                    go()
                    settle(app)
                    app.screenshot(OUT / f"{key}.png")
                    report[key] = geometry(app)
                    if name == "preferences":
                        preference_pages(app, theme)
                except Exception as error:  # noqa: BLE001 (a failed screen is reported, the rest go on)
                    report[key] = [f"could not capture: {error!r}"]
                    traceback.print_exc()
                    try:
                        app.screenshot(OUT / f"{key}-FAILED.png")
                    except Exception:  # noqa: BLE001
                        pass
                for _ in range(2):
                    app.press("escape")
                app.wait_idle()
                print(f"{key}: {len(report[key])} finding(s)", flush=True)
        finally:
            app.stop()
            session.stop()

(OUT / "report.json").write_text(json.dumps(report, indent=1, ensure_ascii=False))
print("audit written to", OUT)
