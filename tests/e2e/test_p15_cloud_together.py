# SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Phase 15: a document two people work on (ADR 0028), against the fake Graph
server: locked for others while it is open here, waiting while someone else
has it, and one file, never two, when both changed it all the same."""

import json
import subprocess

import pytest
from gi.repository import GLib

from harness.fake_graph import FakeGraph
from harness.wait import wait_for
from test_p12_cloud import account_state, cloud
from test_p15_cloud_safety import again, apart, same, settled, synced, tree


DOCX = "application/vnd.openxmlformats-officedocument.wordprocessingml.document"


@pytest.fixture
def graph():
    fake = FakeGraph().start()
    yield fake
    fake.stop()


def status(app):
    return cloud(app)["accounts"][0]["status"]


def clash(app, root, graph, name="plan.docx"):
    """Both sides change the file at once."""
    with apart(app):
        graph.put(name, "Sara's")
        (root / name).write_text("mine, longer")
    wait_for(lambda: status(app)["clashes"] == [name], "settled", timeout=40)


@pytest.mark.parametrize("answer", ["mine", "theirs"])
def test_E15_22_both_changed_one_file_stays(app_factory, home, graph, answer):
    graph.put("plan.docx", "v1")
    app, root = synced(app_factory, home, graph)
    clash(app, root, graph)
    assert same(root, graph) == {"plan.docx": b"Sara's"}, "one file, OneDrive's version"
    assert graph.versions("plan.docx") == [b"v1", b"Sara's", b"mine, longer", b"Sara's"]
    app.action("win.cloud-clash", GLib.Variant("s", f"{root / 'plan.docx'}|{answer}"))
    wait_for(lambda: status(app)["clashes"] == [], "answered", timeout=20)
    settled(app, graph)
    kept = {"mine": b"mine, longer", "theirs": b"Sara's"}[answer]
    assert same(root, graph) == {"plan.docx": kept}
    assert set(graph.versions("plan.docx")) == {b"v1", b"Sara's", b"mine, longer"}, "every version still there"


def test_E15_23_without_a_history_the_version_from_here_stays_beside(app_factory, home, graph):
    graph.history = False
    graph.put("plan.docx", "v1")
    app, root = synced(app_factory, home, graph)
    with apart(app):
        graph.put("plan.docx", "Sara's")
        (root / "plan.docx").write_text("mine")
    wait_for(lambda: len(graph.files()) == 2, "both kept", timeout=40)
    files = same(root, graph)
    assert files.pop("plan.docx") == b"Sara's" and list(files.values()) == [b"mine"]


def test_E15_24_someone_saves_again_while_a_clash_is_settled(app_factory, home, graph):
    graph.put("plan.docx", "v1")
    app, root = synced(app_factory, home, graph)
    graph.before_upload = lambda: graph.put("plan.docx", "Sara's, again")
    clash(app, root, graph)
    assert same(root, graph) == {"plan.docx": b"Sara's, again"}
    assert b"mine, longer" in graph.versions("plan.docx") and b"Sara's" in graph.versions("plan.docx")


def test_E15_25_an_open_document_is_locked_for_others(app_factory, home, graph):
    graph.put("read.docx", "v1")
    graph.put("write.docx", "v1")
    app, root = synced(app_factory, home, graph)
    for name in ("read.docx", "write.docx"):
        (root / f".~lock.{name}#").write_text("me")
    wait_for(lambda: status(app)["locked"] == ["read.docx", "write.docx"], "locked", timeout=20)
    assert graph.lock_of("read.docx") == graph.lock_of("write.docx") == "me"
    (root / "write.docx").write_text("saved here")
    wait_for(lambda: graph.files()["write.docx"] == b"saved here", "sent while it is open", timeout=30)
    assert graph.lock_of("write.docx") == "me", "still open, still locked"
    for name in ("read.docx", "write.docx"):
        (root / f".~lock.{name}#").unlink()
    wait_for(lambda: status(app)["locked"] == [], "unlocked", timeout=30)
    assert graph.lock_of("read.docx") is None and graph.lock_of("write.docx") is None
    unlocked = [c[1].split("/")[-1] for c in graph.requests if c[1].endswith(("checkin", "discardCheckout"))]
    assert sorted(unlocked) == ["checkin", "discardCheckout"], "a new version only of the one that changed"
    settled(app, graph)
    assert same(root, graph) == {"read.docx": b"v1", "write.docx": b"saved here"}
    assert not status(app)["problems"] and not status(app)["clashes"]


@pytest.mark.parametrize("end", ["quit", "crash", "sign-out"])
def test_E15_26_no_lock_is_left_behind(app_factory, home, graph, end):
    graph.put("plan.docx", "v1")
    app, root = synced(app_factory, home, graph)
    lock = root / ".~lock.plan.docx#"
    lock.write_text("me")
    wait_for(lambda: status(app)["locked"] == ["plan.docx"], "locked", timeout=20)
    if end == "sign-out":
        app.action("win.cloud-signout", GLib.Variant("s", json.dumps({"id": "fake-user", "removeFiles": False})))
    elif end == "quit":  # logging out ends the service like this
        subprocess.run(["pkill", "-TERM", "-x", "steward-cloud"], check=True)
    else:
        subprocess.run(["pkill", "-KILL", "-x", "steward-cloud"], check=True)
        lock.unlink()
        again(app_factory, home, graph, app)
    wait_for(lambda: graph.lock_of("plan.docx") is None, "unlocked", timeout=30)


def test_E15_27_a_document_someone_else_uses_waits(app_factory, home, graph):
    graph.put("plan.docx", "v1")
    graph.put("other.txt", "v1")
    app, root = synced(app_factory, home, graph)
    graph.in_use("plan.docx")
    lock = root / ".~lock.plan.docx#"
    lock.write_text("me")
    wait_for(lambda: status(app)["inUse"] == ["plan.docx"], "said as soon as it is open", timeout=20)
    (root / "plan.docx").write_text("mine")
    lock.unlink()
    (root / "other.txt").write_text("v2")
    wait_for(lambda: graph.files()["other.txt"] == b"v2", "other files go on", timeout=30)
    settled(app, graph)
    assert status(app)["inUse"] == ["plan.docx"] and not status(app)["problems"]
    assert graph.files()["plan.docx"] == b"v1" and (root / "plan.docx").read_text() == "mine"
    graph.in_use("plan.docx", None)
    wait_for(lambda: graph.files()["plan.docx"] == b"mine", "sent once it is free", timeout=30)
    wait_for(lambda: status(app)["inUse"] == [], "nothing waits", timeout=20)
    assert set(tree(root)) == {"plan.docx", "other.txt"}, "no second file"


def test_E15_28_where_files_cannot_be_locked_nothing_else_changes(app_factory, home, graph):
    graph.no_locks = True
    graph.put("plan.docx", "v1")
    app, root = synced(app_factory, home, graph)
    (root / ".~lock.plan.docx#").write_text("me")
    (root / "plan.docx").write_text("mine")
    wait_for(lambda: graph.files()["plan.docx"] == b"mine", "sent", timeout=30)
    settled(app, graph, passes=3)
    asked = [c for c in graph.requests if c[1].endswith("checkout")]
    assert len(asked) == 1 and not status(app)["problems"] and not status(app)["inUse"]


def test_E15_29_offline_a_document_opens_read_only(app_factory, home, graph):
    graph.put("plan.docx", "v1")
    graph.put("notes.txt", "v1")
    apps = home.path / ".local" / "share" / "applications"
    apps.mkdir(parents=True, exist_ok=True)
    (apps / "office.desktop").write_text("[Desktop Entry]\nType=Application\nName=Office\nExec=/bin/true %U\n"
                                         f"MimeType=text/plain;{DOCX};\n")
    (home.path / ".config" / "mimeapps.list").write_text(
        f"[Default Applications]\ntext/plain=office.desktop\n{DOCX}=office.desktop\n")
    app, root = synced(app_factory, home, graph)
    app.open_folder(root)
    graph.offline = True
    app.action("win.cloud-sync-now", GLib.Variant("s", "fake-user"))
    wait_for(lambda: account_state(app) == "offline", "offline", timeout=60)

    def writable(name):
        return bool((root / name).stat().st_mode & 0o200)

    for name in ("notes.txt", "plan.docx"):
        app.select(name)
        app.action("win.open-selected")
    wait_for(lambda: not writable("plan.docx"), "read-only", timeout=20)
    # The file turns read-only just before the app hears so and says why.
    wait_for(lambda: "offline" in (app.state()["last_toast"] or ""), "the reason shown", timeout=20)
    assert writable("notes.txt"), "only documents"
    app.action("win.cloud-edit-anyway", GLib.Variant("s", str(root / "plan.docx")))
    wait_for(lambda: writable("plan.docx"), "after Edit Anyway", timeout=20)
    app.select("plan.docx")
    app.action("win.open-selected")
    wait_for(lambda: not writable("plan.docx"), "read-only again", timeout=20)
    graph.offline = False
    app.action("win.cloud-sync-now", GLib.Variant("s", "fake-user"))
    wait_for(lambda: writable("plan.docx"), "writable once online", timeout=60)
    assert same(root, graph) == {"plan.docx": b"v1", "notes.txt": b"v1"}
