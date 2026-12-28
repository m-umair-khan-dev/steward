# SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Starts `pivot-app --service` on the private session bus that
`dbus-run-session` gives the test run, and waits for it on the bus."""

import os
import subprocess

import gi
import pytest

gi.require_version("Gio", "2.0")
from gi.repository import Gio, GLib  # noqa: E402

BUS_NAME = "io.github.m_umair_khan_dev.pivot"
PATH = "/io/github/m_umair_khan_dev/pivot"
PIVOT1 = "io.github.m_umair_khan_dev.Pivot1"
JOB = "io.github.m_umair_khan_dev.Pivot1.Job"
APP = os.environ.get("PIVOT_APP", "/var/cache/cargo-target/debug/pivot-app")


def wait_until(condition, timeout=20.0):
    """Runs the GLib main loop until `condition()` is true or time is up."""
    loop = GLib.MainLoop()
    result = {"ok": False}

    def check():
        if condition():
            result["ok"] = True
            loop.quit()
            return False
        return True

    def give_up():
        loop.quit()
        return False

    if condition():
        return True
    poll = GLib.timeout_add(25, check)
    limit = GLib.timeout_add(int(timeout * 1000), give_up)
    loop.run()
    for source in (poll, limit):
        ctx_source = GLib.MainContext.default().find_source_by_id(source)
        if ctx_source is not None:
            ctx_source.destroy()
    return result["ok"]


def has_owner(bus):
    reply = bus.call_sync(
        "org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus",
        "NameHasOwner", GLib.Variant("(s)", (BUS_NAME,)), GLib.VariantType("(b)"),
        Gio.DBusCallFlags.NONE, 2000, None)
    return reply.unpack()[0]


@pytest.fixture
def bus():
    return Gio.bus_get_sync(Gio.BusType.SESSION, None)


@pytest.fixture
def home(tmp_path):
    for sub in ("config", "cache", "files", "out"):
        (tmp_path / sub).mkdir()
    return tmp_path


@pytest.fixture
def service(bus, home):
    env = dict(os.environ,
               QT_QPA_PLATFORM="offscreen",
               XDG_CONFIG_HOME=str(home / "config"),
               XDG_CACHE_HOME=str(home / "cache"),
               PIVOT_IDLE_CHECK_MS="400")
    log = open(home / "pivot-app.log", "w")
    proc = subprocess.Popen([APP, "--service"], env=env, stdout=log, stderr=log)
    assert wait_until(lambda: has_owner(bus) or proc.poll() is not None), "pivot-app did not start"
    assert proc.poll() is None, (home / "pivot-app.log").read_text()
    yield proc
    if proc.poll() is None:
        proc.terminate()
        proc.wait(10)
    log.close()
    # The next test starts its own service.
    assert wait_until(lambda: not has_owner(bus), 10)


class Signals:
    """Collects Job signals by object path."""

    def __init__(self, bus):
        self.finished = {}
        self.progress = {}
        self.bus = bus
        self.ids = [
            bus.signal_subscribe(None, JOB, "Finished", None, None,
                                 Gio.DBusSignalFlags.NONE, self._finished),
            bus.signal_subscribe(None, JOB, "Progress", None, None,
                                 Gio.DBusSignalFlags.NONE, self._progress),
        ]

    def _finished(self, _bus, _sender, path, _iface, _signal, params):
        self.finished[path] = params.unpack()[0]

    def _progress(self, _bus, _sender, path, _iface, _signal, params):
        self.progress.setdefault(path, []).append(params.unpack())

    def close(self):
        for i in self.ids:
            self.bus.signal_unsubscribe(i)


@pytest.fixture
def signals(bus):
    s = Signals(bus)
    yield s
    s.close()


def png(path, size=8):
    """A tiny valid PNG, without any engine."""
    import struct
    import zlib

    def chunk(kind, data):
        body = kind + data
        return struct.pack(">I", len(data)) + body + struct.pack(">I", zlib.crc32(body) & 0xFFFFFFFF)

    raw = b"".join(b"\x00" + bytes([200, 80, 40]) * size for _ in range(size))
    data = (b"\x89PNG\r\n\x1a\n"
            + chunk(b"IHDR", struct.pack(">IIBBBBB", size, size, 8, 2, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(raw))
            + chunk(b"IEND", b""))
    path.write_bytes(data)
    return path


def uri(path):
    return Gio.File.new_for_path(str(path)).get_uri()


def call(bus, method, signature, args, reply=None, path=PATH, iface=PIVOT1, fd_list=None):
    params = GLib.Variant(signature, args) if signature else None
    if fd_list is not None:
        result, _ = bus.call_with_unix_fd_list_sync(
            BUS_NAME, path, iface, method, params,
            GLib.VariantType(reply) if reply else None,
            Gio.DBusCallFlags.NONE, 20000, fd_list, None)
        return result.unpack()
    result = bus.call_sync(BUS_NAME, path, iface, method, params,
                           GLib.VariantType(reply) if reply else None,
                           Gio.DBusCallFlags.NONE, 20000, None)
    return result.unpack() if result is not None else None


def error_name(exc):
    return Gio.DBusError.get_remote_error(exc)


def prop(bus, path, iface, name):
    return call(bus, "Get", "(ss)", (iface, name), "(v)", path=path,
                iface="org.freedesktop.DBus.Properties")[0]
