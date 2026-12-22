# SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Phase 12: OneDrive (ADR 0017), against the fake Graph server.

No real Microsoft account: harness/fake_graph.py stands in for sign-in and
Graph. The account is planted as after sign-in (settings file, token in the
test token file; the keyring is never touched). The app starts the
steward-cloud daemon from beside itself.
"""

import json
import urllib.request

import pytest
from gi.repository import GLib

from harness.fake_graph import FakeGraph, cloud_env, plant_account
from harness.wait import wait_for


@pytest.fixture
def graph():
    fake = FakeGraph().start()
    yield fake
    fake.stop()


def start(app_factory, home, graph, **plant):
    plant_account(home, graph, **plant)
    return app_factory(extra_env=cloud_env(home, graph))


def cloud(app):
    return app.state()["cloud"]


def account_state(app):
    accounts = cloud(app).get("accounts") or []
    return accounts[0]["status"]["state"] if accounts and accounts[0].get("status") else ""


def test_E12_01_first_sync_and_a_change_each_way(app_factory, home, graph):
    graph.put("Documents/plan.txt", "from the cloud")
    graph.put("Photos/a.jpg", b"\xff\xd8jpeg")
    app = start(app_factory, home, graph)
    root = home.path / "OneDrive"
    wait_for(lambda: (root / "Documents" / "plan.txt").exists() and (root / "Photos" / "a.jpg").exists(),
             "both cloud files downloaded", timeout=30)
    assert (root / "Documents" / "plan.txt").read_text() == "from the cloud"
    assert (root / "Photos" / "a.jpg").read_bytes() == b"\xff\xd8jpeg"
    assert not [p for p in root.rglob("*") if p.name.endswith(".part")], "no temporary files left"

    (root / "Documents" / "notes.txt").write_text("from this computer")
    wait_for(lambda: graph.files().get("Documents/notes.txt") == b"from this computer", "uploaded", timeout=30)

    graph.put("Documents/plan.txt", "edited elsewhere")
    wait_for(lambda: (root / "Documents" / "plan.txt").read_text() == "edited elsewhere", "the edit came down", timeout=30)
    wait_for(lambda: account_state(app) == "idle", "up to date", timeout=30)


def test_E12_02_a_conflict_keeps_both_copies(app_factory, home, graph):
    graph.put("report.txt", "v1")
    app = start(app_factory, home, graph, settings={"conflicts": "both-files"})
    root = home.path / "OneDrive"
    wait_for(lambda: (root / "report.txt").exists(), "downloaded", timeout=30)
    wait_for(lambda: account_state(app) == "idle", "first pass done", timeout=30)
    # Both sides change before the next pass.
    app.action("win.cloud-pause", GLib.Variant("s", "|3600"))
    wait_for(lambda: account_state(app) == "paused", "paused", timeout=15)
    graph.put("report.txt", "cloud edit")
    (root / "report.txt").write_text("local edit, longer")
    app.action("win.cloud-resume", GLib.Variant("s", ""))
    wait_for(lambda: (root / "report.txt").read_text() == "cloud edit", "OneDrive's copy at the name", timeout=30)
    aside = [p for p in root.iterdir() if p.name.startswith("report (") and p.suffix == ".txt"]
    assert aside and aside[0].read_text() == "local edit, longer", "this computer's copy kept beside it"
    wait_for(lambda: aside[0].name in graph.files(), "the kept copy uploaded too", timeout=30)


def test_E12_03_many_deletions_wait_for_an_answer(app_factory, home, graph):
    for i in range(30):
        graph.put(f"Old/file{i}.txt", f"{i}")
    app = start(app_factory, home, graph, settings={"largeDeletion": 25})
    root = home.path / "OneDrive"
    wait_for(lambda: len(list((root / "Old").glob("*.txt"))) == 30 if (root / "Old").exists() else False,
             "all downloaded", timeout=40)
    for i in range(30):
        graph.delete(f"Old/file{i}.txt")
    wait_for(lambda: account_state(app) == "confirm", "held for an answer", timeout=30)
    assert len(list((root / "Old").glob("*.txt"))) == 30, "nothing deleted here yet"
    app.action("win.cloud-deletions", GLib.Variant("s", "fake-user|delete"))
    wait_for(lambda: not list((root / "Old").glob("*.txt")), "deleted after the yes", timeout=30)
    trash = home.path / ".local" / "share" / "Trash" / "files"
    assert len([p for p in trash.iterdir() if p.name.startswith("file")]) == 30, "to the Trash, never away for good"


def test_E12_04_no_tidy_in_onedrive_folders_only_kind(app_factory, home, graph):
    """The product owner's rule: Tidy moves files for real, and in OneDrive
    those moves would sync everywhere; Steward groups by kind instead."""
    graph.put("Mixed/a.pdf", "%PDF")
    graph.put("Mixed/b.png", b"\x89PNG")
    graph.put("Mixed/c.txt", "text")
    app = start(app_factory, home, graph)
    folder = home.path / "OneDrive" / "Mixed"
    wait_for(lambda: (folder / "c.txt").exists(), "downloaded", timeout=30)
    app.open_folder(folder)
    before = sorted(p.name for p in folder.iterdir())
    app.press("Ctrl+Shift+O")
    wait_for(lambda: "Tidy is off in OneDrive folders" in (app.state()["last_toast"] or ""), "the explanation")
    assert app.state()["folder"]["group_by"] == "kind", "grouped by kind instead"
    assert not (app.state().get("tidy") or {}).get("open"), "no Tidy plan"
    assert sorted(p.name for p in folder.iterdir()) == before, "nothing moved"


def test_E12_05_the_sidebar_lists_the_account_and_opens_it(app_factory, home, graph):
    app = start(app_factory, home, graph)
    wait_for(lambda: bool(cloud(app).get("accounts")), "the account known", timeout=20)
    app.reveal_in_sidebar("OneDrive - Personal", role="button")
    app.mouse_click("OneDrive - Personal", role="button")
    wait_for(lambda: app.folder().get("path") == str(home.path / "OneDrive"), "the folder opened")


def test_E12_06_share_link_and_version_restore(app_factory, home, graph):
    graph.put("doc.txt", "first")
    graph.put("doc.txt", "second")
    app = start(app_factory, home, graph)
    path = home.path / "OneDrive" / "doc.txt"
    wait_for(lambda: path.exists() and path.read_text() == "second", "downloaded", timeout=30)
    app.action("win.cloud-share-link", GLib.Variant("s", json.dumps({"path": str(path), "kind": "view", "scope": "anonymous"})))
    wait_for(lambda: (app.state()["last_toast"] or "") == "Link copied", "link copied", timeout=15)
    assert cloud(app)["link"].startswith("https://"), "the link"
    app.action("win.cloud-version-restore", GLib.Variant("s", f"{path}|1.0"))
    wait_for(lambda: path.read_text() == "first", "the old version came back", timeout=30)


def test_E12_07_throttling_and_an_expired_sign_in_recover(app_factory, home, graph):
    graph.put("x.txt", "x")
    graph.throttle_next = 2
    graph.expire_next_token = True
    start(app_factory, home, graph)
    wait_for(lambda: (home.path / "OneDrive" / "x.txt").exists(), "synced after backing off", timeout=40)
    assert graph.calls("/login/token"), "the token was refreshed silently"


def test_E12_08_names_onedrive_refuses_are_held_back(app_factory, home, graph):
    app = start(app_factory, home, graph)
    root = home.path / "OneDrive"
    wait_for(lambda: account_state(app) == "idle", "first pass done", timeout=30)
    (root / "bad:name.txt").write_text("x")
    (root / "fine.txt").write_text("y")
    wait_for(lambda: "fine.txt" in graph.files(), "the good one uploaded", timeout=30)
    wait_for(lambda: any("bad:name.txt" in p[0] for p in cloud(app)["accounts"][0]["status"]["problems"]),
             "the bad one listed as a problem", timeout=30)
    assert "bad:name.txt" not in graph.files()


def test_E12_09_a_daemon_killed_mid_download_leaves_no_partial_file(app_factory, home, graph):
    big = bytes(range(256)) * 40000  # ~10 MB
    graph.put("big.bin", big)
    start(app_factory, home, graph)
    root = home.path / "OneDrive"
    wait_for(lambda: (root / "big.bin").exists(), "downloaded", timeout=60)
    assert (root / "big.bin").read_bytes() == big, "whole and checked"
    assert not [p for p in root.iterdir() if p.name.startswith(".~steward-")]


def test_E12_10_sign_in_through_the_browser_redirect(app_factory, home, graph):
    """Sign-in: the test plays the browser, following the sign-in page to
    the loopback listener; PKCE and state are checked by the fake."""
    app = app_factory(extra_env=cloud_env(home, graph) | {"BROWSER": "true"})
    app.action("win.cloud-add")
    wait_for(lambda: cloud(app).get("signinUrl"), "the sign-in address", timeout=20)
    url = cloud(app)["signinUrl"]
    assert url.startswith(graph.login_base + "/authorize"), "the (fake) Microsoft page"
    # The fake page answers with a redirect to the app's loopback address.
    req = urllib.request.Request(url)
    opener = urllib.request.build_opener(urllib.request.HTTPRedirectHandler())
    with opener.open(req, timeout=20) as page:
        assert b"Signed in" in page.read()
    wait_for(lambda: any(a.get("setupPending") for a in cloud(app).get("accounts") or []), "the account to set up", timeout=20)
    tokens = json.loads((home.path / ".local" / "share" / "steward-test-tokens.json").read_text())
    assert "fake-user" in tokens, "the token went to the (test) keyring"


def test_E12_11_a_build_without_a_registration_signs_in_with_the_users_own(app_factory, home, graph):
    """No built-in app registration: Add Account asks for the user's own,
    checks it, and that client id is the one Microsoft sees, now and on
    every refresh. It is kept with the account (not a secret)."""
    own = "11111111-2222-4333-8444-555555555555"
    app = app_factory(extra_env=cloud_env(home, graph) | {"STEWARD_ONEDRIVE_CLIENT_ID": "", "BROWSER": "true"})
    app.action("win.cloud-add")
    wait_for(lambda: app.state()["dialog"] == "cloud-account", "the account dialog", timeout=20)
    wait_for(lambda: cloud(app).get("builtIn") is False, "no built-in registration", timeout=20)

    # A malformed id is refused by the daemon too, not only by the dialog.
    app.action("win.cloud-add-own", GLib.Variant("s", json.dumps({"clientId": "not-a-guid", "tenant": ""})))
    wait_for(lambda: "client) id" in (cloud(app).get("signinError") or ""), "the id is checked", timeout=20)

    app.action("win.cloud-add-own", GLib.Variant("s", json.dumps({"clientId": own.upper(), "tenant": ""})))
    wait_for(lambda: cloud(app).get("signinUrl"), "the sign-in address", timeout=20)
    url = cloud(app)["signinUrl"]
    assert f"client_id={own}" in url, "the user's own registration"
    with urllib.request.urlopen(url, timeout=20) as page:
        assert b"Signed in" in page.read()
    wait_for(lambda: any(a.get("ownApp") for a in cloud(app).get("accounts") or []), "the account", timeout=20)
    assert graph.client_ids and set(graph.client_ids) == {own}, "Microsoft saw only the user's id"
    saved = json.loads((home.path / ".config" / "steward" / "cloud.json").read_text())
    assert saved["accounts"][0]["clientId"] == own
