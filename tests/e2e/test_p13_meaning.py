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
import subprocess
import tarfile
from pathlib import Path

from harness.settings import SCHEMA, gsettings
from harness.wait import wait_for
from test_p11_sidebar import reveal
from test_p13_search import plant, search

RUNTIME_MEMBER = "onnxruntime-linux-x64-1.31.1/lib/libonnxruntime.so.1.31.1"


def specs(tmp_path, **facts) -> str:
    path = tmp_path / "specs.json"
    path.write_text(json.dumps({"arch": "x86_64", "cores": 4, "avx2": True, "vnni": False,
                                "memory_gb": 8, "free_disk_gb": 50} | facts))
    return str(path)


def model_source(tmp_path) -> str:
    """A download folder for the Standard tier: the engine archive, a model's
    graph and weights and the vocabulary (stand-ins), their manifest, and the
    concepts the stand-in model knows."""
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
        "e5-small-614241f.onnx": b"stand-in graph " * 8,
        "e5-small-614241f.weights": b"stand-in weights " * 64,
        "xlm-roberta-sentencepiece.model": b"stand-in vocabulary",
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


def test_E13_07_a_small_computer_gets_filters_and_may_still_choose_a_model(app_factory, home, tmp_path):
    app = app_factory(extra_env={"STEWARD_MEANING_SPECS": specs(tmp_path, cores=2, memory_gb=2),
                                 "STEWARD_MEANING_SOURCE": model_source(tmp_path)})
    app.wait_index_idle()
    assert app.state()["index"]["plan"] == "words:little-memory"

    # Preferences says so before anything is turned on, and offers no download.
    open_optional(app)
    said = line(app, "little memory")
    assert "download" not in said.lower(), said

    # On: filters only, nothing downloaded, and every choice is still there,
    # Light marked as heavy for this computer (P14-T39).
    app.a11y_click("Plain-language search", within="Preferences")
    wait_for(lambda: gsettings(app, "get", SCHEMA, "smart-search") == "true", "smart search on")
    state = wait_for(lambda: (m := meaning(app)) and m["state"] == "filters" and m, "the verdict")
    assert state["reason"] == "little-memory", state
    assert state["fits"]["light"] == "heavy", state
    assert not (home / ".local/share/steward/model").exists(), "nothing was downloaded"
    line(app, "little memory")
    for choice in ("Filters only", "Lightweight", "Standard", "Thorough"):
        assert app.find_node(choice, role="radio button", within="Preferences"), choice

    # The person may still choose a model: it downloads and runs.
    app.a11y_click("Lightweight", role="radio button", within="Preferences")
    wait_for(lambda: gsettings(app, "get", SCHEMA, "smart-search-model") == "'light'", "Light chosen")
    state = wait_for(lambda: (m := meaning(app)) and m["state"] == "ready" and m, "the model ready",
                     timeout=90)
    assert state["tier"] == "light", state

    # The word rules still work.
    app.press("escape")
    wait_for(lambda: not app.state()["active_window"]["dialog"], "Preferences to close")
    plant(home / "Documents" / "e1307" / "report.pdf", 2000, 1)
    app.wait_index_idle()
    found = search(app, "pdf from last week", understood=True)
    assert "report.pdf" in [r["name"] for r in found["results"]], found["results"]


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

    # On: it downloads, tests itself and reads the files' names. Files an
    # earlier version downloaded (one model file, a tokenizer.json) go.
    model = home / ".local/share/steward/model"
    model.mkdir(parents=True)
    for old in ("e5-small.onnx", "e5-small.tokenizer.json"):
        (model / old).write_bytes(b"from an earlier version")
    app.a11y_click("Plain-language search", within="Preferences")
    wait_for(lambda: meaning(app)["state"] == "ready", "the model ready", timeout=90)
    for name in ("libonnxruntime.so.1.31.1", "e5-small-614241f.onnx",
                 "e5-small-614241f.weights", "xlm-roberta-sentencepiece.model"):
        assert (model / name).is_file(), name
    for old in ("e5-small.onnx", "e5-small.tokenizer.json"):
        assert not (model / old).exists(), old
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

    # Filters only: the model stops, its files stay for a quick way back
    # (P14-T39), and Remove Download deletes them and every stored vector.
    open_optional(app)
    app.a11y_click("Filters only", role="radio button", within="Preferences")
    wait_for(lambda: meaning(app)["state"] == "filters", "filters only")
    assert (model / "e5-small-614241f.weights").is_file(), "the files stay"
    remove = line(app, "Remove Download")
    app.a11y_click(remove, role="button", within="Preferences")
    wait_for(lambda: not model.exists(), "the model folder removed")
    assert gsettings(app, "get", SCHEMA, "smart-search-model") == "'filters'"
    with sqlite3.connect(f"file:{home / '.cache/steward/index.db'}?mode=ro", uri=True) as db:
        assert db.execute("SELECT count(*) FROM meaning").fetchone()[0] == 0
    wait_for(lambda: not app.find_node(remove, role="button", within="Preferences"),
             "Remove Download gone")


