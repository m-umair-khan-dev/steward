# SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Phase 15: OneDrive never loses an edit, against the fake Graph server.

Each scenario changes both sides while syncing is paused, so the next pass
meets the two changes together, then checks what every version became.
"""

import contextlib
import itertools
import json
import os
import shutil
import subprocess
from pathlib import Path

import pytest
from gi.repository import GLib

from harness.fake_graph import FakeGraph, cloud_env
from harness.wait import wait_for
from test_p12_cloud import account_state, cloud, start


@pytest.fixture
def graph():
    fake = FakeGraph().start()
    yield fake
    fake.stop()


# The choice to keep a second file when both sides changed one.
TWO_FILES = {"conflicts": "both-files"}


def synced(app_factory, home, graph, **plant):
    """The app after its first pass, and the sync folder."""
    app = start(app_factory, home, graph, **plant)
    root = home.path / "OneDrive"
    wait_for(lambda: set(tree(root)) >= set(graph.files()), "everything downloaded", timeout=40)
    settled(app, graph)
    return app, root


def settled(app, graph, passes=2):
    """Idle again, with `passes` further looks at OneDrive that change nothing more."""
    def looks():
        return len([c for c in graph.requests if c[1].endswith("/root/delta")])
    at = looks()
    wait_for(lambda: looks() >= at + passes and account_state(app) == "idle", "settled", timeout=60)


@contextlib.contextmanager
def apart(app):
    """What happens inside meets in one pass afterwards."""
    app.action("win.cloud-pause", GLib.Variant("s", "|3600"))
    wait_for(lambda: account_state(app) == "paused", "paused", timeout=20)
    yield
    app.action("win.cloud-resume", GLib.Variant("s", ""))


def tree(root):
    """Every file and folder: path -> content (None for folders)."""
    return {str(p.relative_to(root)): None if p.is_dir() else p.read_bytes() for p in root.rglob("*")}


def same(root, graph):
    wait_for(lambda: tree(root) == graph.files(), "both sides the same", timeout=40)
    return graph.files()


def test_E15_01_an_edit_survives_a_rename_in_onedrive(app_factory, home, graph):
    graph.put("a.txt", "v1")
    app, root = synced(app_factory, home, graph)
    with apart(app):
        (root / "a.txt").write_text("edited here")
        graph.move("a.txt", "Papers/b.txt")
    assert same(root, graph) == {"Papers": None, "Papers/b.txt": b"edited here"}


def test_E15_02_renamed_and_edited_there_edited_here_keeps_both(app_factory, home, graph):
    graph.put("a.txt", "v1")
    app, root = synced(app_factory, home, graph, settings=TWO_FILES)
    with apart(app):
        (root / "a.txt").write_text("edited here")
        graph.move("a.txt", "b.txt")
        graph.put("b.txt", "edited there")
    wait_for(lambda: len(graph.files()) == 2, "the kept copy sent", timeout=40)
    files = same(root, graph)
    assert files.pop("b.txt") == b"edited there"
    assert list(files.values()) == [b"edited here"], "this computer's copy kept beside it"


def test_E15_03_renamed_here_edited_there(app_factory, home, graph):
    graph.put("only-renamed.txt", "v1")
    graph.put("edited-too.txt", "v1")
    app, root = synced(app_factory, home, graph)
    with apart(app):
        (root / "only-renamed.txt").rename(root / "one.txt")
        (root / "edited-too.txt").rename(root / "two.txt")
        (root / "two.txt").write_text("edited here")
        graph.put("only-renamed.txt", "edited there")
        graph.put("edited-too.txt", "edited there")
    # Both sides changed two.txt: one file stays, OneDrive's version current
    # and the edit from here in its history (ADR 0028).
    wait_for(lambda: b"edited here" in graph.versions("two.txt"), "the edit from here kept", timeout=40)
    settled(app, graph)
    assert same(root, graph) == {"one.txt": b"edited there", "two.txt": b"edited there"}, \
        "the edit follows the new name, and never written over the edit in OneDrive"


def test_E15_04_renamed_differently_on_both_sides(app_factory, home, graph):
    graph.put("a.txt", "v1")
    graph.put("Docs/in.txt", "v1")
    app, root = synced(app_factory, home, graph)
    with apart(app):
        (root / "a.txt").rename(root / "here.txt")
        (root / "here.txt").write_text("edited here")
        graph.move("a.txt", "there.txt")
        (root / "Docs").rename(root / "Docs here")
        (root / "Docs here" / "in.txt").write_text("edited here")
        graph.move("Docs", "Docs there")
    assert same(root, graph) == {
        "there.txt": b"edited here", "Docs there": None, "Docs there/in.txt": b"edited here"}


def test_E15_05_a_name_taken_by_an_unsynced_file_is_not_lost(app_factory, home, graph):
    graph.put("a.txt", "v1")
    app, root = synced(app_factory, home, graph)
    with apart(app):
        (root / "b.txt").write_text("new here")
        graph.move("a.txt", "b.txt")
    wait_for(lambda: len(graph.files()) == 2, "the new file sent too", timeout=40)
    files = same(root, graph)
    assert files.pop("b.txt") == b"v1"
    assert list(files.values()) == [b"new here"]
    assert not cloud(app)["accounts"][0]["status"]["problems"]


def test_E15_06_a_folder_that_cannot_be_read_keeps_its_files_in_onedrive(app_factory, home, graph):
    for i in range(5):
        graph.put(f"Private/f{i}.txt", f"{i}")
    app, root = synced(app_factory, home, graph)
    before = graph.files()
    folder = root / "Private"
    try:
        folder.chmod(0)
        (root / "poke.txt").write_text("x")
        wait_for(lambda: "poke.txt" in graph.files(), "a pass while it is unreadable", timeout=40)
        settled(app, graph)
        assert graph.files() == before | {"poke.txt": b"x"}
        problems = dict(cloud(app)["accounts"][0]["status"]["problems"])
        assert "cannot be read" in problems["Private"]
        graph.put("Private/f0.txt", "edited there")
        settled(app, graph)
    finally:
        folder.chmod(0o755)
    wait_for(lambda: (folder / "f0.txt").read_bytes() == b"edited there", "caught up afterwards", timeout=40)
    settled(app, graph)
    assert not cloud(app)["accounts"][0]["status"]["problems"]


def test_E15_07_an_emptied_sync_folder_asks_first(app_factory, home, graph):
    """As when the disk under it is not mounted: even a few files wait."""
    graph.put("a.txt", "a")
    graph.put("Docs/b.txt", "b")
    app, root = synced(app_factory, home, graph)
    before = graph.files()
    with apart(app):
        shutil.rmtree(root / "Docs")
        (root / "a.txt").unlink()
    wait_for(lambda: account_state(app) == "confirm", "held for an answer", timeout=30)
    assert graph.files() == before
    app.action("win.cloud-deletions", GLib.Variant("s", "fake-user|restore"))
    wait_for(lambda: tree(root) == before, "put back", timeout=40)
    assert graph.files() == before


def test_E15_08_a_folder_deleted_here_keeps_changes_made_in_onedrive(app_factory, home, graph):
    for name in ("edited", "same"):
        graph.put(f"Docs/{name}.txt", "v1")
    graph.put("keep.txt", "k")
    app, root = synced(app_factory, home, graph)
    with apart(app):
        shutil.rmtree(root / "Docs")
        graph.put("Docs/edited.txt", "edited there")
        graph.put("Docs/new.txt", "new there")
    wait_for(lambda: "Docs/same.txt" not in graph.files(), "the unchanged one deleted", timeout=40)
    assert same(root, graph) == {
        "keep.txt": b"k", "Docs": None, "Docs/edited.txt": b"edited there", "Docs/new.txt": b"new there"}


def test_E15_09_a_folder_deleted_in_onedrive_keeps_changes_made_here(app_factory, home, graph):
    for name in ("edited", "same", "moved"):
        graph.put(f"Docs/{name}.txt", "v1")
    graph.put("Old/moved out.txt", "v1")
    graph.put("Old/same.txt", "v1")
    app, root = synced(app_factory, home, graph)
    with apart(app):
        (root / "Docs" / "edited.txt").write_text("edited here")
        (root / "Docs" / "new.txt").write_text("new here")
        (root / "Docs" / "moved.txt").rename(root / "moved.txt")
        graph.delete("Docs")
        graph.move("Old/moved out.txt", "moved out.txt")
        graph.delete("Old")
    wait_for(lambda: not (root / "Docs" / "same.txt").exists() and not (root / "Old").exists(),
             "the unchanged ones deleted", timeout=40)
    assert same(root, graph) == {
        "Docs": None, "Docs/edited.txt": b"edited here", "Docs/new.txt": b"new here",
        "moved.txt": b"v1", "moved out.txt": b"v1"}


def test_E15_10_a_deleted_folder_counts_as_the_files_in_it(app_factory, home, graph):
    for folder in ("One", "Two"):
        for i in range(30):
            graph.put(f"{folder}/f{i}.txt", f"{i}")
    graph.put("keep.txt", "k")
    app, root = synced(app_factory, home, graph, settings={"largeDeletion": 25})
    before = graph.files()

    def status():
        return cloud(app)["accounts"][0]["status"]

    shutil.rmtree(root / "One")
    wait_for(lambda: status()["heldDeletions"] == [0, 30], "one folder held, as 30 files", timeout=40)
    assert "One/f7.txt" in status()["heldList"]
    # The answer is given for the first folder; a second is gone by then.
    with apart(app):
        shutil.rmtree(root / "Two")
        app.action("win.cloud-deletions", GLib.Variant("s", "fake-user|delete"))
    wait_for(lambda: status()["heldDeletions"] == [0, 60], "asked again for both", timeout=40)
    assert graph.files() == before, "nothing deleted on the old answer"
    app.action("win.cloud-deletions-ask", GLib.Variant("s", "fake-user"))
    app.action("win.cloud-deletions", GLib.Variant("s", "fake-user|delete"))
    wait_for(lambda: graph.files() == {"keep.txt": b"k"}, "deleted after the yes", timeout=40)


BIG = 25 * 1024 * 1024  # three pieces


def which(content, versions):
    """Which version each MB of `content` is from, e.g. "AAAB"."""
    mb = 1024 * 1024
    return "".join(next((name for name, v in versions.items() if v[i:i + mb] == content[i:i + mb]), "?")
                   for i in range(0, len(content), mb))


def test_E15_11_a_large_file_changed_while_it_is_sent_is_never_mixed(app_factory, home, graph):
    """OneDrive's copy is one version or the other, never pieces of both."""
    versions = {name: os.urandom(BIG) for name in "ABC"}
    app, root = synced(app_factory, home, graph)
    seen = []
    keep = graph._touch
    graph._touch = lambda item: (keep(item), seen.append(which(item.content, versions)) if item.name == "big.bin" else None)

    def pieces():
        return max((s["pieces"] for s in graph.sessions.values()), default=0)

    graph.piece_wait = 1.5
    (root / "big.bin").write_bytes(versions["A"])
    wait_for(lambda: pieces() >= 1, "one piece sent", timeout=40)
    (root / "big.bin").write_bytes(versions["B"])  # same size, while being sent
    wait_for(lambda: graph.files().get("big.bin") == versions["B"], "the second version arrived", timeout=60)
    settled(app, graph)
    # An existing file too, and an upload stopped half way.
    (root / "big.bin").write_bytes(versions["C"])
    wait_for(lambda: pieces() >= 1, "one piece of the third", timeout=40)
    with apart(app):
        (root / "big.bin").write_bytes(versions["A"])
    wait_for(lambda: graph.files().get("big.bin") == versions["A"], "the newest version arrived", timeout=60)
    settled(app, graph)
    assert set(tree(root)) == {"big.bin"} and set(graph.files()) == {"big.bin"}, "no extra copies"
    assert all(len(set(s)) <= 1 for s in seen), seen


