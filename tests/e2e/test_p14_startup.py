# SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Phase 14: the window does not wait for the indexer to start, and what
it shows about the disk stays current (P14-T62).

At login the indexer's service takes several seconds to come up. The
window used to wait for it, up to 7 s, then took the slow start for a
missing indexer and started a second copy of its own.
"""

import os
from pathlib import Path

from gi.repository import Gio

from harness.app import DEFAULT_BIN
from harness.wait import wait_for

SERVICE = "io.github.m_umair_khan_dev.steward.Indexer"


def test_E14_31_a_slow_indexer_service_is_waited_for_not_replaced(app_factory, home, session):
    # An indexer service like the installed one, but 10 s slow to start.
    indexer = Path(os.environ.get("STEWARD_BIN", DEFAULT_BIN)).parent / "steward-indexer"
    pid_file = home.path.parent / "slow-indexer.pid"
    script = home.path.parent / "slow-indexer"
    script.write_text(
        "#!/bin/sh\n"
        f"echo $$ > '{pid_file}'\n"
        "sleep 10\n"
        f"exec env STEWARD_E2E=1 STEWARD_LOG=debug '{indexer}'\n")
    script.chmod(0o755)
    services = home.path / ".local" / "share" / "dbus-1" / "services"
    services.mkdir(parents=True, exist_ok=True)
    (services / f"{SERVICE}.service").write_text(
        f"[D-BUS Service]\nName={SERVICE}\nExec={script}\n")
    # The test's bus started before this folder existed, so it is told to
    # read its service folders again (the harness points it at the test
    # home's); it answers once it has.
    bus = Gio.DBusConnection.new_for_address_sync(
        session.bus_address,
        Gio.DBusConnectionFlags.AUTHENTICATION_CLIENT
        | Gio.DBusConnectionFlags.MESSAGE_BUS_CONNECTION, None, None)
    bus.call_sync("org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus",
                  "ReloadConfig", None, None, Gio.DBusCallFlags.NONE, 5000, None)
    bus.close_sync(None)

    app = app_factory()
    # The window answers while the service is still starting.
    assert app.state()["index"] is not None
    wait_for(pid_file.exists, "the bus to start the slow service")

    # The indexer that comes up is the service's, not a copy of the app's own.
    started = int(pid_file.read_text())
    status = wait_for(lambda: (s := app.index_status()) and s, "the slow indexer", timeout=40)
    assert status["pid"] == started, "the app started a second indexer"

    log = app.log_text()
    assert "steward-indexer not found" not in log
    assert "has not responded" not in log


def test_E14_32_free_space_follows_changes_made_by_other_programs(app, home):
    # The sidebar's disk bar was read once, when the window opened, and
    # showed that figure for the rest of the session (P14-T62).
    def usage():
        return app.state()["sidebar"]["usage"]

    before = wait_for(lambda: usage() or None, "the disk use in the sidebar")
    # Another program takes 256 MB of the disk.
    with open(home.path / "e14-32.bin", "wb") as big:
        os.posix_fallocate(big.fileno(), 0, 256 * 1024 * 1024)
    wait_for(lambda: usage() > before, "the sidebar to show the disk filling", timeout=45)
