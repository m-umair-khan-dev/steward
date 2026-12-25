# SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Phase 14: which folders the indexer watches (P14-T61).

Hidden folders are indexed but not watched. Folders past the watch limit
wait for room, and get watched once the limit is raised while Steward runs.
Deleted folders give their watches back.
"""

import shutil

from harness.wait import wait_for

BIG = "1048576\n"   # half of it, capped: 200,000 watches
SMALL = "512\n"     # half of it: 256 watches, the least Steward takes


def status(app):
    return app.index_status()


def rescan(app):
    app.indexer("Rescan")
    app.wait_index_idle(timeout=60)


def test_E14_30_the_indexer_watches_visible_folders_within_the_limit(app_factory, home):
    limit = home / "watch-limit"
    limit.write_text(BIG)
    app = app_factory(extra_env={"STEWARD_WATCH_LIMIT_FILE": str(limit)})
    app.wait_index_idle(timeout=60)
    first = wait_for(lambda: (s := status(app)) and not s["polling"] and s, "the first crawl")
    watching = first["watching"]
    entries = first["entries"]

    # A hidden tree is indexed but not watched; one visible folder made with
    # it is watched, which shows the watches were brought up to date.
    for i in range(20):
        (home / ".tool-cache" / f"part-{i}" / "inner").mkdir(parents=True)
    (home / "Documents" / "e14-30").mkdir()
    rescan(app)
    wait_for(lambda: status(app)["watching"] == watching + 1, "the visible folder watched")
    assert status(app)["entries"] >= entries + 41, "the hidden folders are indexed"

    # More folders than the limit allows: some wait, and a re-crawl timer runs.
    many = home / "Documents" / "e14-30-many"
    for i in range(300):
        (many / f"d{i:03}").mkdir(parents=True)
    limit.write_text(SMALL)
    rescan(app)
    small = wait_for(lambda: (s := status(app)) and s["polling"] and s, "folders waiting for room")
    # Watches already held stay; the new folders past the limit wait.
    assert small["waitingToWatch"] > 0
    assert small["watching"] < watching + 1 + 301

    # The limit goes up while Steward runs: every folder gets its watch.
    limit.write_text(BIG)
    rescan(app)
    wait_for(lambda: (s := status(app)) and not s["polling"] and s["waitingToWatch"] == 0,
             "no folder waiting")
    assert status(app)["watching"] == watching + 1 + 301  # e14-30, many and its 300

    # Deleted folders give their watches back.
    shutil.rmtree(many)
    rescan(app)
    wait_for(lambda: status(app)["watching"] == watching + 1, "the deleted folders' watches gone")