def test_E15_12_a_name_taken_in_onedrive_meanwhile_is_not_overwritten(app_factory, home, graph):
    app, root = synced(app_factory, home, graph)
    for size, name in ((10, "small.txt"), (BIG, "large.bin")):
        mine, theirs = os.urandom(size), os.urandom(20)
        graph.before_upload = lambda: graph.put(name, theirs)
        (root / name).write_bytes(mine)
        wait_for(lambda: mine in graph.files().values() and theirs in graph.files().values(),
                 f"both copies of {name}", timeout=60)
        assert same(root, graph)[name] == theirs
        assert not next(i for i in graph.items.values() if i.name == name).versions, "never replaced"


def test_E15_13_a_lost_answer_makes_no_second_copy(app_factory, home, graph):
    graph.put("known.txt", "v1")
    app, root = synced(app_factory, home, graph)
    for name in ("new.txt", "known.txt"):
        graph.lose_next_answer = True
        (root / name).write_text(f"{name} from here")
        wait_for(lambda: graph.files().get(name) == f"{name} from here".encode(), "saved", timeout=40)
        settled(app, graph)
    assert same(root, graph) == {"new.txt": b"new.txt from here", "known.txt": b"known.txt from here"}


def test_E15_14_office_files_altered_by_sharepoint_make_no_copies(app_factory, home, graph):
    stamps = itertools.count()
    graph.alter = lambda name, body: body + b"<%d>" % next(stamps) if name.endswith(".docx") else body
    app, root = synced(app_factory, home, graph, kind="business")
    for text in ("first", "second, longer"):
        (root / "letter.docx").write_text(text)
        wait_for(lambda: (graph.files().get("letter.docx") or b"").startswith(text.encode()), "sent", timeout=40)
        settled(app, graph, passes=4)
        assert list(graph.files()) == ["letter.docx"] and list(tree(root)) == ["letter.docx"]
    assert next(stamps) == 2, "sent once each time"
    # An edit in OneDrive still comes down.
    graph.put("letter.docx", "edited there")
    wait_for(lambda: tree(root) == {"letter.docx": b"edited there"}, "downloaded", timeout=40)


