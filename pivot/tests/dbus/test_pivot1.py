# SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""PV2: the Pivot1 D-Bus contract, against a real `pivot-app --service`.
Run with `make dbus-test` (inside `dbus-run-session`)."""

import json
import os
import subprocess

import pytest
from gi.repository import Gio, GLib

from conftest import (APP, JOB, PATH, PIVOT1, call, error_name, png, prop,
                      uri, wait_until)


def test_PV2_01_version_and_host(bus, service):
    # 2: Wheel, Tools and Read (PX-T03).
    assert prop(bus, PATH, PIVOT1, "Version") == 2
    assert prop(bus, PATH, PIVOT1, "Host") == "standalone"


def test_PV2_02_capabilities_and_operations(bus, service, home):
    caps = json.loads(call(bus, "GetCapabilities", "(s)", ("",), "(s)")[0])
    assert caps["schema"] == "pivot.capabilities/1"
    mimes = {t["mime"] for t in caps["types"]}
    assert "image/png" in mimes
    only = json.loads(call(bus, "GetCapabilities", "(s)", ("image/png",), "(s)")[0])
    assert [t["mime"] for t in only["types"]] == ["image/png"]

    picture = png(home / "files" / "red.png")
    ops = json.loads(call(bus, "OperationsFor", "(as)", ([uri(picture)],), "(s)")[0])
    ids = [o["id"] for o in ops]
    assert "convert:image/jpeg" in ids
    assert "convert:image/png" not in ids, "a file is never offered its own format"


def test_PV2_03_appearance(bus, service):
    look = json.loads(call(bus, "GetAppearance", None, None, "(s)")[0])
    assert look["schema"] == "pivot.appearance/1"
    assert look["source"] == "pivot"
    for key in ("accent", "on_accent", "surface", "on_surface", "muted", "outline", "focus"):
        assert look["colors"][key].startswith("#")


def run_and_wait(bus, signals, operation, uris, hints):
    (path,) = call(bus, "Run", "(sasa{sv})", (operation, uris, hints), "(o)")
    assert path.startswith(PATH + "/job/")
    def done():
        if path in signals.finished:
            return True
        return prop(bus, path, JOB, "State") in ("done", "failed", "cancelled")
    assert wait_until(done, 60), "the job did not finish"
    if path in signals.finished:
        return path, json.loads(signals.finished[path])
    # Finished came before we listened; the object still tells the state.
    return path, {"state": prop(bus, path, JOB, "State"), "outputs": []}


def test_PV2_04_run_converts_into_the_folder_asked_for(bus, service, signals, home):
    picture = png(home / "files" / "red.png")
    out = home / "out"
    path, result = run_and_wait(bus, signals, "convert:image/jpeg", [uri(picture)],
                                {"output_folder": GLib.Variant("s", uri(out))})
    assert result["state"] == "done", result
    assert (out / "red.jpg").exists()
    assert (out / "red.jpg").read_bytes()[:3] == b"\xff\xd8\xff"
    assert prop(bus, path, JOB, "Operation") == "convert:image/jpeg"
    assert prop(bus, path, JOB, "Progress") == pytest.approx(1.0)
    assert picture.exists(), "the original stays unless replace_original is set"


def test_PV2_05_errors_name_what_went_wrong(bus, service, home):
    picture = png(home / "files" / "red.png")
    cases = [
        ("mp3", [uri(picture)], {}, "UnknownOperation"),
        ("convert:nothing/else", [uri(picture)], {}, "UnknownOperation"),
        ("convert:audio/mpeg", [uri(picture)], {}, "NotSupported"),
        ("convert:image/jpeg", [], {}, "InvalidArgs"),
        ("convert:image/jpeg", ["https://example.com/a.png"], {}, "InvalidArgs"),
        ("convert:image/jpeg", [uri(picture)],
         {"output_folder": GLib.Variant("s", str(home / "missing"))}, "InvalidArgs"),
    ]
    for operation, uris, hints, wanted in cases:
        with pytest.raises(GLib.Error) as e:
            call(bus, "Run", "(sasa{sv})", (operation, uris, hints), "(o)")
        assert error_name(e.value) == f"io.github.m_umair_khan_dev.Pivot1.Error.{wanted}", (operation, uris)
    # A file that is not what its name says is checked by content.
    fake = home / "files" / "fake.png"
    fake.write_text("not a picture")
    with pytest.raises(GLib.Error) as e:
        call(bus, "OperationsFor", "(as)", ([uri(fake)],), "(s)")
    assert error_name(e.value).endswith(".NotSupported")


def test_PV5_04_tools_are_offered_and_take_options(bus, service, signals, home):
    picture = png(home / "files" / "plan.png")
    ops = json.loads(call(bus, "OperationsFor", "(as)", ([uri(picture)],), "(s)")[0])
    compress = next(o for o in ops if o["id"] == "tool:compress")
    assert compress["kind"] == "tool" and compress["has_options"]
    assert [o["key"] for o in compress["options"]] == ["level", "strip_metadata"]

    out = home / "squeezed"
    out.mkdir()
    # Run with interactive (the default) opens Compress's window; a program
    # allowed once runs it straight away.
    me = os.path.basename(os.readlink("/proc/self/exe"))
    (home / "config" / "pivot").mkdir(exist_ok=True)
    (home / "config" / "pivot" / "allowed-apps.json").write_text(json.dumps([me]))
    # The documented form, a JSON object in a string, and a{sv}.
    for options in (GLib.Variant("s", json.dumps({"level": "light"})),
                    GLib.Variant("a{sv}", {"level": GLib.Variant("s", "strong")})):
        _, result = run_and_wait(bus, signals, "tool:compress", [uri(picture)],
                                 {"output_folder": GLib.Variant("s", uri(out)),
                                  "interactive": GLib.Variant("b", False),
                                  "options": options})
        assert result["state"] == "done", result
    assert sorted(p.name for p in out.iterdir()) == ["plan (compressed) (2).png",
                                                       "plan (compressed).png"]

    for options in (GLib.Variant("s", json.dumps({"level": "huge"})),
                    GLib.Variant("s", "not json")):
        with pytest.raises(GLib.Error) as e:
            call(bus, "Run", "(sasa{sv})", ("tool:compress", [uri(picture)],
                                            {"options": options}), "(o)")
        assert error_name(e.value).endswith(".InvalidArgs"), options


def test_PV2_06_run_fds_reads_descriptors_and_writes_into_a_folder_descriptor(bus, service, signals, home):
    picture = png(home / "files" / "red.png")
    out = home / "out"
    fds = Gio.UnixFDList()
    with open(picture, "rb") as f:
        input_index = fds.append(f.fileno())
    folder = os.open(out, os.O_RDONLY | os.O_DIRECTORY)
    try:
        output_index = fds.append(folder)
    finally:
        os.close(folder)
    (path,) = call(bus, "RunFds", "(sahasa{sv})",
                   ("convert:image/jpeg", [input_index], ["holiday.png"],
                    {"output_fd": GLib.Variant("h", output_index)}),
                   "(o)", fd_list=fds)
    assert wait_until(lambda: path in signals.finished, 60)
    result = json.loads(signals.finished[path])
    assert result["state"] == "done", result
    assert (out / "holiday.jpg").exists()
    # The copies Pivot made of the inputs are gone.
    assert wait_until(lambda: not any((home / "cache" / "pivot" / "incoming").glob("*/*")), 10)


def test_PV2_07_run_fds_needs_somewhere_to_write(bus, service, home):
    picture = png(home / "files" / "red.png")
    fds = Gio.UnixFDList()
    with open(picture, "rb") as f:
        index = fds.append(f.fileno())
    with pytest.raises(GLib.Error) as e:
        call(bus, "RunFds", "(sahasa{sv})",
             ("convert:image/jpeg", [index], ["red.png"], {}), "(o)", fd_list=fds)
    assert error_name(e.value).endswith(".InvalidArgs")


def test_PV2_08_a_program_allowed_once_runs_without_the_window(bus, service, signals, home):
    me = os.path.basename(os.readlink("/proc/self/exe"))
    (home / "config" / "pivot").mkdir()
    (home / "config" / "pivot" / "allowed-apps.json").write_text(json.dumps([me]))
    picture = png(home / "files" / "red.png")
    _, result = run_and_wait(bus, signals, "convert:image/webp", [uri(picture)],
                             {"interactive": GLib.Variant("b", False),
                              "output_folder": GLib.Variant("s", str(home / "out"))})
    assert result["state"] == "done", result
    assert (home / "out" / "red.webp").exists()


def test_PV2_09_a_second_start_hands_its_files_to_the_running_pivot(bus, service, home):
    picture = png(home / "files" / "red.png")
    env = dict(os.environ, QT_QPA_PLATFORM="offscreen")
    second = subprocess.run([APP, str(picture)], env=env, timeout=20, capture_output=True)
    assert second.returncode == 0, second.stderr
    assert service.poll() is None


def test_PV2_10_the_service_ends_when_nothing_needs_it(bus, service):
    assert wait_until(lambda: service.poll() is not None, 15), "the idle service did not end"
    assert service.returncode == 0


def test_PV2_11_the_interface_file_matches_what_is_served(bus, service):
    xml = call(bus, "Introspect", None, None, "(s)",
               iface="org.freedesktop.DBus.Introspectable")[0]
    node = Gio.DBusNodeInfo.new_for_xml(xml)
    served = node.lookup_interface(PIVOT1)
    assert served is not None
    names = sorted(m.name for m in served.methods)
    assert names == ["GetAppearance", "GetCapabilities", "OperationsFor", "Read", "Run", "RunFds", "ShowWheel",
                     "Tools", "Wheel"]
    assert node.lookup_interface("org.freedesktop.Application") is not None


def test_PV2_12_another_host_gets_what_the_screens_ask(bus, service, home):
    """PX-T03: Wheel, Tools and Read give a host that loads Pivot's screens
    the same answers PivotHost gives Pivot's own window."""
    picture = png(home / "files" / "red.png")
    wheel = json.loads(call(bus, "Wheel", "(asb)", ([uri(picture)], False), "(s)")[0])
    ids = [p["id"] for p in wheel["petals"] + wheel["more"]]
    assert "convert:image/jpeg" in ids and wheel["count"] == 1 and wheel["centre"]
    tools = json.loads(call(bus, "Tools", "(asb)", ([uri(picture)], False), "(s)")[0])
    assert [f["name"] for f in tools["files"]] == ["red.png"] and tools["bytes"] > 0
    preview = json.loads(call(bus, "Read", "(sss)", ("preview", uri(picture), "{}"), "(s)")[0])
    assert preview.get("source", "").startswith("file://") or "error" in preview
    with pytest.raises(GLib.Error) as e:
        call(bus, "Read", "(sss)", ("everything", uri(picture), "{}"), "(s)")
    assert error_name(e.value).endswith(".InvalidArgs")


def test_PV4_01_the_shell_extension_door(bus, service):
    """The GNOME Shell extension's private calls (P4) answer; the window
    itself is checked by a person in a real session (HUMAN)."""
    shell1 = "io.github.m_umair_khan_dev.pivot.Shell1"
    call(bus, "ShowDropTarget", "(ii)", (400, 300), None, iface=shell1)
    call(bus, "HideDropTarget", None, None, None, iface=shell1)
    assert service.poll() is None
    xml = call(bus, "Introspect", None, None, "(s)",
               iface="org.freedesktop.DBus.Introspectable")[0]
    node = Gio.DBusNodeInfo.new_for_xml(xml)
    assert node.lookup_interface(shell1) is not None
