# SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Phase 4 end-to-end scenarios: Smart Downloads (DESIGN.md §10, Phase 4)."""

import os
from pathlib import Path

import pytest
from gi.repository import GLib

pytestmark = pytest.mark.p4

TITLE = "Tidy “Downloads”"


def s(text: str) -> GLib.Variant:
    return GLib.Variant("s", text)


def open_plan(app):
    app.press("ctrl+shift+o")
    app.wait_for(lambda: (d := app.state()["active_window"]["dialog"]) and d["type"] == "tidy", "the Tidy plan")
    return app.state()["tidy"]


def tidy_button(plan) -> str:
    """The plan's main button, which names how many files move (P14-T54)."""
    n = len(plan["moves"])
    return f"Tidy {n} File" if n == 1 else f"Tidy {n} Files"


def rel_moves(home, plan) -> list[tuple[str, str]]:
    return sorted((str(Path(m["from"]).relative_to(home.path)), str(Path(m["to"]).relative_to(home.path)))
                  for m in plan["moves"])


def manifest_moves(home, leave_out=()) -> list[tuple[str, str]]:
    return sorted((m["from"], m["to"]) for m in home.manifest["tidy"]["moves"]
                  if m["from"] not in leave_out)


def test_E4_01_the_plan(app, home):
    touched = "Downloads/Budget-Q4.ods"
    os.utime(home / touched, None)  # "a moment ago"
    app.open_folder(home / "Downloads")
    plan = open_plan(app)
    assert rel_moves(home, plan) == manifest_moves(home, leave_out=[touched])
    left = {item["name"]: item["reason"] for item in plan["left"]}
    for name in home.manifest["tidy"]["left"]:
        assert left[name] == "Downloading", name
    assert left["Budget-Q4.ods"] == "Recent"
    assert plan["folders_moved"] == 0, "no folder is listed"


def test_E4_02_cancel_changes_nothing(app, home):
    app.open_folder(home / "Downloads")
    before = home.snapshot("Downloads")
    open_plan(app)
    app.a11y_click("Cancel", role="button", within=TITLE)
    app.wait_for(lambda: app.state()["active_window"]["dialog"] is None, "the plan to close")
    app.wait_idle()
    assert home.snapshot("Downloads") == before


def test_E4_03_tidy_then_one_undo(app, home):
    app.open_folder(home / "Downloads")
    before = home.snapshot("Downloads")
    plan = open_plan(app)
    app.a11y_click(tidy_button(plan), role="button", within=TITLE)
    app.wait_idle()
    for move in home.manifest["tidy"]["moves"]:
        assert (home / move["to"]).exists(), move["to"]
        assert not (home / move["from"]).exists(), move["from"]
    moves = len(home.manifest["tidy"]["moves"])
    folders = len({Path(m["to"]).parent for m in home.manifest["tidy"]["moves"]})
    assert app.state()["last_toast"] == f"Tidied {moves} files into {folders} folders"

    app.press("ctrl+z")
    app.wait_idle()
    assert home.snapshot("Downloads") == before, "exactly as before, kind folders gone"


def test_E4_04_tidy_twice(app, home):
    app.open_folder(home / "Downloads")
    plan = open_plan(app)
    app.a11y_click(tidy_button(plan), role="button", within=TITLE)
    app.wait_idle()
    plan = open_plan(app)
    assert plan["moves"] == []
    app.a11y_click("Close", role="button", within=TITLE)


def test_E4_05_a_name_already_in_the_kind_folder(app, home):
    (home / "Downloads" / "PDFs").mkdir()
    (home / "Downloads" / "PDFs" / "Statement-0923.pdf").write_text("an older statement\n")
    original = (home / "Downloads" / "Statement-0923.pdf").read_bytes()
    app.open_folder(home / "Downloads")
    before = home.snapshot("Downloads")
    plan = open_plan(app)
    app.a11y_click(tidy_button(plan), role="button", within=TITLE)
    app.wait_idle()
    assert (home / "Downloads" / "PDFs" / "Statement-0923 (2).pdf").read_bytes() == original
    assert (home / "Downloads" / "PDFs" / "Statement-0923.pdf").read_text() == "an older statement\n"
    app.press("ctrl+z")
    app.wait_idle()
    assert home.snapshot("Downloads") == before


def _fake_dpkg_query(folder: Path, version: str) -> None:
    """A stand-in for dpkg-query (DESIGN.md §10.2): reports photo-tool installed."""
    folder.mkdir(exist_ok=True)
    script = folder / "dpkg-query"
    script.write_text(f"#!/bin/sh\necho \"$@\" >> {folder}/calls.log\necho 'installed {version}'\n")
    script.chmod(0o755)


def test_E4_06_installer_for_an_installed_app(session, home, app_factory, tmp_path):
    fake = tmp_path / "fake-bin"
    _fake_dpkg_query(fake, "3.2.0")
    app = app_factory(extra_env={"PATH": f"{fake}:{session.base_env()['PATH']}"})
    app.open_folder(home / "Downloads")
    found = app.wait_for(lambda: (d := app.state()["downloads"]) and d["installers"] is not None
                         and not d["computing"] and d, "the suggestions")
    calls = (fake / "calls.log").read_text() if (fake / "calls.log").exists() else "never called"
    assert found["installers"] == ["photo-tool_3.2.0_amd64.deb"], calls

    _fake_dpkg_query(fake, "3.1.0")  # an older version is installed
    app.action("win.reload")
    app.wait_for(lambda: (d := app.state()["downloads"]) and not d["computing"] and d["installers"] == [],
                 "the installer to no longer be suggested", timeout=15)