def test_E15_15_a_damaged_upload_is_sent_again(app_factory, home, graph):
    damage = [b"#", b"", b""]
    graph.alter = lambda name, body: body + (damage.pop(0) if damage else b"")
    app, root = synced(app_factory, home, graph)
    (root / "photo.jpg").write_bytes(b"picture")
    wait_for(lambda: graph.files() == {"photo.jpg": b"picture"}, "whole in the end", timeout=40)
    settled(app, graph)
    assert tree(root) == {"photo.jpg": b"picture"}


def test_E15_16_turning_folder_backup_off_deletes_nothing_in_onedrive(app_factory, home, graph):
    graph.put("keep.txt", "k")
    app, root = synced(app_factory, home, graph)
    # Small folders: the fixture's hold hundreds of megabytes of build output.
    for name in ("Desktop", "Documents", "Pictures"):
        shutil.rmtree(home.path / name)
        (home.path / name).mkdir()
        (home.path / name / f"{name}.txt").write_text(name)
    documents = home.path / "Documents"
    (documents / "thesis.txt").write_text("years of work")

    def backup(on):
        app.action("win.cloud-setup", GLib.Variant("s", json.dumps({"id": "fake-user", "backupFolders": on})))
        wait_for(lambda: cloud(app)["accounts"][0]["backupFolders"] is on, f"backup {on}", timeout=30)

    backup(True)
    assert documents.is_symlink()
    wait_for(lambda: set(graph.files()) >= set(tree(root)), "all of it backed up", timeout=60)
    settled(app, graph)
    before = graph.files()
    assert before["Documents/thesis.txt"] == b"years of work"

    backup(False)
    assert not documents.is_symlink() and (documents / "thesis.txt").read_text() == "years of work"
    (root / "keep.txt").write_text("edited")
    wait_for(lambda: graph.files()["keep.txt"] == b"edited", "still syncing the rest", timeout=40)
    settled(app, graph)
    assert graph.files() == before | {"keep.txt": b"edited"}, "nothing deleted in OneDrive"
    assert account_state(app) == "idle", "and nothing to answer"
    assert not (root / "Documents").exists(), "nor downloaded a second time"

    # Backed up again: the two copies become one.
    (documents / "thesis.txt").write_text("one more year")
    backup(True)
    wait_for(lambda: b"one more year" in graph.files().values(), "sent", timeout=60)
    assert b"years of work" in graph.files().values(), "both versions kept"