def test_E13_17_a_slow_model_is_kept_and_offers_light(app_factory, home, tmp_path):
    """The self-test advises and never switches (ADR 0025, amended
    2026-12-18): a slow Standard model stays, Preferences says so and offers
    Light; turning the feature off deletes the model and its vectors."""
    plant(home / "Documents" / "e1317" / "Income statement 2025.pdf", 40_000, 3)
    app = app_factory(extra_env={"STEWARD_MEANING_SPECS": specs(tmp_path),
                                 "STEWARD_MEANING_SOURCE": model_source(tmp_path),
                                 "STEWARD_MEANING_SELFTEST_MS": "5000"})
    app.wait_index_idle()
    open_optional(app)
    app.a11y_click("Plain-language search", within="Preferences")
    state = wait_for(lambda: (m := meaning(app)) and m["state"] == "ready" and m, "the model ready",
                     timeout=90)
    assert state["tier"] == "standard" and state["slow"] is True, state
    line(app, "This model is slow on this computer")

    app.a11y_click("Switch to Lightweight", role="button", within="Preferences")
    state = wait_for(lambda: (m := meaning(app)) and m["state"] == "ready" and m.get("tier") == "light"
                     and m, "Light ready", timeout=90)
    assert gsettings(app, "get", SCHEMA, "smart-search-model") == "'light'"
    wait_for(lambda: not any("Lightweight reads faster" in n for n in app.a11y_names()),
             "the note for Standard gone")

    # Off: the model and every stored vector go.
    gsettings(app, "set", SCHEMA, "smart-search", "false")
    wait_for(lambda: meaning(app)["state"] == "off", "the model off")
    model = home / ".local/share/steward/model"
    wait_for(lambda: not model.exists(), "the model folder removed")
    with sqlite3.connect(f"file:{home / '.cache/steward/index.db'}?mode=ro", uri=True) as db:
        assert db.execute("SELECT count(*) FROM meaning").fetchone()[0] == 0


def vectors(home) -> dict[str, bool]:
    """Every indexed path, and whether the model has read it."""
    with sqlite3.connect(f"file:{home / '.cache/steward/index.db'}?mode=ro", uri=True) as db:
        return {path: read for path, read in db.execute(
            "SELECT e.path, m.entry_id IS NOT NULL FROM entry e"
            " LEFT JOIN meaning m ON m.entry_id = e.id")}


def indexer_pids() -> list[int]:
    found = subprocess.run(["pgrep", "-x", "steward-indexer"], capture_output=True, text=True)
    return [int(p) for p in found.stdout.split()]