def test_E4_07_grouping_moves_nothing(app, home):
    app.open_folder(home / "Downloads")
    before = home.snapshot("Downloads")
    app.action("win.group-by", s("kind"))
    app.wait_for(lambda: app.folder()["group_by"] == "kind", "grouping by kind")
    app.action("win.group-by", s("none"))
    app.wait_for(lambda: app.folder()["group_by"] == "none", "no grouping")
    app.wait_idle()
    assert home.snapshot("Downloads") == before


def test_E4_08_another_folder_as_downloads(app, home):
    chosen = home / "Documents" / "Invoices"
    app.action("win.set-downloads", s(str(chosen)))
    app.wait_for(lambda: app.state()["downloads"]["folder"] == str(chosen), "the preference")
    entries = {e["key"]: e for e in app.state()["sidebar"]["entries"]}
    app.wait_for(lambda: {e["key"]: e for e in app.state()["sidebar"]["entries"]}["place:downloads"]["path"]
                 == str(chosen), "the sidebar's Downloads entry")
    del entries
    app.action("win.tidy-downloads")
    app.wait_for(lambda: (d := app.state()["active_window"]["dialog"]) and d["type"] == "tidy", "the Tidy plan")
    plan = app.state()["tidy"]
    assert plan["moves"] and all(Path(m["from"]).parent == chosen for m in plan["moves"])
    assert app.folder()["path"] == str(chosen)


# --- Tidy's safety checks (P14-T54) -----------------------------------------------------

def test_E4_16_links_and_open_files_stay_and_say_why(app, home):
    downloads = home / "Downloads"
    (downloads / "report-link.pdf").symlink_to(home / "Documents" / "Invoices")
    (downloads / "notes-link.txt").symlink_to("notes.txt")
    (downloads / ".~lock.export.csv#").write_text("me")
    app.open_folder(downloads)
    plan = open_plan(app)
    left = {item["name"]: item["reason"] for item in plan["left"]}
    assert left["report-link.pdf"] == "Link" and left["notes-link.txt"] == "Link"
    assert left["export.csv"] == "Open"
    moved = {Path(m["from"]).name for m in plan["moves"]}
    assert not moved & {"report-link.pdf", "notes-link.txt", "export.csv"}
    # Said on screen: the check in one line, and each reason once.
    names = app.a11y_names()
    assert any(n.startswith("Checked: ") for n in names), "the check is shown"
    app.a11y_click(next(n for n in names if n.startswith("Staying where they are")), within=TITLE)
    app.wait_for(lambda: "Links" in app.a11y_names() and "Open in another program" in app.a11y_names(),
                 "the reasons listed")
    app.action("win.tidy-cancel")


def test_E4_17_system_program_and_read_only_folders_are_not_sorted(app, home):
    def refused(folder):
        app.open_folder(folder)
        app.press("ctrl+shift+o")
        app.wait_for(lambda: (d := app.state()["active_window"]["dialog"]) and d["type"] == "tidy", "the Tidy dialog")
        why = app.state()["tidy"]["refused"]
        assert "Group by Kind" in app.a11y_names(), "the other way offered"
        assert not any(n.startswith("Tidy ") and n.endswith(("File", "Files")) for n in app.a11y_names())
        return why

    assert refused(Path("/usr/bin")) == "System"
    app.action("win.tidy-cancel")
    config = home / ".config" / "some-app"
    config.mkdir(parents=True, exist_ok=True)
    (config / "settings.ini").write_text("x")
    assert refused(config) == "Program"
    # Group by Kind instead: sorted on screen, nothing moved.
    before = sorted(p.name for p in config.iterdir())
    app.a11y_click("Group by Kind", role="button")
    app.wait_for(lambda: app.state()["active_window"]["dialog"] is None, "the dialog to close")
    app.wait_for(lambda: app.folder()["group_by"] == "kind", "grouped by kind")
    assert sorted(p.name for p in config.iterdir()) == before
    if os.geteuid() != 0:  # root may write anywhere
        locked = home / "Documents" / "Locked"
        locked.mkdir()
        (locked / "a.pdf").write_text("x")
        locked.chmod(0o555)
        try:
            assert refused(locked) == "ReadOnly"
            app.action("win.tidy-cancel")
        finally:
            locked.chmod(0o755)


def test_E4_18_a_project_warns_and_an_unticked_folder_stays(app, home):
    folder = home / "Documents" / "site-export"
    folder.mkdir()
    (folder / "package.json").write_text("{}")
    for name in ("logo.png", "banner.png", "notes.pdf", "brief.odt"):
        (folder / name).write_text("x")
        os.utime(folder / name, (1_700_000_000, 1_700_000_000))
    app.open_folder(folder)
    plan = open_plan(app)
    assert plan["project"], "the folder looks like a project"
    assert any(n.startswith("This looks like a software project") for n in app.a11y_names())
    # Untick Images: its files stay, the button counts the rest.
    app.a11y_click("Move files into Images", within="Tidy “site-export”")
    moving = len(plan["moves"]) - 2
    button = f"Tidy {moving} File" if moving == 1 else f"Tidy {moving} Files"
    app.wait_for(lambda: button in app.a11y_names(), "the count without Images")
    app.a11y_click(button, role="button", within="Tidy “site-export”")
    app.wait_for(lambda: not (folder / "notes.pdf").exists(), "the others moved")
    app.wait_idle()
    assert (folder / "logo.png").exists() and (folder / "banner.png").exists(), "Images stayed"
    assert not (folder / "Images").exists()