def test_E15_17_pausing_stops_a_running_upload(app_factory, home, graph):
    app, root = synced(app_factory, home, graph)
    graph.piece_wait = 1.5
    (root / "big.bin").write_bytes(os.urandom(BIG * 2))
    wait_for(lambda: any(s["pieces"] for s in graph.sessions.values()), "one piece sent", timeout=40)
    app.action("win.cloud-pause", GLib.Variant("s", "|3600"))
    wait_for(lambda: account_state(app) == "paused", "paused", timeout=20)
    session = next(iter(graph.sessions.values()))
    assert session["pieces"] < 5, "stopped on the way"
    at = len(graph.requests)
    app.action("win.cloud-resume", GLib.Variant("s", ""))
    graph.piece_wait = 0
    wait_for(lambda: "big.bin" in graph.files(), "finished afterwards", timeout=40)
    assert not [c for c in graph.requests[at:] if c[1].endswith("createUploadSession")], "from where it stopped"


@pytest.mark.parametrize("name,lock", [("report.odt", ".~lock.report.odt#"), ("Report.docx", "~$port.docx")])
def test_E15_18_an_open_document_is_not_replaced(app_factory, home, graph, name, lock):
    """The program that has it open would save its older version over the newer one."""
    graph.put(name, "v1")
    graph.put("other.txt", "v1")
    app, root = synced(app_factory, home, graph, settings=TWO_FILES)

    def status():
        return cloud(app)["accounts"][0]["status"]

    (root / lock).write_text("me")
    graph.put(name, "v1, edited there")
    graph.put("other.txt", "v2")
    wait_for(lambda: status()["waiting"] == [name], "the newer version waits", timeout=40)
    wait_for(lambda: tree(root)["other.txt"] == b"v2", "other files go on", timeout=40)
    assert (root / name).read_text() == "v1" and not status()["problems"]
    # Saved by the program: neither version goes over the other.
    (root / name).write_text("v1, edited here at length")
    settled(app, graph)
    assert graph.files()[name] == b"v1, edited there"
    (root / lock).unlink()
    wait_for(lambda: len(graph.files()) == 3, "both versions after it is closed", timeout=40)
    files = same(root, graph)
    assert files.pop(name) == b"v1, edited there"
    assert b"v1, edited here at length" in files.values()
    wait_for(lambda: status()["waiting"] == [], "nothing waits", timeout=20)


