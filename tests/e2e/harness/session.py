# SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""A private D-Bus session and headless Wayland compositor for one test."""

import os
import signal
import subprocess
from pathlib import Path

REPO = Path(__file__).resolve().parents[3]
START_COMPOSITOR = REPO / "docker" / "scripts" / "start-compositor"
# Which GPU the compositor and the app draw on, set by docker/compose.gpu*.yaml
# (make e2e gpu=...). Unset, Mesa picks: the processor when the container has
# no /dev/dri.
GPU_ENV = (
    "LIBGL_ALWAYS_SOFTWARE",
    "DRI_PRIME",
    "MESA_LOADER_DRIVER_OVERRIDE",
    "__NV_PRIME_RENDER_OFFLOAD",
    "__GLX_VENDOR_LIBRARY_NAME",
    "__EGL_VENDOR_LIBRARY_FILENAMES",
)


class Session:
    def __init__(self, root: Path, home: Path, screen: str = "1280x800") -> None:
        # The virtual screen, WIDTHxHEIGHT (@pytest.mark.screen).
        self.screen = screen
        self.root = root
        self.home = home
        self.runtime = root / "runtime"
        self.logs = root / "logs"
        self.bus_address = ""
        self.wayland_display = ""
        self._dbus: subprocess.Popen | None = None
        self._compositor_pid: int | None = None

    def base_env(self) -> dict[str, str]:
        """Environment for every process in the session. Nothing from the
        outer environment leaks in except PATH, so tests are reproducible."""
        env = {
            "PATH": os.environ.get("PATH", "/usr/bin:/bin"),
            "HOME": str(self.home),
            "XDG_RUNTIME_DIR": str(self.runtime),
            "LANG": "C.UTF-8",
            "LC_ALL": "C.UTF-8",
            "NO_AT_BRIDGE": "0",
        }
        # STEWARD_OTLP: development traces (make observe); off when unset.
        # The rest choose the GPU (make e2e gpu=..., tests/README.md).
        for key in ("STEWARD_COMPOSITOR", "STEWARD_OTLP", *GPU_ENV):
            if os.environ.get(key):
                env[key] = os.environ[key]
        if self.bus_address:
            env["DBUS_SESSION_BUS_ADDRESS"] = self.bus_address
        if self.wayland_display:
            env["WAYLAND_DISPLAY"] = self.wayland_display
            env["GDK_BACKEND"] = "wayland"
        return env

    def start(self) -> None:
        self.runtime.mkdir(parents=True)
        os.chmod(self.runtime, 0o700)
        self.logs.mkdir(parents=True)

        self._dbus = subprocess.Popen(
            ["dbus-daemon", "--session", "--nofork", "--nopidfile",
             f"--address=unix:path={self.runtime}/bus", "--print-address=1"],
            stdout=subprocess.PIPE, stderr=open(self.logs / "dbus.log", "wb"),
            # Without XDG_DATA_HOME the bus finds the user's service files
            # through the account's home in the user database, not $HOME:
            # it would read the container user's real home, not the test's.
            env=self.base_env() | {"XDG_DATA_HOME": str(self.home / ".local" / "share")},
            text=True,
        )
        assert self._dbus.stdout is not None
        self.bus_address = self._dbus.stdout.readline().strip()
        if not self.bus_address:
            raise RuntimeError("dbus-daemon did not report an address; see dbus.log")

        # The compositor keeps its caches (e.g. Mesa's shader cache) outside the
        # test home, so checks that the home is unchanged only see the app.
        compositor_cache = self.root / "compositor-cache"
        compositor_cache.mkdir()
        env = self.base_env() | {
            "COMPOSITOR_LOG": str(self.logs / "compositor.log"),
            "XDG_CACHE_HOME": str(compositor_cache),
            # Mutter keeps session state under XDG_DATA_HOME: not in the test home.
            "XDG_DATA_HOME": str(compositor_cache / "data"),
            "MESA_SHADER_CACHE_DIR": str(compositor_cache / "mesa"),
            "STEWARD_SCREEN": self.screen,
        }
        result = subprocess.run([str(START_COMPOSITOR)], env=env, capture_output=True, text=True,
                                timeout=30)
        if result.returncode != 0:
            raise RuntimeError(f"compositor did not start: {result.stderr.strip()}")
        pid, socket = result.stdout.split()
        self._compositor_pid = int(pid)
        self.wayland_display = socket

    def stop(self) -> None:
        if self._compositor_pid:
            try:
                os.kill(self._compositor_pid, signal.SIGTERM)
            except ProcessLookupError:
                pass
            self._compositor_pid = None
        if self._dbus and self._dbus.poll() is None:
            self._dbus.terminate()
            try:
                self._dbus.wait(timeout=5)
            except subprocess.TimeoutExpired:
                self._dbus.kill()
