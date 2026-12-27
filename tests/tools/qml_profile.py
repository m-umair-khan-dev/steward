# SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
# SPDX-License-Identifier: GPL-3.0-or-later
"""Where the window's start-up time goes, per QML component (P14-T69).

Starts Steward in a private test session with Qt's QML profiler attached,
waits for the window, quits, and ranks the components by the time spent
creating and compiling them. A development tool: `make qml-profile`.
Results: artifacts/qml-profile/ (the raw .qtd trace and a summary).
"""

import json
import os
import socket
import subprocess
import sys
import tempfile
import time
import xml.etree.ElementTree as ET
from collections import defaultdict
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(REPO / "tests" / "e2e"))

from harness import App, Home, Session, wait_for  # noqa: E402

OUT = REPO / "artifacts" / "qml-profile"
PORT = 3768
PROFILER = "/usr/lib/qt6/bin/qmlprofiler"


def listening(port: int) -> bool:
    with socket.socket() as s:
        s.settimeout(0.2)
        return s.connect_ex(("127.0.0.1", port)) == 0


def summarise(trace: Path) -> dict:
    """Totals per component and range type from a qmlprofiler .qtd file."""
    root = ET.parse(trace).getroot()
    events = {}
    for event in root.iter("event"):
        kind = event.findtext("rangeType") or event.findtext("type") or ""
        where = event.findtext("filename") or ""
        line = event.findtext("line") or ""
        name = event.findtext("displayname") or event.findtext("details") or ""
        events[event.get("index")] = (kind, f"{Path(where).name}:{line}" if where else name)
    totals: dict = defaultdict(lambda: [0, 0])
    for item in root.iter("range"):
        kind, where = events.get(item.get("eventIndex"), ("", ""))
        if kind not in ("Creating", "Compiling", "Binding", "Javascript", "HandlingSignal"):
            continue
        entry = totals[(kind, where)]
        entry[0] += int(item.get("duration", "0"))
        entry[1] += 1
    ranked = sorted(totals.items(), key=lambda kv: -kv[1][0])
    by_kind: dict = defaultdict(int)
    for (kind, _), (ns, _) in totals.items():
        by_kind[kind] += ns
    return {
        "total_ms_by_type": {k: round(v / 1e6, 1) for k, v in sorted(by_kind.items(), key=lambda kv: -kv[1])},
        "top": [{"type": k, "where": w, "ms": round(ns / 1e6, 1), "count": n} for (k, w), (ns, n) in ranked[:40]],
    }


def main() -> None:
    OUT.mkdir(parents=True, exist_ok=True)
    trace = OUT / "startup.qtd"
    trace.unlink(missing_ok=True)
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as tmp:
        root = Path(tmp)
        source = root / "home"
        subprocess.run([sys.executable, "-I", str(REPO / "docker/scripts/make-fixture-home"), str(source)],
                       check=True, capture_output=True)
        home = Home(source)
        session = Session(root / "session", home.path)
        session.start()
        profiler = None
        try:
            app = App(session, home)
            plain_env = app.env
            app.env = lambda: plain_env() | {"STEWARD_QML_PROFILE": str(PORT)}
            app.launch(wait=False)
            wait_for(lambda: listening(PORT), "the app to wait for the profiler", 30)
            profiler = subprocess.Popen([PROFILER, "--attach", "127.0.0.1", "--port", str(PORT),
                                         "--output", str(trace)],
                                        stdin=subprocess.DEVNULL, stdout=subprocess.PIPE,
                                        stderr=subprocess.STDOUT, env=os.environ | {"QT_QPA_PLATFORM": "offscreen"})
            started = time.monotonic()
            wait_for(app._name_owned, "the D-Bus name", 60)
            wait_for(app._window_ready, "the window", 60)
            window_ms = (time.monotonic() - started) * 1000
            app.wait_idle(60)
            app.action("app.quit")
            app.wait_exit(20)
            output, _ = profiler.communicate(timeout=60)
            (OUT / "qmlprofiler.log").write_bytes(output or b"")
        finally:
            if profiler and profiler.poll() is None:
                profiler.kill()
            session.stop()
    if not trace.exists():
        raise SystemExit(f"no trace written; see {OUT / 'qmlprofiler.log'}")
    summary = {"window_ms_with_profiler": round(window_ms)} | summarise(trace)
    (OUT / "summary.json").write_text(json.dumps(summary, indent=2) + "\n")
    print(json.dumps(summary, indent=2))


if __name__ == "__main__":
    main()