def test_E14_59_search_by_meaning_reads_the_persons_files_not_software(app_factory, home, tmp_path):
    """P14-T90: the model leaves out installed software, code, caches and
    the folders the person lists in Preferences; search by name still has
    them. Every planted name means money to the stand-in model, so only the
    scope keeps the software out of the results."""
    own = home / "Documents" / "e1459"
    plant(own / "Income statement 2025.pdf", 40_000, 3)
    plant(own / "Beach holiday.pdf", 40_000, 3)
    software = [
        home / "miniconda3" / "pkgs" / "income-tax" / "income tax statement.txt",
        home / "Projects" / "site" / "node_modules" / "tax" / "income.txt",
        home / "Projects" / "tool" / "tax_statement.py",
        home / "Downloads" / "app" / "Cache" / "tax statement.txt",
    ]
    plant(home / "miniconda3" / "conda-meta" / "history", 100, 3)
    for path in software:
        plant(path, 100, 3)
    app = app_factory(extra_env={"STEWARD_MEANING_SPECS": specs(tmp_path),
                                 "STEWARD_MEANING_SOURCE": model_source(tmp_path)})
    app.wait_index_idle()
    open_optional(app)
    app.a11y_click("Plain-language search", within="Preferences")
    wait_for(lambda: meaning(app)["state"] == "ready", "the model ready", timeout=90)
    statement = str(own / "Income statement 2025.pdf")
    read = vectors(home)
    assert read[statement], "the person's file is read"
    for path in software:
        assert str(path) in read, f"{path} is in the index, for search by name"
        assert not read[str(path)], f"{path} is left out of search by meaning"
    assert not read[str(home / "miniconda3")], "the software folder itself too"

    # The list in Preferences: a folder left out loses its vectors. The field
    # sits below the model choices, so it is scrolled into view first, as a
    # person would; out of view, it is not showing.
    reveal(app, "Folder to leave out of search by meaning")
    app.a11y_focus("Folder to leave out of search by meaning", within="Preferences")
    # Typed with a trailing "/", as path completion leaves it: the list keeps
    # the folder itself.
    app.type_text("~/Documents/e1459/")
    app.press("return")
    wait_for(lambda: f"'{own}'" in gsettings(app, "get", SCHEMA, "smart-search-exclude"),
             "the folder, without the slash, in smart-search-exclude")
    line(app, str(own))
    wait_for(lambda: not vectors(home)[statement], "the statement's vector gone", timeout=30)
    app.press("escape")
    wait_for(lambda: not app.state()["active_window"]["dialog"], "Preferences to close")
    found = search(app, "income statement")
    assert "Income statement 2025.pdf" in [r["name"] for r in found["results"]], \
        "search by name still finds it"
    app.press("escape")
    wait_for(lambda: not app.state()["search"]["open"], "the overlay to close")

    # ...and taken off the list, it is read again and found by meaning.
    open_optional(app)
    reveal(app, f"Stop leaving out {own}")
    app.a11y_click(f"Stop leaving out {own}", within="Preferences")
    wait_for(lambda: gsettings(app, "get", SCHEMA, "smart-search-exclude") in ("@as []", "[]"),
             "the list empty")
    wait_for(lambda: vectors(home)[statement], "the statement read again", timeout=60)
    app.press("escape")
    wait_for(lambda: not app.state()["active_window"]["dialog"], "Preferences to close")
    search(app, "tax papers")
    found = wait_for(lambda: (r := app.state()["search"]) and r["meant"] and r,
                     "the matches by meaning")
    names = [r["name"] for r in found["results"]]
    assert "Income statement 2025.pdf" in names, names
    for path in software:
        assert path.name not in names, names


