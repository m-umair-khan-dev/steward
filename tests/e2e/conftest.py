# SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Fixtures for end-to-end tests (DESIGN.md §10.2).

Every test gets a fresh copy of the fixture home, its own D-Bus session and
headless compositor, and (through `app`) a running app. When a test fails, the
app's state, accessibility tree, a screenshot and all logs are saved under
artifacts/e2e/<test-id>/.
"""

import json
import os
import re
import subprocess
import sys
from pathlib import Path

import pytest

sys.path.insert(0, str(Path(__file__).parent))

from harness import App, Home, Session  # noqa: E402

REPO = Path(__file__).resolve().parents[2]
ARTIFACTS = REPO / "artifacts" / "e2e"
MAKE_FIXTURE = REPO / "docker" / "scripts" / "make-fixture-home"


# CI splits the suite over several machines: E2E_SHARD="2/4" (make e2e
# shard=2/4) runs the second of four parts. Tests are dealt out by their
# measured times, longest first, each to the part with the least time so far
# (pytest-split's least_duration), so the parts finish together. Tests not
# measured yet count as the median. tests/tools/e2e_durations.py refreshes
# the times. Every part sees the same collection, so each test runs once.
DURATIONS = Path(__file__).parent / "durations.json"


def _shard_key(item) -> str:
    return f"{item.path.stem}::{item.name}"


@pytest.hookimpl(trylast=True)  # after -m and -k have deselected
def pytest_collection_modifyitems(config, items):
    shard = os.environ.get("E2E_SHARD", "").strip()
    if not shard:
        return
    match = re.fullmatch(r"(\d+)/(\d+)", shard)
    if not match or not 1 <= int(match[1]) <= int(match[2]):
        raise pytest.UsageError(f"E2E_SHARD={shard!r}: expected N/TOTAL, e.g. 2/4")
    part, total = int(match[1]) - 1, int(match[2])
    known = json.loads(DURATIONS.read_text()) if DURATIONS.exists() else {}
    times = sorted(known.values())
    median = times[len(times) // 2] if times else 1.0
    loads = [0.0] * total
    mine = set()
    for item in sorted(items, key=lambda i: (-known.get(_shard_key(i), median), _shard_key(i))):
        target = min(range(total), key=lambda n: (loads[n], n))
        loads[target] += known.get(_shard_key(item), median)
        if target == part:
            mine.add(item.nodeid)
    others = [item for item in items if item.nodeid not in mine]
    if others:
        config.hook.pytest_deselected(items=others)
    items[:] = [item for item in items if item.nodeid in mine]
    print(f"\nE2E_SHARD {shard}: {len(items)} tests, about {loads[part] / 60:.0f} min")


@pytest.hookimpl(hookwrapper=True, tryfirst=True)
def pytest_runtest_makereport(item, call):
    outcome = yield
    report = outcome.get_result()
    setattr(item, f"rep_{report.when}", report)


def _failed(request) -> bool:
    return any(getattr(request.node, f"rep_{when}", None) is not None
               and getattr(request.node, f"rep_{when}").failed for when in ("setup", "call"))


@pytest.fixture(scope="session")
def fixture_source(tmp_path_factory) -> tuple[Path, dict]:
    """The fixture home, generated once per test run, and the planted times
    of its files (relative path: (atime_ns, mtime_ns)), taken before anything
    reads them."""
    source = tmp_path_factory.mktemp("fixture-source") / "home"
    subprocess.run([sys.executable, "-I", str(MAKE_FIXTURE), str(source)], check=True,
                   capture_output=True)
    times = {}
    for path in source.rglob("*"):
        if path.is_file() and not path.is_symlink():
            st = path.stat()
            times[path.relative_to(source).as_posix()] = (st.st_atime_ns, st.st_mtime_ns)
    return source, times


@pytest.fixture
def home(fixture_source, tmp_path) -> Home:
    """A private copy of the fixture home for this test (sparse files stay sparse).

    Copying reads every file, which moves the source's access times to now,
    and `cp -a` copies those: the planted "not opened for 200 days" would be
    lost. The planted times are put back on the copy."""
    source, times = fixture_source
    dest = tmp_path / "home"
    subprocess.run(["cp", "-a", "--sparse=always", str(source), str(dest)], check=True)
    for rel, stamps in times.items():
        os.utime(dest / rel, ns=stamps, follow_symlinks=False)
    copy = Home(dest)
    _ = copy.manifest  # read before the test can change the marker
    return copy


@pytest.fixture
def session(home, tmp_path, request):
    # @pytest.mark.screen("1920x1200"): a bigger screen than the usual
    # 1280 x 800, for windows that must not open filling it (E14-25).
    marker = request.node.get_closest_marker("screen")
    started = Session(tmp_path / "session", home.path, *(marker.args if marker else ()))
    started.start()
    yield started
    started.stop()


@pytest.fixture
def app_factory(session, home, request):
    """Starts apps on demand: `app_factory()` or `app_factory(wait=False)`."""
    apps: list[App] = []

    def start(wait: bool = True, **kwargs) -> App:
        app = App(session, home, **kwargs)
        apps.append(app)
        return app.launch(wait=wait)

    yield start
    if _failed(request):
        safe = re.sub(r"[^A-Za-z0-9_.-]+", "_", request.node.nodeid)
        for index, app in enumerate(apps):
            app.collect_artifacts(ARTIFACTS / (safe if index == 0 else f"{safe}-{index}"))
    for app in apps:
        app.stop()
        _count_renderer(app.log_text())


# Which renderer drew the scenarios (make e2e gpu=..., tests/README.md),
# printed at the end of the run.
RENDERERS: dict[str, int] = {}


def _count_renderer(log: str) -> None:
    found = re.search(r"OpenGL VENDOR: .*? RENDERER: (.*?) VERSION", log)
    if found:
        RENDERERS[found.group(1)] = RENDERERS.get(found.group(1), 0) + 1


def pytest_terminal_summary(terminalreporter):
    for renderer, count in sorted(RENDERERS.items(), key=lambda r: -r[1]):
        terminalreporter.write_line(f"drawn by: {renderer} ({count} app starts)")


@pytest.fixture
def app(app_factory) -> App:
    """The app, started and showing its main window."""
    return app_factory()
