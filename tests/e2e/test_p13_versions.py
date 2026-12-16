# SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Phase 13: Previous versions (P13-T01 to T03, ADR 0019).

Earlier copies come from the snapshots the system keeps; Steward only reads
them. The fixture fakes a ZFS dataset: `STEWARD_SNAPSHOTS=zfs:<home>` makes
Steward look in `<home>/.zfs/snapshot/<name>/…`, as it would on a real
ZFS mount. Restore is one operations batch, so one Undo reverses it.
"""

import os

from gi.repository import GLib

from harness.settings import SCHEMA, gsettings
from harness.wait import wait_for

DAY = 24 * 3600
NOW = 1_790_000_000  # a fixed "now" for the planted times


def s(value: str) -> GLib.Variant:
    return GLib.Variant("s", value)






def dialog(app):
    return (app.state()["active_window"]["dialog"] or {}).get("type")


def plant(path, text: str, when: int) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text)
    os.utime(path, (when, when))


def zfs_app(app_factory, home):
    return app_factory(extra_env={"STEWARD_SNAPSHOTS": f"zfs:{home.path}"})


def versions_on(app):
    gsettings(app, "set", SCHEMA, "versions-enabled", "true")
    wait_for(lambda: gsettings(app, "get", SCHEMA, "versions-enabled") == "true", "versions on")


def open_properties(app, folder, name):
    app.open_folder(folder)
    wait_for(lambda: name in app.folder()["items"], f"{name} listed")
    app.select(name)
    wait_for(lambda: app.folder()["selection"] == [name], f"{name} selected")
    app.press("ctrl+i")
    wait_for(lambda: dialog(app) == "properties", "the Properties dialog")


def found(app):
    """The Versions data once the lookup has finished."""
    return wait_for(
        lambda: (v := app.state()["dialog_data"].get("versions")) and not v["looking"] and v,
        "the snapshots read",
    )


def test_E13_01_a_fresh_profile_has_every_optional_feature_off(app, home):
    for key in ("versions-enabled", "smart-search", "agents-enabled"):
        assert gsettings(app, "get", SCHEMA, key) == "false", f"{key} starts off"
    app.action("app.preferences")
    wait_for(lambda: app.state()["active_window"]["dialog"], "Preferences")
    app.a11y_click("Optional Features", role="button", within="Preferences pages")
    wait_for(lambda: app.find_node("Previous versions", within="Preferences"),
             "the Optional Features page")
    # The switch turns it on and off again.
    app.a11y_click("Previous versions", within="Preferences")
    wait_for(lambda: gsettings(app, "get", SCHEMA, "versions-enabled") == "true", "versions on")
    app.a11y_click("Previous versions", within="Preferences")
    wait_for(lambda: gsettings(app, "get", SCHEMA, "versions-enabled") == "false", "versions off")
    app.press("escape")
    wait_for(lambda: not app.state()["active_window"]["dialog"], "Preferences to close")

    plant(home / "Documents" / "note.txt", "x", NOW)
    open_properties(app, home / "Documents", "note.txt")
    assert app.state()["dialog_data"].get("versions") is None
    assert "Properties sections" not in app.a11y_names(), "no Versions tab"


def test_E13_02_versions_lists_earlier_copies_newest_first(app_factory, home):
    folder = home / "Documents" / "plans"
    current = folder / "plan.txt"
    plant(current, "today's plan", NOW)
    snap = home / ".zfs" / "snapshot"
    rel = current.relative_to(home.path)
    plant(snap / "daily-1" / rel, "first draft", NOW - 9 * DAY)
    plant(snap / "daily-2" / rel, "first draft", NOW - 9 * DAY)  # unchanged: shown once
    plant(snap / "daily-3" / rel, "second draft!", NOW - 3 * DAY)
    plant(snap / "daily-4" / rel, "today's plan", NOW)  # same as now: left out
    (snap / "daily-0").mkdir()  # taken before the file existed

    app = zfs_app(app_factory, home)
    versions_on(app)
    open_properties(app, folder, "plan.txt")
    data = found(app)
    assert data["kept"]
    assert [v["snapshot"] for v in data["list"]] == ["daily-3", "daily-1"], data
    assert data["list"][0]["size"] and data["list"][0]["modified"]

    app.a11y_click("Versions", role="button", within="Properties sections")
    wait_for(lambda: any(n.startswith("Restore the copy from") for n in app.a11y_names()),
             "the Versions tab with Restore buttons")
    assert sum(n.startswith("Open the copy from") for n in app.a11y_names()) == 2


def test_E13_03_restore_puts_the_old_copy_back_and_one_undo_reverses_it(app_factory, home):
    folder = home / "Documents" / "plans"
    current = folder / "plan.txt"
    plant(current, "newer text", NOW)
    old = home / ".zfs" / "snapshot" / "daily-1" / current.relative_to(home.path)
    plant(old, "older text", NOW - 5 * DAY)
    trash = home / ".local" / "share" / "Trash" / "files"
    before = sorted(p.name for p in trash.iterdir()) if trash.exists() else []

    app = zfs_app(app_factory, home)
    versions_on(app)
    open_properties(app, folder, "plan.txt")
    assert len(found(app)["list"]) == 1
    app.action("win.version-restore", s("0"))
    wait_for(lambda: current.read_text() == "older text", "the old copy back")
    assert old.read_text() == "older text", "the snapshot is only read"
    trashed = [p for p in trash.iterdir() if p.name not in before]
    assert [p.read_text() for p in trashed] == ["newer text"], "the newer one waits in the Trash"
    wait_for(lambda: "Brought back an earlier copy of “plan.txt”" in (app.state()["last_toast"] or ""),
             "the toast")
    # The current file is now the old copy: the list offers nothing new.
    wait_for(lambda: found(app)["list"] == [], "the list refreshed")

    app.action("win.undo")
    wait_for(lambda: current.read_text() == "newer text", "Undo brings the newer one back")
    # Undo never deletes: the restored copy goes to the Trash, as every
    # undone copy does; the newer file came out of it.
    added = wait_for(lambda: [p for p in trash.iterdir() if p.name not in before], "the Trash after Undo")
    assert [p.read_text() for p in added] == ["older text"], "only the restored copy is left there"


def test_E13_04_no_snapshots_explains_how_to_turn_them_on(app_factory, home):
    folder = home / "Documents"
    current = folder / "lonely.txt"
    plant(current, "only copy", NOW)
    listing = sorted(p.name for p in home.path.iterdir())

    app = zfs_app(app_factory, home)  # but no .zfs folder: nothing kept
    versions_on(app)
    open_properties(app, folder, "lonely.txt")
    data = found(app)
    assert not data["kept"] and data["list"] == []
    assert "snapshots" in data["help"]
    app.a11y_click("Versions", role="button", within="Properties sections")
    wait_for(lambda: "No snapshots on this disk" in app.a11y_names(), "the explanation")
    assert current.read_text() == "only copy"
    assert sorted(p.name for p in home.path.iterdir()) == listing, "nothing else changes"


def test_E13_05_versions_off_shows_no_tab(app_factory, home):
    folder = home / "Documents" / "plans"
    current = folder / "plan.txt"
    plant(current, "now", NOW)
    plant(home / ".zfs" / "snapshot" / "daily-1" / current.relative_to(home.path), "then", NOW - DAY)

    app = zfs_app(app_factory, home)
    assert gsettings(app, "get", SCHEMA, "versions-enabled") == "false"
    open_properties(app, folder, "plan.txt")
    assert app.state()["dialog_data"].get("versions") is None
    app.wait_idle()
    assert "Properties sections" not in app.a11y_names(), "no Versions tab"
    assert not any(n.startswith("Restore the copy from") for n in app.a11y_names())
