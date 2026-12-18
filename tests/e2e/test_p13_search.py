# SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Phase 13: plain-language search, step 1 (P13-T04, ADR 0019).

With Plain-language search on, "pdf from last week bigger than 1 MB" is
read as filters on this computer, with no model. Off (the default), the
same words are searched as a name, as before.
"""

import json
import os
import time

from harness.settings import SCHEMA, gsettings

DAY = 24 * 3600
MB = 1_000_000




def plant(path, size: int, age_days: float) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    with open(path, "wb") as f:
        f.write(b"%PDF-1.4\n" if path.suffix == ".pdf" else b"text\n")
        f.truncate(size)
    when = time.time() - age_days * DAY
    os.utime(path, (when, when))


def search(app, query: str, understood: bool = False) -> dict:
    """Types `query` and waits for its results (and, with `understood`, for
    the plain-language reading: an earlier run of the same words may still
    be in the state)."""
    if not app.state()["search"]["open"]:
        app.press("ctrl+k")
        app.wait_for(lambda: app.state()["search"]["open"], "the search overlay")
        app.wait_idle()
    app.press("ctrl+a")  # replace an earlier query
    app.type_text(query)
    return app.wait_for(lambda: (r := app.state()["search"]) and r["ran"] == query
                        and (bool(r["understood"]) or not understood) and r,
                        f"results for {query!r}")


def test_E13_06_pdf_from_last_week_bigger_than_1_mb(app_factory, home, tmp_path):
    folder = home / "Documents" / "e1306"
    plant(folder / "quarter-report.pdf", 2 * MB, 2)  # the one asked for
    plant(folder / "small-note.pdf", 10_000, 1)  # too small
    plant(folder / "old-contract.pdf", 3 * MB, 40)  # too old
    plant(folder / "big-log.txt", 5 * MB, 1)  # not a PDF
    query = "pdf from last week bigger than 1 MB"

    # The word rules only: a small computer, so no search model is fetched
    # and no match by meaning joins the results (E13-07 and E13-08 test it).
    facts = tmp_path / "specs.json"
    facts.write_text(json.dumps({"arch": "x86_64", "cores": 2, "avx2": True, "vnni": False,
                                 "memory_gb": 2, "free_disk_gb": 50}))
    app = app_factory(extra_env={"STEWARD_MEANING_SPECS": str(facts)})
    app.wait_index_idle()

    # Off (the default): the words are a name, and no file is called that.
    assert gsettings(app, "get", SCHEMA, "smart-search") == "false"
    off = search(app, query)
    assert off["understood"] == []
    assert off["results"] == []
    app.press("escape")
    app.wait_for(lambda: not app.state()["search"]["open"], "the overlay to close")

    gsettings(app, "set", SCHEMA, "smart-search", "true")
    app.wait_for(lambda: gsettings(app, "get", SCHEMA, "smart-search") == "true", "smart search on")
    on = search(app, query, understood=True)
    kind, when, size = on["understood"]
    assert kind == "PDFs" and when == "Changed in the last 7 days" and size.startswith("At least "), \
        on["understood"]
    names = [r["name"] for r in on["results"]]
    assert "quarter-report.pdf" in names, names
    for gone in ("small-note.pdf", "old-contract.pdf", "big-log.txt"):
        assert gone not in names, names
    week_ago = time.time() - 7 * DAY
    for r in on["results"]:
        st = os.stat(r["path"])
        assert r["kind"] == "pdfs" and st.st_size >= MB and st.st_mtime >= week_ago, r
    app.wait_for(lambda: any(n.startswith("Understood as:") for n in app.a11y_names()),
                 "the Understood as line")

    # Words stay a name filter: only reports.
    narrowed = search(app, "report pdf bigger than 1 MB", understood=True)
    names = [r["name"] for r in narrowed["results"]]
    assert "quarter-report.pdf" in names and "old-contract.pdf" not in names, names
    assert all("report" in n.lower() and n.lower().endswith(".pdf") for n in names), names
