"""E14-02 and E14-03: the app against a model of its state (P14-T02, P14-T03).

The fixed scenarios check the paths someone thought of. This test keeps a
small model of what must be true (the tabs, which one is on screen, each
tab's folder, Back and Forward history, the selection, the pinned tabs) and
drives the real app through random sequences of valid steps: open a folder,
Back, Forward, Up, new tab, close, switch, pin, select, restart. After every
step the app's state must match the model.

When a run fails, Hypothesis shrinks it to the shortest sequence that still
fails and prints it as steps. Runs are the same every time unless a seed is
asked for; failing examples are kept in artifacts/e2e/model/, so the next
run tries them first:

    make e2e k=E14_02                           # the gate's fixed run
    make e2e k=E14_02 random=1 examples=40      # longer, new sequences
"""

import os
import shutil
from pathlib import Path

import pytest
from gi.repository import GLib

# The installed-package image (make deb-test) runs only the smoke scenarios
# and has no Hypothesis: there this file has nothing to run.
pytest.importorskip("hypothesis")

from hypothesis import HealthCheck, Phase, settings
from hypothesis import strategies as st
from hypothesis.database import DirectoryBasedExampleDatabase
from hypothesis.stateful import (RuleBasedStateMachine, initialize, invariant, precondition, rule,
                                 run_state_machine_as_test)

from harness.app import App
from harness.settings import steward
from harness.wait import wait_for

ARTIFACTS = Path(os.environ.get("E2E_ARTIFACTS", "artifacts/e2e")) / "model"
EXAMPLES = int(os.environ.get("STEWARD_MODEL_EXAMPLES") or 6)
STEPS = int(os.environ.get("STEWARD_MODEL_STEPS") or 25)
RANDOM = os.environ.get("STEWARD_MODEL_RANDOM") == "1"
RESTARTS = 2  # at most per example: a restart costs a few seconds

def model_settings() -> settings:
    # A fixed run (the gate) draws the same sequences every time, so it has
    # nothing to keep; a random run keeps each shrunk failure in the
    # database and tries it first next time. (Hypothesis 6.98, on 24.04,
    # refuses a database together with derandomize.)
    database = DirectoryBasedExampleDatabase(str(ARTIFACTS / "db")) if RANDOM else None
    return settings(
        max_examples=EXAMPLES, stateful_step_count=STEPS, deadline=None,
        derandomize=not RANDOM, database=database,
        suppress_health_check=list(HealthCheck), print_blob=True,
        phases=[Phase.explicit, Phase.reuse, Phase.generate, Phase.shrink])


# Folders the walk moves between: deep and shallow, siblings and nested.
FOLDERS = ["", "Documents", "Documents/Projects", "Documents/Projects/api", "Downloads",
           "Pictures", "Pictures/Screenshots"]


def s(text: str) -> GLib.Variant:
    return GLib.Variant("s", text)


class Tab:
    """What the model knows about one tab."""

    def __init__(self, folder: str, pinned: bool = False) -> None:
        self.folder = folder
        self.pinned = pinned
        self.back: list[str] = []
        self.forward: list[str] = []
        self.left: dict[str, list[str]] = {}  # selection kept per folder left
        self.selected: list[str] = []
        self.rid: int | None = None  # the app's id, once the bar shows it

    def __repr__(self) -> str:
        return f"Tab({self.folder!r}{', pinned' if self.pinned else ''})"


def listing(folder: Path) -> list[str]:
    """What the view lists, from the disk: hidden files are not shown."""
    return sorted(p.name for p in folder.iterdir() if not p.name.startswith(".")
                  and not p.name.endswith("~"))


