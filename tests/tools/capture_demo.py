# SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Captures the website's click-through demo from the real app (P6-T10).

    docker compose --project-directory . -f docker/compose.desktop.yaml run --rm e2e \\
        docker/scripts/run-e2e python3 tests/tools/capture_demo.py

Each state of the demo is the real window: Steward runs against the fixture
home and is driven to the state with its own actions; the state is
captured in light and dark, and every interactive control on screen is
read from the accessibility tree with its name and place. Controls that
lead to another captured state become links; the rest are named, so the
page can say what they do. Nothing here is drawn by hand, so the demo is
the UI as it is, and capturing again brings it up to date.

Writes site/public/demo/<state>-<theme>.webp and site/public/demo/demo.json.
"""

import json
import os
import subprocess
import sys
import tempfile
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(REPO / "tests" / "e2e"))

from gi.repository import GLib  # noqa: E402

from harness import App, Home, Session, wait_for  # noqa: E402

OUT = REPO / "site" / "public" / "demo"
SHOTS_HOME = Path(os.environ.get("SHOTS_HOME", "/home/alex"))
SHOTS = Path(tempfile.gettempdir()) / "steward-demo-shots"

# Roles a visitor can click or type into.
# Qt's accessibility names roles "button", not GTK's "push button".
INTERACTIVE = {"button", "push button", "toggle button", "check box", "radio button", "menu item", "list item",
               "page tab", "combo box", "entry", "text", "link", "table cell", "tree item", "slider",
               "spin button", "check menu item", "radio menu item", "push button menu"}


def s(text: str) -> GLib.Variant:
    return GLib.Variant("s", text)


def dialog(app):
    return (app.state()["active_window"]["dialog"] or {}).get("type")


def settle(app, seconds: float = 0.6) -> None:
    app.wait_idle()
    wait_for(lambda: True, "the window to settle", seconds)
    app.wait_idle()


# --- the states ------------------------------------------------------------------
# Each: title (shown above the demo), hint (what to try), how to get there
# from a fresh window on Home, and which controls lead where (by accessible
# name; the first match on screen wins). "back" is where Escape goes.

def folder(rel):
    def go(app, home):
        app.open_folder(home / rel if rel else home.path)
    return go


def then(*steps):
    def go(app, home):
        for step in steps:
            step(app, home)
    return go


def act(name, param=None):
    def go(app, home):
        app.action(name, s(param) if param is not None else None)
        app.wait_idle()
    return go


def pick(*names):
    def go(app, home):
        app.select(*names)
        app.wait_idle()
    return go


def until(what, test, timeout=10.0):
    def go(app, home):
        wait_for(lambda: test(app), what, timeout)
    return go


def press(name, role=None, within=None):
    """Press a control by its accessible name, as a screen reader would."""
    def go(app, home):
        app.a11y_click(name, role=role, within=within)
        app.wait_idle()
    return go


def into_view(name, x, y, bottom=760):
    """Turn the wheel over (x, y) until the control named `name` sits wholly
    above `bottom` (the status bar): a link the page outlines has to be seen."""
    def go(app, home):
        for _ in range(15):
            node = app.locate(name, "button")
            if node and node["extents"][1] + node["extents"][3] <= bottom:
                return
            app.scroll_at(x, y, 1)
            settle(app, 0.3)
        raise AssertionError(f"{name} did not scroll into view")
    return go


def prefs(page):
    # Straight to the page: with Preferences already open, it stays on the
    # page it had.
    return then(folder(""), act("win.preferences-page", page),
                until("Preferences", lambda a: dialog(a) is not None), lambda app, home: settle(app))


SIDEBAR = {"Home": "home", "Documents": "documents", "Downloads": "downloads", "Pictures": "pictures",
           "Desktop": "desktop", "Music": "music", "Videos": "videos", "Free Up Space": "clean",
           "Installed": "installed"}
PHOTOS = [f"IMG_{n}.jpg" for n in range(4100, 4105)]
# Each photo opens in Peek, and its ⋮ opens its properties (P14-T82).
PHOTO_LINKS = {**{name: f"peek-{name[4:8]}" for name in PHOTOS},
               **{f"More for {name}": f"props-{name[4:8]}" for name in PHOTOS}}
PREF_PAGES = {"General": "preferences", "Appearance": "appearance", "Shortcuts": "pref-shortcuts",
              "Shelf and Tray": "pref-shelf", "Search and Index": "pref-search",
              "Optional Features": "optional", "What’s New": "pref-news"}
# The colours on Preferences › Appearance; each one shows the page in it.
ACCENTS = {"Aubergine": "steward", "Blue": "blue", "Teal": "teal", "Green": "green", "Orange": "orange",
           "Rose": "rose", "Graphite": "graphite"}
ACCENT_LINKS = {label: ("appearance" if key == "steward" else f"accent-{key}") for label, key in ACCENTS.items()}
VIEWS = {"Grid": "documents", "List": "list", "Columns": "columns"}
COMMON = {**SIDEBAR, "Main menu": "menu"}
PREF_COMMON = {**PREF_PAGES, "Close": "home"}

def open_main_menu(app, home) -> None:
    """Click the menu button where the window shows it. Reading the whole
    accessibility tree to find it again can take a minute on a busy machine;
    the button does not move, so its place from the home screen will do."""
    MENU_BUTTON["open"] = True
    box = MENU_BUTTON.get("box")
    if box:
        app.click_at(box[0] + box[2] / 2, box[1] + box[3] / 2)
    else:
        app.mouse_click("Main menu", role="button")


MENU_BUTTON: dict = {}

STATES = {
    "home": dict(title="Your home folder", hint="Open a folder from the sidebar or the cards.",
                 go=folder(""), links={**COMMON, "Documents": "documents", "Pictures": "pictures",
                                       "Downloads": "downloads"}),
    "documents": dict(title="A folder as cards", hint="Try the list or column view at the top.",
                      go=folder("Documents"), back="home", links={**COMMON, **VIEWS}),
    "list": dict(title="List view", hint="Sizes and dates at a glance.", back="documents",
                 go=then(folder("Documents"), act("win.view-mode", "list")), links={**COMMON, **VIEWS}),
    "columns": dict(title="Column view", hint="Each folder in its own column.", back="documents",
                    go=then(folder("Documents"), act("win.view-mode", "columns")), links={**COMMON, **VIEWS}),
    "pictures": dict(title="Pictures", hint="Open the holiday photos.", back="home",
                     go=folder("Pictures"), links={**COMMON, "Holiday 2026": "holiday"}),
    "holiday": dict(title="Photos as thumbnails", hint="Click a photo to Peek at it, or ⋮ for its properties.",
                    back="pictures", go=folder("Pictures/Holiday 2026"),
                    links={**COMMON, **PHOTO_LINKS, "IMG_4100.jpg": "peek", "More for IMG_4101.jpg": "properties"}),
    "peek": dict(title="Peek", hint="Space opens and closes it.", back="holiday",
                 go=then(folder("Pictures/Holiday 2026"), pick("IMG_4100.jpg"), act("win.peek")),
                 links={"Close": "holiday"}),
    "properties": dict(title="Properties", hint="Everything about a file, in one place.", back="holiday",
                       go=then(folder("Pictures/Holiday 2026"), pick("IMG_4101.jpg"), act("win.properties")),
                       links={"Close": "holiday"}),
    "downloads": dict(title="A messy Downloads", hint="The side pane suggests a clean-up. Try Tidy Downloads.",
                      back="home", go=then(folder("Downloads"), act("win.toggle-preview"),
                                           into_view("Tidy Downloads…", 1150, 450)),
                      links={**COMMON, "Tidy Downloads…": "tidy", "Kind": "dl-kind", "Date": "dl-date",
                             "beach-sunset.jpg": "peek-beach", "Boarding-pass.pdf": "peek-pass"}),
    "tidy": dict(title="Tidy: the plan first", hint="Nothing moves until you say so.", back="downloads",
                 go=then(folder("Downloads"), act("win.tidy-downloads"),
                         until("the Tidy plan", lambda a: dialog(a) is not None)),
                 links={"Cancel": "downloads", "Close": "downloads"}),
    "dual": dict(title="Two panes", hint="F5 copies across, F6 moves.", back="tips",
                 go=then(folder(""), act("win.dual-pane")), links={**SIDEBAR, "Close Second Pane": "home"}),
    "palette": dict(title="Command palette", hint="Every command by name.", back="menu",
                    go=then(folder(""), act("win.palette")),
                    links={"Close": "home", "Preferences": "preferences", "Keyboard shortcuts": "pref-shortcuts"}),
    "menu": dict(title="The main menu", hint="Preferences, Tips and more.", back="home",
                 go=then(folder(""), open_main_menu, lambda app, home: settle(app)),
                 links={"Preferences": "preferences", "Tips": "tips", "Find a Command…": "palette",
                        "Main menu": "home", "Two Panes": "dual", "Keyboard Shortcuts": "pref-shortcuts",
                        "About Steward": "about"}),
    "tips": dict(title="Tips", hint="A short lesson for each feature.", back="menu",
                 go=then(folder(""), act("win.tips", "dual-pane")),
                 links={"Close": "home", "Split the Window": "dual", "Next tip": "tips-next"}),
    "preferences": dict(title="Preferences", hint="Make it yours; the optional features are here too.",
                        back="home", go=then(folder(""), act("app.preferences")),
                        links=PREF_COMMON),
    "optional": dict(title="Optional features", hint="Off until you turn them on.", back="preferences",
                     go=then(folder(""), act("win.optional-preferences")),
                     links=PREF_COMMON),
    # More of the window (P14-T82): every photo, more places, every
    # Preferences page and colour, so most of what you click does something.
    **{f"peek-{n}": dict(title="Peek", hint="Space opens and closes it.", back="holiday",
                         go=then(folder("Pictures/Holiday 2026"), pick(f"IMG_{n}.jpg"), act("win.peek")),
                         links={"Close": "holiday"}) for n in ("4101", "4102", "4103", "4104")},
    "props-4100": dict(title="Properties", hint="Everything about a file, in one place.", back="holiday",
                       go=then(folder("Pictures/Holiday 2026"), pick("IMG_4100.jpg"), act("win.properties")),
                       links={"Close": "holiday"}),
    **{f"props-{n}": dict(title="Properties", hint="Everything about a file, in one place.", back="holiday",
                          go=then(folder("Pictures/Holiday 2026"), pick(f"IMG_{n}.jpg"), act("win.properties")),
                          links={"Close": "holiday"}) for n in ("4102", "4103", "4104")},
    "peek-beach": dict(title="Peek", hint="A picture from Downloads, without opening an app.", back="downloads",
                       go=then(folder("Downloads"), pick("beach-sunset.jpg"), act("win.peek")),
                       links={"Close": "downloads"}),
    "peek-pass": dict(title="Peek at a PDF", hint="The first page, at a glance.", back="downloads",
                      go=then(folder("Downloads"), pick("Boarding-pass.pdf"), act("win.peek")),
                      links={"Close": "downloads"}),
    "dl-kind": dict(title="Grouped by kind", hint="Pictures, documents, installers: each in its own group.",
                    back="downloads", go=then(folder("Downloads"), act("win.group-by", "kind")),
                    links={**COMMON, "None": "downloads", "Date": "dl-date"}),
    "dl-date": dict(title="Grouped by date", hint="Today, this week, earlier.", back="downloads",
                    go=then(folder("Downloads"), act("win.group-by", "date")),
                    links={**COMMON, "None": "downloads", "Kind": "dl-kind"}),
    "desktop": dict(title="Desktop", hint="Every folder in the sidebar opens here.", back="home",
                    go=folder("Desktop"), links=COMMON),
    "music": dict(title="Music", hint="Every folder in the sidebar opens here.", back="home",
                  go=folder("Music"), links=COMMON),
    "videos": dict(title="Videos", hint="Videos get a frame from the film as their picture.", back="home",
                   go=folder("Videos"), links=COMMON),
    "clean": dict(title="Free Up Space", hint="What takes the room, and what can safely go.", back="home",
                  go=then(folder(""), act("win.tool-open", "clean")), links=COMMON),
    "installed": dict(title="Installed apps", hint="Every app on the computer, and what each one takes.",
                      back="home", go=then(folder(""), act("win.tool-open", "installed")), links=COMMON),
    "about": dict(title="About Steward", hint="The version, the licence and who made it.", back="menu",
                  go=then(folder(""), act("app.about")), links={"Close": "home"}),
    "tips-next": dict(title="Tips", hint="One lesson after another.", back="tips",
                      go=then(folder(""), act("win.tips", "dual-pane"), press("Next tip")),
                      links={"Close": "home", "Previous tip": "tips"}),
    "appearance": dict(title="Appearance", hint="Pick a colour, or the light or dark style.", back="preferences",
                       go=prefs("appearance"), links={**PREF_COMMON, **ACCENT_LINKS}),
    **{f"accent-{key}": dict(title=f"Appearance: {label}", hint="Every screen follows the colour you pick.",
                             back="appearance", go=then(prefs("appearance"), press(label, "radio button")),
                             links={**PREF_COMMON, **ACCENT_LINKS})
       for label, key in ACCENTS.items() if key != "steward"},
    "pref-shortcuts": dict(title="Shortcuts", hint="Every key, and the terminal and editor to open.",
                           back="preferences", go=prefs("shortcuts"), links=PREF_COMMON),
    "pref-shelf": dict(title="Shelf and Tray", hint="A place to gather files on their way somewhere.",
                       back="preferences", go=prefs("shelf"), links=PREF_COMMON),
    "pref-search": dict(title="Search and Index", hint="What search looks through, and what it leaves out.",
                        back="preferences", go=prefs("search"), links=PREF_COMMON),
    "pref-news": dict(title="What’s New", hint="The notes for every release.", back="preferences",
                      go=prefs("news"), links=PREF_COMMON),
}


def reset(app) -> None:
    # The main menu is a popup, not a dialog: the next state would be
    # captured with it still open over the window (it was, until 1.16).
    if MENU_BUTTON.pop("open", False):
        app.press("escape")
        # The pointer rests on the menu button after the click: its tooltip
        # would show in the next picture. Park it on the status bar.
        app.point_at(1270, 795)
        app.wait_idle()
    for _ in range(4):
        if dialog(app) is None:
            break
        app.press("escape")
        app.wait_idle()
    app.action("win.peek-close")
    app.action("win.search-close")
    app.action("win.tool-close")
    if (app.state().get("pane") or {}).get("open"):
        app.action("win.dual-pane")
    if ((app.state().get("preview") or {}).get("visible")):
        app.action("win.toggle-preview")
    app.action("win.view-mode", s("grid"))
    app.action("win.group-by", s("none"))
    # A colour picked for an accent-… screen goes back to Aubergine.
    if (app.state().get("appearance") or {}).get("accent") not in (None, "", "steward", "system"):
        app.action("app.preferences")
        wait_for(lambda: dialog(app) is not None, "Preferences", 10)
        app.action("win.preferences-page", s("appearance"))
        app.a11y_click("Aubergine", role="radio button")
        app.press("escape")
    app.wait_idle()


def hotspots(tree: dict, width: int, height: int) -> list[dict]:
    """Every showing, named control on screen, with its box in window
    coordinates. With a dialog open only the dialog's own controls count
    (the window behind is covered); with no dialog but a menu open, only
    the menu's. A closed popup menu can still report itself showing, so a
    dialog wins over a menu."""
    groups: dict[str, list[list[dict]]] = {"window": [[]], "dialog": [], "popup menu": []}

    def walk(node: dict, into: list[dict]) -> None:
        if node["role"] in ("dialog", "popup menu") and node["showing"] and node.get("extents"):
            into = []
            groups[node["role"]].append(into)
        box = node.get("extents")
        if (node["role"] in INTERACTIVE and node["name"] and node["showing"] and box
                and box[2] >= 6 and box[3] >= 6 and box[0] >= 0 and box[1] >= 0
                and box[0] < width - 6 and box[1] < height - 6):
            # A control running off an edge is clipped to what shows.
            w, h = min(box[2], width - box[0]), min(box[3], height - box[1])
            into.append({"name": node["name"], "role": node["role"], "box": [box[0], box[1], w, h],
                         "enabled": node["enabled"], "cut": w < box[2] * 0.8 or h < box[3] * 0.8})
        for child in node["children"]:
            walk(child, into)

    walk(tree, groups["window"][0])
    found = (groups["dialog"] or groups["popup menu"] or groups["window"])[-1]
    # Bigger first, so smaller controls inside them sit on top in the page.
    found.sort(key=lambda h: -(h["box"][2] * h["box"][3]))
    return found


# Captured at twice the window's size, as a HiDPI screen draws it
# (DEMO_SCALE, default 2): <state>-<theme>@2x.webp for Retina, 1440p and 4K
# screens, and <state>-<theme>.webp at the window's own size for the rest.
# The page picks one by how many pixels it draws the demo at (LiveDemo.astro).
SCALE = int(os.environ.get("DEMO_SCALE", "2"))


def webp(png: Path, dest: Path) -> None:
    from PIL import Image  # noqa: PLC0415
    picture = Image.open(png)
    if SCALE > 1:
        picture.save(dest.with_name(dest.stem + "@2x.webp"), "WEBP", quality=88, method=6)
        picture = picture.resize((picture.width // SCALE, picture.height // SCALE), Image.LANCZOS)
    picture.save(dest, "WEBP", quality=88, method=6)


def main() -> None:
    OUT.mkdir(parents=True, exist_ok=True)
    SHOTS.mkdir(parents=True, exist_ok=True)
    only = sys.argv[1:]
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as tmp:
        root = Path(tmp)
        # The home sits at /home/alex (an empty tmpfs the e2e service mounts
        # for screenshots), so the path bar reads like a real one.
        source = SHOTS_HOME if SHOTS_HOME.is_dir() and os.access(SHOTS_HOME, os.W_OK) else root / "home"
        subprocess.run(["find", str(source), "-mindepth", "1", "-delete"], check=False)
        subprocess.run([sys.executable, "-I", str(REPO / "docker/scripts/make-fixture-home"), str(source),
                        "--force"], check=True, capture_output=True)
        home = Home(source)
        session = Session(root / "session", home.path, f"{1280 * SCALE}x{800 * SCALE}")
        session.start()
        app = App(session, home, extra_env={"STEWARD_FAKE_NOW": home.manifest["now"],
                                            "STEWARD_NO_WELCOME": "1", "STEWARD_TEST_NO_CLOUD": "1",
                                            "QT_SCALE_FACTOR": str(SCALE)})
        doc = {"start": "home", "width": 0, "height": 0, "scale": SCALE, "states": {}}
        manifest = OUT / "demo.json"
        if only and manifest.exists():
            doc = json.loads(manifest.read_text())
        try:
            app.launch()
            app.dismiss_welcome()
            app.wait_index_idle(60)
            for sid, spec in STATES.items():
                if only and sid not in only:
                    continue
                # One slow accessibility read must not lose the whole run:
                # try a state twice, then skip it and say so.
                for attempt in (1, 2):
                    try:
                        reset(app)
                        app.open_folder(home.path)
                        spec["go"](app, home)
                        settle(app)
                        break
                    except Exception as error:  # noqa: BLE001
                        print(f"{sid}: attempt {attempt} failed: {error}", flush=True)
                else:
                    continue
                for theme in ("light", "dark"):
                    app.action("app.color-scheme", s(theme))
                    wait_for(lambda: app.state()["dark"] == (theme == "dark"), f"the {theme} style", 5)
                    settle(app, 0.4)
                    png = app.screenshot(SHOTS / f"{sid}-{theme}.png")
                    webp(png, OUT / f"{sid}-{theme}.webp")
                app.action("app.color-scheme", s("light"))
                settle(app, 0.3)
                from PIL import Image  # noqa: PLC0415
                # The controls' boxes are in the window's own pixels.
                width, height = (n // SCALE for n in Image.open(SHOTS / f"{sid}-light.png").size)
                doc["width"], doc["height"] = width, height
                try:
                    tree = app.a11y_tree()
                except Exception:  # noqa: BLE001
                    tree = app.a11y_tree()
                (REPO / "artifacts" / "demo-trees").mkdir(parents=True, exist_ok=True)
                (REPO / "artifacts" / "demo-trees" / f"{sid}.json").write_text(json.dumps(tree))
                spots = hotspots(tree, width, height)
                for spot in spots:
                    if spot["name"] == "Main menu" and not MENU_BUTTON:
                        MENU_BUTTON["box"] = spot["box"]
                links = spec.get("links", {})
                linked = set()
                for spot in spots:
                    target = links.get(spot["name"])
                    if target and target != sid and target in STATES:
                        spot["to"] = target
                        linked.add(spot["name"])
                doc["states"][sid] = {"title": spec["title"], "hint": spec["hint"],
                                      "back": spec.get("back"), "spots": spots}
                missing = sorted(set(links) - linked)
                # A link mostly off the edge cannot be seen in the picture:
                # Show me where would point at nothing (P14-T82).
                cut = sorted({sp["name"] for sp in spots if sp.get("to") and sp["cut"]})
                if cut:
                    print(f"{sid}: WARNING links cut off at the window's edge: {cut}", flush=True)
                for spot in spots:
                    spot.pop("cut", None)
                print(f"{sid}: {len(spots)} controls, linked {sorted(linked)}; not on screen: {missing}",
                      flush=True)
        finally:
            app.stop()
            session.stop()
    manifest.write_text(json.dumps(doc, ensure_ascii=False, separators=(",", ":")))
    print(f"wrote {manifest}")


if __name__ == "__main__":
    main()
