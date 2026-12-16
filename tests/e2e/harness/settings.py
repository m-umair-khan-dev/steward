# SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Steward's own settings from a test, through the `gsettings` tool.

Development and test builds compile the schema into their build folder
(crates/app/build.rs), so the system's `gsettings` does not know it. Here
it is compiled once more, from data/, into a temporary folder that only the
`gsettings` processes started by tests are pointed at. Both read and write
the session's same settings store, so the app sees every change.
"""

import subprocess
import tempfile
from functools import cache
from pathlib import Path

SCHEMA = "io.github.m_umair_khan_dev.steward"
DATA = Path(__file__).resolve().parents[3] / "data"


@cache
def _schema_dir() -> str:
    target = Path(tempfile.mkdtemp(prefix="steward-schemas-"))
    for xml in DATA.glob("*.gschema.xml"):
        (target / xml.name).write_text(xml.read_text())
    subprocess.run(["glib-compile-schemas", str(target)], check=True, timeout=30)
    return str(target)


def gsettings(app, *args: str) -> str:
    """Runs `gsettings ARGS` in the app's session, with Steward's schema known."""
    env = app.env() | {"GSETTINGS_SCHEMA_DIR": _schema_dir()}
    done = subprocess.run(["gsettings", *args], env=env, capture_output=True, text=True, timeout=10)
    assert done.returncode == 0, done.stderr
    return done.stdout.strip()


def steward(app, action: str, key: str, value: str | None = None) -> str:
    """`steward(app, "get", "smart-search")` or `steward(app, "set", key, "true")`."""
    return gsettings(app, action, SCHEMA, key, *([value] if value is not None else []))
