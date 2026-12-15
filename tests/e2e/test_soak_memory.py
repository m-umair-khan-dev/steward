"""Memory soak (P13-T11): repeat everyday actions and watch the app's memory.

Not part of the gate: it runs only with STEWARD_SOAK=<cycles>. Each cycle
browses folders in every view, opens and closes tabs, search, Peek,
Properties, Tips, Preferences and the palette, all read-only. The resident
memory is sampled after each cycle once the app is idle; a leak shows as
steady growth after the first cycles (caches fill early, then level off).
"""

import json
import os
from pathlib import Path

import pytest
from gi.repository import GLib

CYCLES = int(os.environ.get("STEWARD_SOAK", "0") or 0)
pytestmark = pytest.mark.skipif(CYCLES <= 0, reason="memory soak: set STEWARD_SOAK=<cycles>")


def s(value: str) -> GLib.Variant:
    return GLib.Variant("s", value)


def memory(pid: int) -> dict:
    out = {}
    for line in Path(f"/proc/{pid}/status").read_text().splitlines():
        key, _, value = line.partition(":")
        if key in ("VmRSS", "RssAnon", "RssFile", "RssShmem", "Threads"):
            out[key] = int(value.split()[0])
    out["fds"] = len(os.listdir(f"/proc/{pid}/fd"))
    return out


def dialog(app):
    return (app.state()["active_window"]["dialog"] or {}).get("type")


def close_dialog(app):
    for _ in range(3):
        if dialog(app) is None:
            return
        app.press("escape")
        app.wait_for(lambda: True, "a moment", timeout=1)
        app.wait_idle()


def cycle(app, home, i):
    views = ["grid", "list", "columns"]
    for n, folder in enumerate(["Documents", "Pictures", "Pictures/Holiday 2026", "Downloads", ""]):
        app.open_folder(home / folder if folder else home.path)
        app.action("win.view-mode", s(views[(i + n) % 3]))
        app.wait_idle()
    # Tabs.
    app.action("win.new-tab")
    app.wait_idle()
    app.open_folder(home / "Documents")
    app.action("win.close-tab")
    app.wait_idle()
    # Search, typed, then closed.
    app.press("ctrl+k")
    app.wait_idle()
    app.type_text("report")
    app.wait_idle()
    app.press("escape")
    app.wait_idle()
    close_dialog(app)
    # Peek and Properties on a picture.
    app.open_folder(home / "Pictures/Holiday 2026")
    app.action("win.view-mode", s("grid"))
    app.select("IMG_4100.jpg")
    app.press("space")
    app.wait_idle()
    app.action("win.peek-close")
    app.wait_idle()
    app.select("IMG_4101.jpg")
    app.action("win.properties")
    app.wait_idle()
    close_dialog(app)
    # Dialogs that hold a lot of QML.
    for action, param in (("win.tips", s("tidy")), ("app.preferences", None), ("win.palette", None)):
        app.action(action, param)
        app.wait_idle()
        close_dialog(app)
    # Dual pane on and off; a sidebar tool page.
    app.action("win.dual-pane")
    app.wait_idle()
    app.action("win.dual-pane")
    app.action("win.tool-open", s("starred"))
    app.wait_idle()
    app.action("win.tool-close")
    app.wait_idle()


def test_soak_memory(app, home):
    pid = app.process.pid
    samples = [{"cycle": 0, **memory(pid)}]
    for i in range(1, CYCLES + 1):
        cycle(app, home, i)
        app.wait_idle()
        samples.append({"cycle": i, **memory(pid)})
        if i % 10 == 0:
            print(json.dumps(samples[-1]), flush=True)
    out = Path("artifacts/e2e/soak-memory.json")
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(json.dumps(samples, indent=1))
    first, last = samples[min(20, len(samples) - 1)], samples[-1]
    print(f"RSS after cycle {first['cycle']}: {first['VmRSS']} kB; after {last['cycle']}: {last['VmRSS']} kB")
