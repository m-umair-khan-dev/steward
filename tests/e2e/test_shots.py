# SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Screenshots for the website and the AppStream metadata (P6-T11).

Marked `shots`: `make shots` runs only these and writes light and dark
captures to artifacts/shots/<name>-<theme>.png. The normal gate skips them;
they test nothing beyond the screens opening."""

import io
import os
import subprocess
import zipfile
from pathlib import Path

import pytest
from gi.repository import GLib
from harness import Home

# Captured at twice the window's size (SHOTS_SCALE, default 2): the same
# 1280 x 800 layout, drawn as a HiDPI screen draws it, so the pictures stay
# sharp on 1440p and 4K screens. The site serves a half-size copy to screens
# that do not need more (site/scripts/copy-shots.mjs).
SCALE = int(os.environ.get("SHOTS_SCALE", "2"))
pytestmark = [pytest.mark.shots, pytest.mark.screen(f"{1280 * SCALE}x{800 * SCALE}")]
HIDPI = {"QT_SCALE_FACTOR": str(SCALE)}

REPO = Path(__file__).resolve().parents[2]
OUT = Path(os.environ.get("SHOTS_DIR", REPO / "artifacts" / "shots"))
FIXTURE = REPO / "tests" / "data" / "sysinfo" / "fixture.json"


# Where the screenshots' home lives: the path bar shows the whole path, so a
# home under /tmp/pytest-of-dev/... would show in every capture. The e2e
# service mounts an empty folder here (docker/compose.desktop.yaml).
SHOTS_HOME = Path(os.environ.get("SHOTS_HOME", "/home/alex"))


@pytest.fixture
def home(fixture_source) -> Home:
    """The fixture home copied to SHOTS_HOME (planted times kept)."""
    source, times = fixture_source
    if not SHOTS_HOME.is_dir() or not os.access(SHOTS_HOME, os.W_OK):
        pytest.fail(f"{SHOTS_HOME} is not a writable folder; run through `make shots`")
    subprocess.run(["find", str(SHOTS_HOME), "-mindepth", "1", "-delete"], check=True)
    subprocess.run(["cp", "-a", "--sparse=always", f"{source}/.", str(SHOTS_HOME)], check=True)
    for rel, stamps in times.items():
        os.utime(SHOTS_HOME / rel, ns=stamps, follow_symlinks=False)
    copy = Home(SHOTS_HOME)
    _ = copy.manifest
    return copy


# The store's images show the window as the snap has it: without OneDrive
# (the snap does not carry the client yet). SHOTS_CLOUD=1 keeps it.
NO_CLOUD = {} if os.environ.get("SHOTS_CLOUD") else {"STEWARD_TEST_NO_CLOUD": "1"}


def s(text: str) -> GLib.Variant:
    return GLib.Variant("s", text)


def screens(app, home):
    """(name, how to get there) in the order the site shows them."""
    trip = home / "Documents" / "Holiday 2026.zip"
    def folder():
        app.open_folder(home / "Downloads")

    def tidy():
        app.open_folder(home / "Downloads")
        app.action("win.tidy")
        app.wait_for(lambda: app.state()["active_window"]["dialog"], "the Tidy plan")

    def clean():
        app.action("win.tool-open", s("clean"))
        app.wait_for(lambda: (c := app.state()["clean"]) and c["cards"] and not c["looking"], "Free Up Space", 60)

    def workspace():
        app.action("win.workspace-create", s("Taxes 2026"))
        app.wait_for(lambda: app.state()["workspace"]["open"], "a workspace")
        wid = app.state()["workspace"]["id"]
        for rel in ("Documents/Invoices", "Documents/Clients", "Documents/Taxes 2026", "Downloads/beach-sunset.jpg"):
            app.action("win.workspace-add", s(f"{wid}:{home / rel}"))
        app.wait_for(lambda: len(app.state()["workspace"]["items"] or []) == 4, "the items")

    def dual():
        app.open_folder(home / "Downloads")
        app.press("f3")
        app.action("win.pane-go", s(str(home / "Documents" / "Invoices")))
        app.wait_for(lambda: app.state()["pane"]["items"], "the right pane")

    def search():
        app.open_folder(home.path)
        app.press("ctrl+k")
        app.wait_for(lambda: app.state()["search"]["open"], "search")
        app.type_text("invo")
        app.wait_for(lambda: app.state()["search"]["ran"] == "invo", "results")

    def installed():
        app.action("win.tool-open", s("installed"))
        app.wait_for(lambda: (i := app.state()["installed"]) and i["loaded"] and not i["looking"], "Installed", 60)

    def about():
        app.action("win.tool-open", s("about"))
        app.wait_for(lambda: app.state()["about"]["loaded"], "About")

    # The 1.5 features (P11-T44 to P11-T51).
    def palette():
        app.open_folder(home / "Downloads")
        app.press("ctrl+p")
        app.wait_for(lambda: (app.state()["active_window"]["dialog"] or {}).get("type") == "palette", "the palette")
        # Typed once the field has the keyboard: the state says the palette
        # is open a moment before the window draws it.
        app.wait_for(lambda: (app.find_node("Command", within="Commands") or {}).get("focused"), "the field to take the keys")
        app.type_text("ti")
        app.wait_for(lambda: app.find_node("Tidy this folder", role="list item", within="Commands"), "the matches", 20)

    def columns():
        app.open_folder(home / "Documents")
        app.press("ctrl+3")
        app.wait_for(lambda: app.folder()["view_mode"] == "columns", "the column view")
        app.select("Invoices")
        app.wait_for(lambda: (app.folder().get("columns") or {}).get("peek"), "the Invoices column")

    def archive():
        buffer = io.BytesIO()
        with zipfile.ZipFile(buffer, "w") as z:
            for name in ("beach.jpg", "harbour.jpg", "sunset.jpg"):
                z.writestr(f"Photos/{name}", (home.path / "Pictures" / "Holiday 2026" / "IMG_4100.jpg").read_bytes())
            z.writestr("itinerary.pdf", (home / "Documents" / "Invoices" / "Invoice-0812.pdf").read_bytes())
            z.writestr("tickets/train.pdf", (home / "Documents" / "Invoices" / "Invoice-0701.pdf").read_bytes())
            z.writestr("notes.txt", "Pack sunscreen.\n")
        trip.write_bytes(buffer.getvalue())
        app.action("win.archive-open", s(str(trip)))
        app.wait_for(lambda: app.state()["tools"]["page"] == "archive", "the archive page")

    # The 1.16 features (P14-T63 to T73).
    def kinds():
        # Group by Kind with a kind opened in place (Preferences › Appearance
        # › Open kind folders in place, turned on here for the picture).
        from harness.settings import steward
        steward(app, "set", "ui-expand-kinds", "true")
        app.open_folder(home / "Downloads")
        # The column view stays on from the screen before: back to the grid.
        app.action("win.view-mode", s("grid"))
        app.wait_for(lambda: app.folder()["view_mode"] == "grid", "the grid")
        app.action("win.group-by", s("kind"))
        app.wait_for(lambda: app.folder()["group_by"] == "kind" and app.state()["flying"] == 0, "by kind", 10)
        kind = next(k for k in ("images", "documents", "archives", "pdfs")
                    if app.find_node({"images": "Images", "documents": "Documents", "archives": "Archives",
                                      "pdfs": "PDFs"}[k], role="list item"))
        app.action("win.open-kind", s(kind))
        app.wait_for(lambda: app.folder()["expanded_kind"] == kind, "a kind open in place")

    def appearance():
        # Downloads back to no grouping, as the later screens expect it.
        from harness.settings import steward
        app.open_folder(home / "Downloads")
        app.action("win.group-by", s("none"))
        app.wait_for(lambda: app.folder()["group_by"] == "none", "no grouping")
        steward(app, "set", "ui-expand-kinds", "false")
        app.open_folder(home.path)
        app.action("win.view-mode", s("grid"))
        app.wait_for(lambda: app.folder()["view_mode"] == "grid", "the grid")
        app.action("win.preferences-page", s("appearance"))
        app.wait_for(lambda: app.find_node("Show sizes on folders", within="Preferences"), "Appearance")

    def toolbar():
        app.open_folder(home.path)
        app.action("win.customize-toolbar")
        app.wait_for(lambda: (app.state()["active_window"]["dialog"] or {}).get("type") == "toolbar", "Customise Toolbar")

    def tags():
        # Last: its toast stays on screen a while. In Downloads, whose files
        # have coloured tiles, in the tab the tabs screen left open.
        app.open_folder(home / "Downloads")
        app.action("win.view-mode", s("grid"))
        app.wait_for(lambda: app.folder()["view_mode"] == "grid", "the grid")
        files = [n for n in app.folder()["items"] if not (home / "Downloads" / n).is_dir()]
        # The first row only, so the folder stays at its top.
        for colour, picked in (("red", files[0:2]), ("green", files[1:2]), ("blue", files[2:3]), ("purple", files[0:1])):
            app.select(*picked)
            app.wait_for(lambda: sorted(app.folder()["selection"]) == sorted(picked), "the files picked")
            app.action("win.tag", s(colour))
            app.wait_for(lambda: all(colour in (app.folder().get("tags") or {}).get(n, []) for n in picked), f"{colour} on")
        app.select(files[1])

    def tabs():
        # The column view stays on from before: each tab back to the grid.
        app.open_folder(home.path)
        app.action("win.view-mode", s("grid"))
        for count, folder in ((2, "Documents"), (3, "Pictures")):
            app.press("ctrl+t")
            app.wait_for(lambda: len(app.state()["tabs"]) == count, "a new tab")
            app.open_folder(home / folder)
            app.action("win.view-mode", s("grid"))
            app.wait_for(lambda: app.folder()["view_mode"] == "grid", "the grid")
            if count == 2:
                # Home pinned before the last tab: pinning narrows its tab
                # and the bar slides after it; opening a tab settles it.
                app.action("win.tab-pin", s("0"))
                app.wait_for(lambda: app.state()["tabs"][0]["pinned"], "Home pinned")

    return [("folder", folder), ("tidy", tidy), ("free-up-space", clean), ("workspace", workspace),
            ("dual-pane", dual), ("search", search), ("installed", installed), ("about", about),
            ("palette", palette), ("columns", columns), ("archive", archive),
            ("kinds", kinds), ("appearance", appearance), ("toolbar", toolbar),
            ("tabs", tabs), ("tags", tags)]


def settled(app):
    """A check that passes once every tab sits where it sat a moment ago."""
    last = {}

    def check():
        # No tab bar, nothing to slide: skip the dump, which a busy screen
        # (search results, an animation) can stretch past the timeout.
        if not app.state().get("tabs"):
            return True
        tabs = [n["extents"] for n in walk_tabs(app.a11y_tree())]  # one dump a look
        same = tabs == last.get("tabs")
        last["tabs"] = tabs
        return same
    return check


def walk_tabs(node):
    found = [node] if node["showing"] and node["role"] == "page tab" else []
    for child in node["children"]:
        found += walk_tabs(child)
    return found


@pytest.mark.parametrize("theme", ["light", "dark"])
def test_shots(app_factory, home, theme):
    OUT.mkdir(parents=True, exist_ok=True)
    app = app_factory(extra_env={"STEWARD_MOTION": "1", "STEWARD_FAKE_NOW": home.manifest["now"], **NO_CLOUD, **HIDPI,
                                 "STEWARD_SYSINFO_FIXTURE": str(FIXTURE)})
    app.action("app.color-scheme", s(theme))
    app.wait_for(lambda: app.state()["dark"] == (theme == "dark"), f"the {theme} style")
    for name, go in screens(app, home):
        go()
        app.wait_idle()
        # No message left over from an earlier screen (a toast shows for
        # four seconds), and the tab bar at rest after its slide.
        app.wait_for(lambda: app.find_node_role(("alert",)) is None, "earlier messages gone", 10)
        app.wait_for(settled(app), "the window at rest", 10)
        app.screenshot(OUT / f"{name}-{theme}.png")
        # Back to a plain window for the next screen.
        app.press("escape")
        app.action("win.tool-close")
        app.action("win.workspace-close")
        if app.state()["pane"]["open"]:
            app.press("f3")
        if app.state()["active_window"]["dialog"]:
            app.action("win.tidy-cancel")


@pytest.mark.parametrize("theme", ["light", "dark"])
def test_tip_shots(app_factory, home, theme):
    """Tips, on Group by Kind. Animations off, so the scene rests on the
    frame chosen to tell the tip (TipScene's stills) rather than wherever a
    running loop happened to be; a running scene also keeps the
    accessibility tree too busy to read."""
    OUT.mkdir(parents=True, exist_ok=True)
    app = app_factory(extra_env={"STEWARD_FAKE_NOW": home.manifest["now"], **NO_CLOUD, **HIDPI})
    app.action("app.color-scheme", s(theme))
    app.wait_for(lambda: app.state()["dark"] == (theme == "dark"), f"the {theme} style")
    app.open_folder(home.path)
    app.action("win.tips", s("kinds"))
    app.wait_for(lambda: (app.state()["active_window"]["dialog"] or {}).get("type") == "tips"
                 and app.state()["dialog_data"].get("current") == "kinds", "Tips on Group by Kind")
    app.wait_idle()
    app.screenshot(OUT / f"tips-{theme}.png")


def _aqua(app, palette):
    """Aqua Splash on, with `palette`, through Preferences like a person would."""
    from test_p11_sidebar import click_pref, reveal
    app.action("app.preferences")
    app.wait_for(lambda: app.state()["dialog"] == "preferences", "Preferences")
    app.a11y_click("Appearance", within="Preferences")
    reveal(app, "Use Aqua Splash")
    if app.state()["appearance"]["featured"] != "aqua-splash":
        click_pref(app, "Use Aqua Splash")
        app.wait_for(lambda: app.state()["appearance"]["featured"] == "aqua-splash", "Aqua Splash on")
    app.wait_for(lambda: "Surf & Turf" in app.a11y_names(), "the palettes")
    names = {"surf-turf": "Surf & Turf", "space": "A Place in Space", "medley": "A Treasured Medley",
             "destinations": "Destinations", "birds": "Birds of a Feather", "pool": "Pool Party"}
    click_pref(app, names[palette], role="radio button")
    app.wait_for(lambda: app.state()["appearance"]["palette"] == palette, palette)
    # The open card is taller than the page: show the palette list.
    reveal(app, "A Treasured Medley", role="radio button")


@pytest.mark.parametrize("theme,palettes", [("light", ["surf-turf", "pool"]), ("dark", ["space", "surf-turf"])])
def test_aqua_shots(app_factory, home, theme, palettes):
    """Aqua Splash (P11-T10) for the store and the site: the palette list,
    and the window in palettes (folders, file types, chips)."""
    OUT.mkdir(parents=True, exist_ok=True)
    app = app_factory(extra_env={"STEWARD_MOTION": "1", "STEWARD_FAKE_NOW": home.manifest["now"], **NO_CLOUD, **HIDPI,
                                 "STEWARD_SYSINFO_FIXTURE": str(FIXTURE)})
    app.action("app.color-scheme", s(theme))
    app.wait_for(lambda: app.state()["dark"] == (theme == "dark"), f"the {theme} style")
    for palette in palettes:
        _aqua(app, palette)
        app.wait_idle()
        app.screenshot(OUT / f"aqua-palettes-{palette}-{theme}.png")
        app.press("escape")
        app.wait_for(lambda: not app.state()["dialog"], "Preferences closed")
        app.open_folder(home / "Downloads")
        app.wait_idle()
        app.screenshot(OUT / f"aqua-folder-{palette}-{theme}.png")