def test_E14_60_an_idle_model_leaves_memory_and_comes_back_for_a_search(app_factory, home, tmp_path):
    """P14-T91: with the reading done and no search for a while, the model
    leaves the indexer's memory; its vectors stay, and the next search loads
    it again and finds the file."""
    own = home / "Documents" / "e1460"
    plant(own / "Income statement 2025.pdf", 40_000, 3)
    plant(own / "Beach holiday.pdf", 40_000, 3)
    app = app_factory(extra_env={"STEWARD_MEANING_SPECS": specs(tmp_path),
                                 "STEWARD_MEANING_SOURCE": model_source(tmp_path),
                                 "STEWARD_MEANING_IDLE_S": "3"})
    app.wait_index_idle()
    open_optional(app)
    app.a11y_click("Plain-language search", within="Preferences")
    wait_for(lambda: meaning(app)["state"] == "ready", "the model ready", timeout=90)
    app.press("escape")
    wait_for(lambda: not app.state()["active_window"]["dialog"], "Preferences to close")

    wait_for(lambda: meaning(app).get("loaded") is False, "the model to leave memory", timeout=30)
    assert meaning(app)["state"] == "ready", "still ready: only the model left"

    search(app, "tax papers")
    found = wait_for(lambda: (r := app.state()["search"]) and r["meant"] and r,
                     "the matches by meaning", timeout=20)
    names = [r["name"] for r in found["results"]]
    # Only a loaded model can read the query, so the match shows it came
    # back (it may leave again 3 s later, so its state is not checked).
    assert "Income statement 2025.pdf" in names, names


def test_E14_61_the_indexer_runs_with_memory_settings_that_give_memory_back(app_factory, home):
    """P14-T92: the indexer starts itself again with glibc's memory settings
    (two arenas, large blocks straight from the kernel), so memory freed
    after reading goes back to the system. It still indexes."""
    plant(home / "Documents" / "e1461" / "Income statement 2025.pdf", 40_000, 3)
    app = app_factory()
    app.wait_index_idle()
    pids = indexer_pids()
    assert pids, "the indexer runs"
    for pid in pids:
        environ = Path(f"/proc/{pid}/environ").read_bytes().split(b"\0")
        tunables = next((v for v in environ if v.startswith(b"GLIBC_TUNABLES=")), b"")
        assert b"glibc.malloc.arena_max=2" in tunables, tunables
        assert b"STEWARD_MALLOC_TUNED=1" in environ
    found = search(app, "Income statement")
    assert "Income statement 2025.pdf" in [r["name"] for r in found["results"]]


def test_E14_62_search_reads_the_vectors_from_a_mapped_file(app_factory, home, tmp_path):
    """P14-T93: once read, the vectors are written beside the index and
    mapped, not copied into the indexer's memory; search finds through
    them, and turning the feature off deletes the file."""
    own = home / "Documents" / "e1462"
    plant(own / "Income statement 2025.pdf", 40_000, 3)
    plant(own / "Beach holiday.pdf", 40_000, 3)
    app = app_factory(extra_env={"STEWARD_MEANING_SPECS": specs(tmp_path),
                                 "STEWARD_MEANING_SOURCE": model_source(tmp_path)})
    app.wait_index_idle()
    open_optional(app)
    app.a11y_click("Plain-language search", within="Preferences")
    wait_for(lambda: meaning(app)["state"] == "ready", "the model ready", timeout=90)
    file = home / ".cache" / "steward" / "meaning-vectors.bin"
    wait_for(file.is_file, "the vectors' file")
    # "SVE2", the width, then whole records (an id and its numbers) that
    # only ever join the end (P14-T97).
    data = file.read_bytes()
    width = int.from_bytes(data[4:8], "little")
    assert data[:4] == b"SVE2" and width > 0
    assert (len(data) - 8) % (8 + width) == 0 and len(data) > 8, len(data)
    maps = "".join(Path(f"/proc/{pid}/maps").read_text() for pid in indexer_pids())
    assert str(file) in maps, "the indexer maps the file"
    app.press("escape")
    wait_for(lambda: not app.state()["active_window"]["dialog"], "Preferences to close")

    search(app, "tax papers")
    found = wait_for(lambda: (r := app.state()["search"]) and r["meant"] and r,
                     "the matches by meaning")
    assert "Income statement 2025.pdf" in [r["name"] for r in found["results"]]
    app.press("escape")
    wait_for(lambda: not app.state()["search"]["open"], "the overlay to close")

    open_optional(app)
    app.a11y_click("Plain-language search", within="Preferences")
    wait_for(lambda: meaning(app)["state"] == "off", "the feature off")
    wait_for(lambda: not file.exists(), "the vectors' file deleted")
