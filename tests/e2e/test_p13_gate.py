"""Phase 13: the gate for AI assistants (P13-T06, ADR 0019).

`steward mcp` speaks the Model Context Protocol over stdin and stdout. It
answers only while the gate is on, sees only the folders the user shared,
never shows secret files, and logs every request.
"""

import json
import os
import subprocess

from gi.repository import GLib

SCHEMA = "io.github.m_umair_khan_dev.steward"


def s(value: str) -> GLib.Variant:
    return GLib.Variant("s", value)


def gsettings(app, *args: str) -> str:
    done = subprocess.run(["gsettings", *args], env=app.env(), capture_output=True, text=True, timeout=10)
    assert done.returncode == 0, done.stderr
    return done.stdout.strip()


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
