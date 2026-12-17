# SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Phase 13: search by meaning, step 2 (P13-T05, ADR 0025).

Turning Plain-language search on also lets a small model, chosen for this
computer, find files by meaning. The computer's facts come from
STEWARD_MEANING_SPECS and the download from a local folder
(STEWARD_MEANING_SOURCE) with a stand-in model, so the tests need no
internet and no real model.
"""

import hashlib
import io
import json
import sqlite3
import tarfile

from harness.settings import SCHEMA, gsettings
from harness.wait import wait_for
from test_p13_search import plant, search

RUNTIME_MEMBER = "onnxruntime-linux-x64-1.31.1/lib/libonnxruntime.so.1.31.1"


def specs(tmp_path, **facts) -> str:
    path = tmp_path / "specs.json"
    path.write_text(json.dumps({"arch": "x86_64", "cores": 4, "avx2": True, "vnni": False,
                                "memory_gb": 8, "free_disk_gb": 50} | facts))
    return str(path)


def model_source(tmp_path) -> str:
    """A download folder for the Standard tier: the engine archive, a model
    and its tokenizer (stand-ins), their manifest, and the concepts the
    stand-in model knows."""
    folder = tmp_path / "source"
    folder.mkdir()
    archive = io.BytesIO()
    with tarfile.open(fileobj=archive, mode="w:gz") as tar:
        data = b"stand-in engine"
        info = tarfile.TarInfo(RUNTIME_MEMBER)
        info.size = len(data)
        tar.addfile(info, io.BytesIO(data))
    files = {
        "onnxruntime-linux-x64-1.31.1.tgz": archive.getvalue(),
        "e5-small.onnx": b"stand-in model " * 64,
        "e5-small.tokenizer.json": b"{}",
    }
    manifest = {}
    for name, data in files.items():
        (folder / name).write_bytes(data)
        manifest[name] = {"size": len(data), "sha256": hashlib.sha256(data).hexdigest()}
    (folder / "manifest.json").write_text(json.dumps(manifest))
    (folder / "concepts.json").write_text(json.dumps(
        {"tax": "money", "papers": "money", "income": "money", "statement": "money"}))
    return str(folder)


def open_optional(app) -> None:
    app.action("app.preferences")
    wait_for(lambda: app.state()["active_window"]["dialog"], "Preferences")
    app.a11y_click("Optional Features", role="button", within="Preferences pages")
    wait_for(lambda: app.find_node("Plain-language search", within="Preferences"),
             "the Optional Features page")


def line(app, words: str) -> str:
    """The Preferences line that contains `words`."""
    return wait_for(lambda: next((n for n in app.a11y_names() if words in n), None),
                    f"a line with {words!r}")


def meaning(app) -> dict:
    return app.index_status()["meaning"]


def test_E13_07_a_small_computer_keeps_the_word_rules(app_factory, home, tmp_path):
    app = app_factory(extra_env={"STEWARD_MEANING_SPECS": specs(tmp_path, cores=2, memory_gb=2)})
    app.wait_index_idle()
    assert app.state()["index"]["plan"] == "words:little-memory"

    # Preferences says so before anything is turned on, and offers no download.
    open_optional(app)
    said = line(app, "too little memory")
    assert "download" not in said.lower(), said

    app.a11y_click("Plain-language search", within="Preferences")
    wait_for(lambda: gsettings(app, "get", SCHEMA, "smart-search") == "true", "smart search on")
    state = wait_for(lambda: (m := meaning(app)) and m["state"] == "words" and m, "the verdict")
    assert state["tier"] == "words:little-memory", state
    assert not (home / ".local/share/steward/model").exists(), "nothing was downloaded"
    line(app, "too little memory")

    # The word rules still work.
    app.press("escape")
    wait_for(lambda: not app.state()["active_window"]["dialog"], "Preferences to close")
    plant(home / "Documents" / "e1307" / "report.pdf", 2000, 1)
    app.wait_index_idle()
    found = search(app, "pdf from last week", understood=True)
    assert "report.pdf" in [r["name"] for r in found["results"]], found["results"]
    assert found["meant"] == []


def test_E13_08_tax_papers_finds_the_income_statement(app_factory, home, tmp_path):
    folder = home / "Documents" / "e1308"
    plant(folder / "Income statement 2025.pdf", 40_000, 3)
    plant(folder / "Beach holiday.pdf", 40_000, 3)
    app = app_factory(extra_env={"STEWARD_MEANING_SPECS": specs(tmp_path),
                                 "STEWARD_MEANING_SOURCE": model_source(tmp_path)})
    app.wait_index_idle()
    assert app.state()["index"]["plan"] == "standard"

    # Off: Preferences names what turning it on would download.
    open_optional(app)
    said = line(app, "multilingual-e5-small")
    assert "MIT" in said and "MB" in said, said

    # On: it downloads, tests itself and reads the files' names.
    app.a11y_click("Plain-language search", within="Preferences")
    wait_for(lambda: meaning(app)["state"] == "ready", "the model ready", timeout=90)
    model = home / ".local/share/steward/model"
    for name in ("libonnxruntime.so.1.31.1", "e5-small.onnx", "e5-small.tokenizer.json"):
        assert (model / name).is_file(), name
    line(app, "Ready")
    app.press("escape")
    wait_for(lambda: not app.state()["active_window"]["dialog"], "Preferences to close")

    # No name contains "tax" or "papers": the statement is found by meaning.
    search(app, "tax papers")
    found = wait_for(lambda: (r := app.state()["search"]) and r["meant"] and r,
                     "the matches by meaning")
    names = [r["name"] for r in found["results"]]
    assert "Income statement 2025.pdf" in names, names
    assert "Beach holiday.pdf" not in names, names
    app.press("escape")
    wait_for(lambda: not app.state()["search"]["open"], "the overlay to close")

    # Off: the model and every stored vector go.
    gsettings(app, "set", SCHEMA, "smart-search", "false")
    wait_for(lambda: meaning(app)["state"] == "off", "the model off")
    wait_for(lambda: not model.exists(), "the model folder removed")
    with sqlite3.connect(f"file:{home / '.cache/steward/index.db'}?mode=ro", uri=True) as db:
        assert db.execute("SELECT count(*) FROM meaning").fetchone()[0] == 0