def test_E15_19_a_lock_left_by_a_crash_holds_nothing_up(app_factory, home, graph):
    graph.put("report.odt", "v1")
    _, root = synced(app_factory, home, graph)
    lock = root / ".~lock.report.odt#"
    lock.write_text("me")
    os.utime(lock, (1_000_000_000, 1_000_000_000))  # from before this computer started
    graph.put("report.odt", "v2")
    wait_for(lambda: (root / "report.odt").read_text() == "v2", "downloaded", timeout=40)


def again(app_factory, home, graph, app, **plant):
    """The app and its daemon started anew after the daemon died."""
    app.stop()
    app = start(app_factory, home, graph, **plant)
    settled(app, graph)
    return app


CRASHES = {
    "download": lambda root, graph: graph.put("a.txt", "v2"),
    "upload": lambda root, graph: (root / "a.txt").write_text("edited here"),
    "folder": lambda root, graph: ((root / "New").mkdir(), (root / "New" / "n.txt").write_text("n")),
    "move-here": lambda root, graph: (graph.move("a.txt", "b.txt"), (root / "a.txt").write_text("edited here")),
    "move-there": lambda root, graph: ((root / "a.txt").rename(root / "b.txt"), (root / "b.txt").write_text("edited here")),
    "trash": lambda root, graph: graph.delete("Docs"),
    "delete": lambda root, graph: shutil.rmtree(root / "Docs"),
    "aside": lambda root, graph: (graph.put("a.txt", "edited there"), (root / "a.txt").write_text("edited here")),
    "history": lambda root, graph: (graph.put("a.txt", "edited there"), (root / "a.txt").write_text("edited here")),
}
AFTER = {
    "download": {"a.txt": b"v2"},
    "upload": {"a.txt": b"edited here"},
    "folder": {"a.txt": b"v1", "New": None, "New/n.txt": b"n"},
    "move-here": {"b.txt": b"edited here"},
    "move-there": {"b.txt": b"edited here"},
    "trash": {"a.txt": b"v1"},
    "delete": {"a.txt": b"v1"},
    "aside": {"a.txt": b"edited there", "aside": b"edited here"},
    "history": {"a.txt": b"edited there"},
}


