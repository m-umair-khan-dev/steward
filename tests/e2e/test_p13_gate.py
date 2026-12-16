# SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Phase 13: the gate for AI assistants (P13-T06, ADR 0019).

`steward mcp` speaks the Model Context Protocol over stdin and stdout. It
answers only while the gate is on, sees only the folders the user shared,
never shows secret files, and logs every request.
"""

import json
import os
import subprocess

from gi.repository import GLib

from harness.settings import SCHEMA, gsettings



def s(value: str) -> GLib.Variant:
    return GLib.Variant("s", value)




def mcp(app, *messages: dict) -> tuple[subprocess.CompletedProcess, list[dict]]:
    """Runs `steward mcp` with these messages; returns the process and its replies."""
    text = "".join(json.dumps(m) + "\n" for m in messages)
    done = subprocess.run([app.binary, "mcp"], env=app.env(), input=text,
                          capture_output=True, text=True, timeout=30)
    replies = [json.loads(line) for line in done.stdout.splitlines() if line.strip()]
    return done, replies


def call(n: int, tool: str, **arguments) -> dict:
    return {"jsonrpc": "2.0", "id": n, "method": "tools/call",
            "params": {"name": tool, "arguments": arguments}}


INIT = [
    {"jsonrpc": "2.0", "id": 0, "method": "initialize",
     "params": {"protocolVersion": "2025-06-18", "capabilities": {},
                "clientInfo": {"name": "e2e", "version": "1"}}},
    {"jsonrpc": "2.0", "method": "notifications/initialized"},
]


def test_E13_09_the_gate_is_closed_until_turned_on(app):
    assert gsettings(app, "get", SCHEMA, "agents-enabled") == "false"
    done, replies = mcp(app, *INIT)
    assert done.returncode == 3, done
    assert replies == []
    assert "Preferences" in done.stderr


def test_E13_10_one_read_only_folder(app_factory, home):
    shared = home / "Documents" / "shared-e1310"
    private = home / "Documents" / "private-e1310"
    shared.mkdir()
    private.mkdir()
    (shared / "plan.txt").write_text("the plan\n")
    (shared / ".env").write_text("TOKEN=abc\n")
    (private / "diary.txt").write_text("mine\n")
    os.symlink(private, shared / "way-out")
    app = app_factory()  # started after the files exist, so the index has them

    # Turned on, and the folder shared from Preferences (its actions).
    gsettings(app, "set", SCHEMA, "agents-enabled", "true")
    app.action("win.agent-folder-add", s(str(shared)))
    app.wait_for(lambda: f"ro:{shared}" in gsettings(app, "get", SCHEMA, "agent-folders"),
                 "the folder shared read-only")
    app.wait_index_idle()

    done, replies = mcp(
        app, *INIT,
        {"jsonrpc": "2.0", "id": 1, "method": "tools/list"},
        call(2, "list_folders"),
        call(3, "list", path=str(shared)),
        call(4, "read_text", path=str(shared / "plan.txt")),
        call(5, "read_text", path=str(private / "diary.txt")),
        call(6, "read_text", path=str(shared / ".." / private.name / "diary.txt")),
        call(7, "read_text", path=str(shared / "way-out" / "diary.txt")),
        call(8, "read_text", path=str(shared / ".env")),
        call(9, "search", query="diary"),
        call(10, "search", query="plan"),
    )
    assert done.returncode == 0, done.stderr
    by_id = {r["id"]: r for r in replies}
    assert by_id[0]["result"]["serverInfo"]["name"] == "steward"
    tools = {t["name"] for t in by_id[1]["result"]["tools"]}
    assert {"list_folders", "list", "info", "read_text", "search"} <= tools

    def body(n):
        result = by_id[n]["result"]
        return result["isError"], result["content"][0]["text"]

    error, text = body(2)
    assert not error and json.loads(text) == [{"path": str(shared), "may_change": False}]
    error, text = body(3)
    names = [i["name"] for i in json.loads(text)["items"]]
    assert not error and "plan.txt" in names and ".env" not in names, names
    assert body(4) == (False, body(4)[1]) and "the plan" in json.loads(body(4)[1])["text"]
    for n in (5, 6, 7):
        error, text = body(n)
        assert error and "outside" in text, (n, text)
    error, text = body(8)
    assert error and "secret" in text.lower()
    assert json.loads(body(9)[1])["results"] == [], "nothing outside the folder is found"
    found = [r["path"] for r in json.loads(body(10)[1])["results"]]
    assert found == [str(shared / "plan.txt")], found

    # Every request is in the activity log, refusals with their reason.
    log = home / ".local" / "share" / "steward" / "assistant-activity.jsonl"
    lines = [json.loads(line) for line in log.read_text().splitlines()]
    assert len(lines) == 9, lines
    refused = [(entry["tool"], entry["reason"]) for entry in lines if entry["outcome"] == "refused"]
    assert refused == [("read_text", "outside")] * 3 + [("read_text", "secret")], refused
    assert len({entry["session"] for entry in lines}) == 1

    # Nothing changed on disk.
    assert (private / "diary.txt").read_text() == "mine\n"
    assert sorted(p.name for p in shared.iterdir()) == [".env", "plan.txt", "way-out"]


# --- plans (P13-T07) -------------------------------------------------------------------

class Assistant:
    """A `steward mcp` process kept open, as an assistant keeps it."""

    def __init__(self, app):
        import selectors
        self.proc = subprocess.Popen([app.binary, "mcp"], env=app.env(), text=True,
                                     stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                     stderr=subprocess.PIPE, bufsize=1)
        self.selector = selectors.DefaultSelector()
        self.selector.register(self.proc.stdout, selectors.EVENT_READ)
        self.next_id = 100
        for message in INIT:
            self.send(message)
        self.reply(0)

    def send(self, message: dict) -> None:
        self.proc.stdin.write(json.dumps(message) + "\n")
        self.proc.stdin.flush()

    def reply(self, wanted: int, timeout: float = 20.0) -> dict:
        import time
        deadline = time.monotonic() + timeout
        while time.monotonic() < deadline:
            if self.selector.select(timeout=0.2):
                line = self.proc.stdout.readline()
                if not line:
                    break
                message = json.loads(line)
                if message.get("id") == wanted:
                    return message
        raise AssertionError(f"no reply {wanted} from steward mcp: {self.proc.stderr.read() if self.proc.poll() is not None else ''}")

    def propose(self, reason: str, changes: list[dict]) -> int:
        self.next_id += 1
        self.send(call(self.next_id, "propose_changes", reason=reason, changes=changes))
        return self.next_id

    def result(self, n: int) -> tuple[bool, str]:
        result = self.reply(n)["result"]
        return result["isError"], result["content"][0]["text"]

    def close(self) -> None:
        self.proc.stdin.close()
        self.proc.wait(timeout=10)


def dialog(app):
    return (app.state()["active_window"]["dialog"] or {}).get("type")


def shared_folder(app_factory, home, name: str, files: list[str]):
    folder = home / "Documents" / name
    folder.mkdir()
    for f in files:
        (folder / f).write_text(f)
    app = app_factory()
    gsettings(app, "set", SCHEMA, "agents-enabled", "true")
    app.action("win.agent-folder-add", s(str(folder)))
    app.wait_for(lambda: f"ro:{folder}" in gsettings(app, "get", SCHEMA, "agent-folders"), "the folder shared")
    app.action("win.agent-folder-access", s(f"rw:{folder}"))
    app.wait_for(lambda: f"rw:{folder}" in gsettings(app, "get", SCHEMA, "agent-folders"), "may change")
    return app, folder


def test_E13_11_nothing_moves_until_approve(app_factory, home):
    app, folder = shared_folder(app_factory, home, "inbox-e1311", ["a.txt", "b.txt", "c.txt"])
    before = sorted(p.name for p in folder.iterdir())
    bot = Assistant(app)
    n = bot.propose("Put the notes in one folder", [
        {"action": "new_folder", "path": str(folder / "notes")},
        *[{"action": "move", "path": str(folder / f), "to": str(folder / "notes")} for f in ("a.txt", "b.txt")],
        {"action": "move", "path": str(folder / "c.txt"), "to": str(folder / "notes")},
    ])
    app.wait_for(lambda: dialog(app) == "assistant-plan", "the plan in the window")
    data = app.state()["dialog_data"]
    assert data["count"] == 4 and data["reason"] == "Put the notes in one folder"
    assert sorted(p.name for p in folder.iterdir()) == before, "nothing moved yet"

    app.action("win.assistant-approve")
    error, text = bot.result(n)
    assert not error and json.loads(text)["approved"] is True and json.loads(text)["done"] == 4, text
    assert sorted(p.name for p in (folder / "notes").iterdir()) == ["a.txt", "b.txt", "c.txt"]
    bot.close()


def test_E13_12_decline_and_no_deleting(app_factory, home):
    app, folder = shared_folder(app_factory, home, "keep-e1312", ["x.txt", "y.txt"])
    before = sorted(p.name for p in folder.iterdir())
    bot = Assistant(app)
    n = bot.propose("Tidy", [{"action": "trash", "path": str(folder / "x.txt")}])
    app.wait_for(lambda: dialog(app) == "assistant-plan", "the plan in the window")
    app.action("win.assistant-decline")
    error, text = bot.result(n)
    assert not error and json.loads(text)["approved"] is False, text
    assert sorted(p.name for p in folder.iterdir()) == before

    # A deletion is refused by the gate itself and never reaches the window.
    n = bot.propose("Clean up", [{"action": "delete", "path": str(folder / "y.txt")}])
    error, text = bot.result(n)
    assert error and "Trash" in text, text
    assert dialog(app) != "assistant-plan"
    assert sorted(p.name for p in folder.iterdir()) == before

    # Escape declines too.
    n = bot.propose("Tidy again", [{"action": "trash", "path": str(folder / "y.txt")}])
    app.wait_for(lambda: dialog(app) == "assistant-plan", "the plan in the window")
    app.press("escape")
    error, text = bot.result(n)
    assert json.loads(text)["approved"] is False
    assert (folder / "y.txt").exists()
    bot.close()

    log = home / ".local" / "share" / "steward" / "assistant-activity.jsonl"
    outcomes = [json.loads(line)["outcome"] for line in log.read_text().splitlines()
                if json.loads(line)["tool"] == "plan"]
    assert outcomes == ["proposed", "declined", "proposed", "declined"], outcomes


def test_E13_13_one_undo_per_session(app_factory, home):
    app, folder = shared_folder(app_factory, home, "session-e1313", ["one.txt", "two.txt"])
    bot = Assistant(app)
    n = bot.propose("First", [{"action": "rename", "path": str(folder / "one.txt"), "name": "1.txt"}])
    app.wait_for(lambda: dialog(app) == "assistant-plan", "the first plan")
    app.action("win.assistant-approve")
    assert json.loads(bot.result(n)[1])["approved"]
    n = bot.propose("Second", [{"action": "trash", "path": str(folder / "two.txt")}])
    app.wait_for(lambda: dialog(app) == "assistant-plan", "the second plan")
    app.action("win.assistant-approve")
    assert json.loads(bot.result(n)[1])["approved"]
    assert sorted(p.name for p in folder.iterdir()) == ["1.txt"]
    bot.close()

    app.action("win.undo")
    app.wait_for(lambda: sorted(p.name for p in folder.iterdir()) == ["one.txt", "two.txt"],
                 "one Undo reverses both plans")
    assert (folder / "one.txt").read_text() == "one.txt" and (folder / "two.txt").read_text() == "two.txt"


def test_E13_14_the_activity_page(app_factory, home):
    app, folder = shared_folder(app_factory, home, "watched-e1314", ["k.txt", "m.txt"])
    bot = Assistant(app)
    bot.send(call(1, "list", path=str(folder)))
    assert not bot.reply(1)["result"]["isError"]
    bot.send(call(2, "read_text", path=str(home / ".bashrc")))
    assert bot.reply(2)["result"]["isError"]
    n = bot.propose("Bin one", [{"action": "trash", "path": str(folder / "k.txt")}])
    app.wait_for(lambda: dialog(app) == "assistant-plan", "the first plan")
    app.action("win.assistant-approve")
    bot.result(n)
    n = bot.propose("Bin the other", [{"action": "trash", "path": str(folder / "m.txt")}])
    app.wait_for(lambda: dialog(app) == "assistant-plan", "the second plan")
    app.action("win.assistant-decline")
    bot.result(n)
    bot.close()

    app.action("win.assistant-activity")
    app.wait_for(lambda: dialog(app) == "assistant-activity", "the activity page")
    rows = app.state()["dialog_data"]["rows"]
    seen = [(r["tool"], r["outcome"]) for r in reversed(rows)]  # oldest first
    assert seen == [
        ("list", "allowed"),
        ("read_text", "refused"),
        ("plan", "proposed"),
        ("plan", "approved"),
        ("propose_changes", "allowed"),
        ("plan", "proposed"),
        ("plan", "declined"),
        ("propose_changes", "allowed"),
    ], seen
    refused = next(r for r in rows if r["outcome"] == "refused")
    assert refused["reason"] == "outside the shared folders" and refused["time"]
    app.wait_for(lambda: any(n.startswith("Refused read_text") for n in app.a11y_names()),
                 "the refusal listed on screen")