def machine_for(app_factory, session, home):
    root = home.path

    class Tabs(RuleBasedStateMachine):
        """One example: a fresh app, then a random walk."""

        def __init__(self) -> None:
            super().__init__()
            self.app: App | None = None
            self.tabs: list[Tab] = []
            self.active = 0
            self.restarts = 0
            self.start_folder = ""

        # -- the app ---------------------------------------------------------

        def launch(self) -> None:
            self.app = app_factory()
            self.app.wait_idle()

        @initialize()
        def start(self) -> None:
            # Each example starts with no pinned tabs from the one before.
            steward(App(session, home), "reset", "pinned-tabs")
            self.launch()
            self.start_folder = self.app.folder()["path"]
            self.tabs = [Tab(self.start_folder)]
            self.active = 0

        def teardown(self) -> None:
            if self.app is not None:
                self.app.stop()

        @property
        def tab(self) -> Tab:
            return self.tabs[self.active]

        # -- what the model expects, and what the app shows --------------------

        def expected(self) -> dict:
            bar = [] if len(self.tabs) <= 1 else [
                (t.folder, t.pinned, i == self.active) for i, t in enumerate(self.tabs)]
            parent = str(Path(self.tab.folder).parent)
            return {"folder": self.tab.folder, "tabs": bar, "selection": sorted(self.tab.selected),
                    "back": bool(self.tab.back), "forward": bool(self.tab.forward),
                    "up": parent != self.tab.folder}

        def observed(self) -> dict:
            state = self.app.state()
            folder = state["folder"]
            nav = state["navigation"]
            return {"folder": folder["path"] if folder["state"] != "loading" else None,
                    "tabs": [(t["path"], t["pinned"], t["active"]) for t in state["tabs"]],
                    "selection": sorted(folder["selection"]),
                    "back": nav["can_go_back"], "forward": nav["can_go_forward"], "up": nav["can_go_up"]}

        @invariant()
        def matches_the_model(self) -> None:
            if self.app is None:
                return
            assert self.app.running(), "Steward exited:\n" + self.app.log_text()[-2000:]
            want = self.expected()
            seen: dict = {}

            def same():
                seen.clear()
                seen.update(self.observed())
                return seen == want

            try:
                wait_for(same, "the app to match the model", 10)
            except AssertionError:
                diff = {k: {"model": want[k], "app": seen.get(k)}
                        for k in want if want[k] != seen.get(k)}
                raise AssertionError(f"the app and the model differ: {diff}") from None
            self.check_ids()

        def check_ids(self) -> None:
            """A tab keeps its id while it lives (the bar animates by id)."""
            shown = self.app.state()["tabs"]
            if not shown:
                for t in self.tabs:
                    t.rid = None
                return
            ids = [t["id"] for t in shown]
            assert len(set(ids)) == len(ids), f"two tabs share an id: {ids}"
            for model, rid in zip(self.tabs, ids):
                if model.rid is not None:
                    assert model.rid == rid, f"{model} changed its id {model.rid} -> {rid}"
                model.rid = rid

        # -- moving around in one tab ----------------------------------------

        def leave(self, record: bool) -> None:
            """What leaving the folder on screen does to the tab's memory."""
            t = self.tab
            t.left[t.folder] = list(t.selected)
            if record:
                t.back.append(t.folder)
                t.forward.clear()

        @rule(where=st.sampled_from(FOLDERS))
        def open_folder(self, where: str) -> None:
            target = str(root / where) if where else str(root)
            self.app.action("win.go-to", s(target))
            if target == self.tab.folder:
                return  # the same folder: listed again, nothing else changes
            self.leave(record=True)
            self.tab.folder = target
            self.tab.selected = []

        @precondition(lambda self: self.tab.back)
        @rule(key=st.booleans())
        def back(self, key: bool) -> None:
            self.app.press("alt+Left") if key else self.app.action("win.back")
            t = self.tab
            previous = t.back.pop()
            t.forward.append(t.folder)
            self.leave(record=False)
            t.folder = previous
            t.selected = t.left.pop(previous, [])

        @precondition(lambda self: self.tab.forward)
        @rule(key=st.booleans())
        def forward(self, key: bool) -> None:
            self.app.press("alt+Right") if key else self.app.action("win.forward")
            t = self.tab
            following = t.forward.pop()
            t.back.append(t.folder)
            self.leave(record=False)
            t.folder = following
            t.selected = t.left.pop(following, [])

        # Up stays inside the test's home: above it is the real disk.
        @precondition(lambda self: self.tab.folder != str(root))
        @rule()
        def up(self) -> None:
            self.app.action("win.up")
            child = Path(self.tab.folder)
            self.leave(record=True)
            self.tab.folder = str(child.parent)
            self.tab.selected = [child.name]  # Up selects the folder it came from

        @rule(data=st.data())
        def select(self, data) -> None:
            names = listing(Path(self.tab.folder))
            if not names:
                return
            chosen = data.draw(st.lists(st.sampled_from(names), min_size=1, max_size=2, unique=True))
            self.app.select(*chosen)
            self.tab.selected = chosen

        # -- tabs ------------------------------------------------------------

        @rule(key=st.booleans())
        def new_tab(self, key: bool) -> None:
            self.app.press("ctrl+t") if key else self.app.action("win.new-tab")
            at = self.active + 1
            self.tabs.insert(at, Tab(self.tab.folder))
            self.active = at

        @rule(data=st.data())
        def close_tab(self, data) -> None:
            on_screen = data.draw(st.booleans(), label="the tab on screen")
            if on_screen:
                index = self.active
                self.app.press("ctrl+w")
            else:
                index = data.draw(st.integers(0, len(self.tabs)), label="index")
                self.app.action("win.tab-close", s(str(index)))
            if len(self.tabs) <= 1 or index >= len(self.tabs) or self.tabs[index].pinned:
                return  # the last tab stays; a pinned one asks to be unpinned
            del self.tabs[index]
            if index == self.active:
                self.active = min(index, len(self.tabs) - 1)
            elif index < self.active:
                self.active -= 1

        @rule(data=st.data())
        def switch_tab(self, data) -> None:
            how = data.draw(st.sampled_from(["click", "next", "previous"]))
            count = len(self.tabs)
            if how == "click":
                index = data.draw(st.integers(0, count), label="index")
                self.app.action("win.tab-select", s(str(index)))
                if index < count:
                    self.active = index
            elif count > 1:
                self.app.press("ctrl+Tab" if how == "next" else "ctrl+shift+Tab")
                self.active = (self.active + (1 if how == "next" else -1)) % count

        @rule(data=st.data())
        def pin(self, data) -> None:
            index = data.draw(st.integers(0, len(self.tabs) - 1), label="index")
            self.app.action("win.tab-pin", s(str(index)))
            active = self.tab
            moved = self.tabs.pop(index)
            moved.pinned = not moved.pinned
            self.tabs.insert(sum(t.pinned for t in self.tabs), moved)
            self.active = self.tabs.index(active)

        @precondition(lambda self: self.restarts < RESTARTS)
        @rule()
        def restart(self) -> None:
            """Quit and start again: the pinned tabs come back, where they
            were, before the folder Steward opens on."""
            self.restarts += 1
            self.app.action("app.quit")
            self.app.wait_exit(10)
            self.launch()
            pinned = [Tab(t.folder, pinned=True) for t in self.tabs if t.pinned]
            self.tabs = pinned + [Tab(self.start_folder)]
            self.active = len(self.tabs) - 1

    return Tabs


def test_E14_02_tabs_and_navigation_follow_the_model(app_factory, session, home):
    ARTIFACTS.mkdir(parents=True, exist_ok=True)
    Tabs = machine_for(app_factory, session, home)
    run_state_machine_as_test(Tabs, settings=model_settings())


if __name__ == "__main__":
    pytest.main([__file__])