@pytest.mark.parametrize("point", CRASHES)
def test_E15_20_a_crash_between_a_change_and_its_record(app_factory, home, graph, point):
    """The daemon dies right after making a change: nothing is lost or made twice."""
    crash = Path(cloud_env(home, graph)["STEWARD_CLOUD_CRASH_FILE"])
    graph.put("a.txt", "v1")
    graph.put("Docs/d.txt", "d")
    settings = TWO_FILES if point == "aside" else None
    app, root = synced(app_factory, home, graph, settings=settings)
    with apart(app):
        CRASHES[point](root, graph)
        crash.write_text(point)
    wait_for(lambda: not crash.exists(), "the daemon died there", timeout=40)
    app = again(app_factory, home, graph, app, settings=settings)
    files = same(root, graph)
    aside = [name for name in files if "(" in name]
    assert len(aside) == (point == "aside"), files
    if aside:
        files["aside"] = files.pop(aside[0])
    if point == "history":
        assert b"edited here" in graph.versions("a.txt")
    if point not in ("trash", "delete"):
        assert files.pop("Docs/d.txt") == b"d" and files.pop("Docs", 0) is None
    assert files == AFTER[point]
    assert not cloud(app)["accounts"][0]["status"]["problems"]


def daemons() -> set[str]:
    done = subprocess.run(["pgrep", "-x", "steward-cloud"], capture_output=True, text=True)
    return set(done.stdout.split())


def test_E15_30_the_client_comes_back_while_the_window_stays_open(app_factory, home, graph):
    """The daemon dies with the window open (or was still leaving when the
    window started): the window starts it again, and syncing goes on."""
    graph.put("a.txt", "v1")
    app, root = synced(app_factory, home, graph)
    before = daemons()
    assert before, "the daemon runs"
    subprocess.run(["pkill", "-9", "-x", "steward-cloud"], check=True)
    wait_for(lambda: daemons() and not daemons() & before, "a new daemon", timeout=20)
    (root / "b.txt").write_text("made after")
    assert same(root, graph) == {"a.txt": b"v1", "b.txt": b"made after"}
    assert app.running()


def test_E15_21_an_upload_goes_on_after_the_daemon_dies(app_factory, home, graph):
    app, root = synced(app_factory, home, graph)
    graph.piece_wait = 1.5
    content = os.urandom(BIG * 2)
    (root / "big.bin").write_bytes(content)
    wait_for(lambda: any(s["pieces"] >= 2 for s in graph.sessions.values()), "two pieces sent", timeout=40)
    subprocess.run(["pkill", "-9", "-x", "steward-cloud"], check=True)
    graph.piece_wait = 0
    at = len(graph.requests)
    again(app_factory, home, graph, app)
    assert same(root, graph) == {"big.bin": content}
    assert not [c for c in graph.requests[at:] if c[1].endswith("createUploadSession")], "from where it stopped"
