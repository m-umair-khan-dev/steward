# SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Phase 14: Check for Updates (P14-T05, ADR 0023).

A local server stands in for GitHub's releases. Test builds read three
variables the release build ignores: STEWARD_UPDATE_URL (where to ask),
STEWARD_TEST_EDITION (which edition to be) and STEWARD_UPDATE_INSTALLER (a
stand-in for `pkexec apt-get install`, which notes the file it was given).
STEWARD_UPDATE_DELAY sets the first automatic check to one second after
start, not 45.

Each edition must be offered its own file and nothing else; the snap is
told the Snap Store brings it; a download that fails its checksum installs
nothing; Skip This Version hides the button until a newer version comes;
"never" turns the automatic check off but Check Now still works.
"""

import hashlib
import json
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

import pytest

from harness.app import App
from harness.settings import steward
from harness.wait import wait_for

NEW = "9.9.0"
KEYS = ("update-check", "update-last-check", "update-skipped")


class Releases:
    """A stand-in for api.github.com and the release downloads. It notes
    every path asked for, so a test can tell what Steward fetched."""

    def __init__(self) -> None:
        self.files: dict[str, bytes] = {}
        self.asked: list[str] = []
        outer = self

        class Handler(BaseHTTPRequestHandler):
            def do_GET(self) -> None:  # noqa: N802 (http.server's name)
                outer.asked.append(self.path)
                body = outer.files.get(self.path)
                if body is None:
                    self.send_response(404)
                    self.end_headers()
                    return
                self.send_response(200)
                self.send_header("Content-Length", str(len(body)))
                self.end_headers()
                self.wfile.write(body)

            def log_message(self, *args) -> None:
                pass

        self.server = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
        self.base = f"http://127.0.0.1:{self.server.server_port}"
        threading.Thread(target=self.server.serve_forever, daemon=True).start()

    @property
    def latest(self) -> str:
        return f"{self.base}/latest"

    def publish(self, version: str, files: dict[str, bytes], sums: dict[str, bytes] | None = None,
                notes: str = "") -> None:
        """A release with these files. SHA256SUMS lists the .debs; each
        .flatpak gets its own .sha256. `sums` replaces a file's listed bytes
        (to make a checksum that doesn't match)."""
        sums = sums or {}
        listed = {name: sums.get(name, body) for name, body in files.items()}
        assets = dict(files)
        debs = [n for n in files if n.endswith(".deb")]
        if debs:
            assets["SHA256SUMS"] = "".join(
                f"{hashlib.sha256(listed[n]).hexdigest()}  {n}\n" for n in debs).encode()
        for name in [n for n in files if n.endswith(".flatpak")]:
            assets[f"{name}.sha256"] = f"{hashlib.sha256(listed[name]).hexdigest()}  {name}\n".encode()
        self.files = {f"/download/{name}": body for name, body in assets.items()}
        self.files["/latest"] = json.dumps({
            "tag_name": f"v{version}", "draft": False, "prerelease": False,
            "html_url": f"{self.base}/release/v{version}",
            "published_at": "2026-12-20T10:00:00Z",
            "body": notes or "## Steward\n\n- **Faster folders**\n- Fixed a crash in Tabs\n",
            "assets": [{"name": n, "size": len(b), "browser_download_url": f"{self.base}/download/{n}"}
                       for n, b in assets.items()],
        }).encode()

    def downloads(self) -> list[str]:
        return [p.removeprefix("/download/") for p in self.asked if p.startswith("/download/")]

    def close(self) -> None:
        self.server.shutdown()


def every_edition(version: str = NEW) -> dict[str, bytes]:
    """A release like the real ones: three .debs, the snap and the Flatpak,
    each with different bytes so the test can tell which was installed."""
    names = [f"steward_{version}-1.ubuntu{u}_amd64.deb" for u in ("24.04", "26.04", "26.10")]
    names += [f"steward_{version}_amd64.snap", f"steward_{version}_x86_64.flatpak"]
    return {n: f"package {n}\n".encode() * 2000 for n in names}


@pytest.fixture
def releases(session, home):
    server = Releases()
    reset(session, home)
    yield server
    server.close()
    reset(session, home)


def reset(session, home) -> None:
    """Each test has its own settings; this makes the starting point explicit."""
    for key in KEYS:
        steward(App(session, home), "reset", key)


@pytest.fixture
def installer(tmp_path):
    """The stand-in for `pkexec apt-get install -y FILE`: it notes the file."""
    mark = tmp_path / "installed"
    script = tmp_path / "install.sh"
    script.write_text(f'#!/bin/sh\ncp "$1" "{mark}.bytes"\nprintf "%s" "$1" > "{mark}"\n')
    script.chmod(0o755)
    return mark, script


def start(app_factory, releases, edition: str, installer=None, delay: str = "1"):
    env = {"STEWARD_UPDATE_URL": releases.latest, "STEWARD_TEST_EDITION": edition,
           "STEWARD_UPDATE_DELAY": delay}
    if installer:
        env["STEWARD_UPDATE_INSTALLER"] = str(installer[1])
    return app_factory(extra_env=env)


def update(app) -> dict:
    return app.state()["update"]


def phase_is(app, phase: str) -> dict:
    return wait_for(lambda: (u := update(app))["phase"] == phase and u, f"the update phase {phase!r}",
                    timeout=30)


# --- E14-13 ----------------------------------------------------------------------------

@pytest.mark.parametrize("ubuntu", ["24.04", "26.10"])
def test_E14_13_each_ubuntu_gets_its_own_deb(ubuntu, app_factory, releases, installer):
    """The daily check finds the new version by itself and shows only the
    quiet Update button; the button opens Software Update, and Download and
    Install fetches this release's .deb, checks it and hands it to apt."""
    files = every_edition()
    releases.publish(NEW, files)
    app = start(app_factory, releases, f"ubuntu-{ubuntu}", installer)

    u = phase_is(app, "available")
    assert u["badge"] and u["latest"] == NEW and u["canInstall"]
    assert u["edition"] == f"ubuntu-{ubuntu}"
    assert not app.state()["dialog"], "an automatic check never opens a dialog"
    assert u["highlights"] == ["Faster folders", "Fixed a crash in Tabs"]

    app.a11y_click(f"Update to Steward {NEW}", role="button")
    wait_for(lambda: app.state()["dialog"] == "update", "Software Update")
    names = app.a11y_names()
    assert f"Steward {NEW} is available" in names
    app.a11y_click("Download and Install", role="button")
    phase_is(app, "installed")

    mark, _ = installer
    wanted = f"steward_{NEW}-1.ubuntu{ubuntu}_amd64.deb"
    assert Path(mark.read_text()).name == wanted, "apt was given this release's own .deb"
    assert Path(f"{mark}.bytes").read_bytes() == files[wanted], "the file as published"
    assert releases.downloads() == ["SHA256SUMS", wanted], "nothing else was downloaded"
    wait_for(lambda: "Restart Steward" in app.a11y_names(), "Restart Steward offered")


def test_E14_13_an_edition_without_its_file_is_not_offered(app_factory, releases):
    """A release that has no .deb for 26.04 is not offered to 26.04."""
    files = {n: b for n, b in every_edition().items() if "26.04" not in n}
    releases.publish(NEW, files)
    app = start(app_factory, releases, "ubuntu-26.04")
    u = phase_is(app, "current")
    assert not u["badge"] and not u["available"]
    assert f"Update to Steward {NEW}" not in app.a11y_names()


def test_E14_13_the_flatpak_opens_in_the_software_installer(session, home, app_factory, releases, tmp_path):
    """The Flatpak edition downloads the .flatpak, checks it against its
    .sha256, then opens it with the system's handler for Flatpak bundles."""
    mark = tmp_path / "opened"
    script = tmp_path / "software.sh"
    script.write_text(f'#!/bin/sh\nprintf "%s" "$1" > "{mark}"\n')
    script.chmod(0o755)
    apps = home.path / ".local" / "share" / "applications"
    apps.mkdir(parents=True, exist_ok=True)
    (apps / "fake-software.desktop").write_text(
        "[Desktop Entry]\nType=Application\nName=Fake Software\n"
        f"Exec={script} %f\nMimeType=application/vnd.flatpak;\n")
    (apps / "mimeinfo.cache").write_text("[MIME Cache]\napplication/vnd.flatpak=fake-software.desktop;\n")
    config = home.path / ".config"
    config.mkdir(exist_ok=True)
    (config / "mimeapps.list").write_text("[Default Applications]\napplication/vnd.flatpak=fake-software.desktop;\n")

    releases.publish(NEW, every_edition())
    app = start(app_factory, releases, "flatpak")
    phase_is(app, "available")
    app.action("win.update-show")
    wait_for(lambda: app.state()["dialog"] == "update", "Software Update")
    app.a11y_click("Download and Install", role="button")
    phase_is(app, "opened")
    wanted = f"steward_{NEW}_x86_64.flatpak"
    wait_for(lambda: mark.exists(), "the software installer to open")
    assert Path(mark.read_text()).name == wanted
    assert releases.downloads() == [f"{wanted}.sha256", wanted]


def test_E14_13_the_snap_is_told_the_store_brings_it(app_factory, releases):
    """snapd refreshes the snap itself: Steward says so and downloads nothing."""
    releases.publish(NEW, every_edition())
    app = start(app_factory, releases, "snap")
    u = phase_is(app, "available")
    assert u["badge"] and not u["canInstall"]
    app.action("win.update-show")
    wait_for(lambda: app.state()["dialog"] == "update", "Software Update")
    names = wait_for(lambda: (n := app.a11y_names()) and
                     "The Snap Store installs it for you, usually within a day of its release." in n and n,
                     "the Snap Store note")
    assert "Download and Install" not in names
    assert releases.downloads() == []


# --- E14-14 ----------------------------------------------------------------------------

def test_E14_14_up_to_date_from_the_main_menu(app_factory, releases):
    """Main menu › Check for Updates… opens the dialog, which checks there
    and then: this version is the newest."""
    app = start(app_factory, releases, "ubuntu-24.04", delay="3600")
    current = update(app)["current"]
    releases.publish(current, every_edition(current))
    app.mouse_click("Main menu", role="button")
    app.mouse_click("Check for Updates…", role="menu item")
    wait_for(lambda: app.state()["dialog"] == "update", "Software Update")
    u = phase_is(app, "current")
    assert not u["badge"]
    wait_for(lambda: "Steward is up to date" in app.a11y_names(), "the up-to-date heading")
    assert u["lastChecked"] == "Today"
    app.press("escape")
    wait_for(lambda: not app.state()["dialog"], "the dialog to close")


def test_E14_14_a_bad_checksum_installs_nothing(app_factory, releases, installer):
    files = every_edition()
    wanted = f"steward_{NEW}-1.ubuntu24.04_amd64.deb"
    releases.publish(NEW, files, sums={wanted: b"not what was published"})
    app = start(app_factory, releases, "ubuntu-24.04", installer)
    phase_is(app, "available")
    app.action("win.update-install")
    u = phase_is(app, "failed")
    assert "checksum" in u["error"]
    mark, _ = installer
    assert not mark.exists(), "apt was never called"
    env = app.env()
    cache = Path(env.get("XDG_CACHE_HOME") or Path(env["HOME"]) / ".cache") / "steward" / "updates"
    assert not (cache / wanted).exists() and not (cache / f"{wanted}.part").exists(), \
        "the broken download is not left behind"


# --- E14-15 ----------------------------------------------------------------------------

def test_E14_15_skip_this_version(app_factory, releases):
    """Skip This Version hides the button, also after a restart; a newer
    version brings it back."""
    releases.publish(NEW, every_edition())
    app = start(app_factory, releases, "ubuntu-24.04")
    phase_is(app, "available")
    app.action("win.update-show")
    wait_for(lambda: app.state()["dialog"] == "update", "Software Update")
    app.a11y_click("Skip This Version", role="button")
    wait_for(lambda: not update(app)["badge"], "the button gone")
    assert f"Update to Steward {NEW}" not in app.a11y_names()

    app.stop()
    app = start(app_factory, releases, "ubuntu-24.04")
    # The check is due again only tomorrow, so ask now: still skipped.
    app.action("win.update-check")
    u = phase_is(app, "available")
    assert not u["badge"]
    app.press("escape")

    newer = "9.9.1"
    releases.publish(newer, every_edition(newer))
    app.action("win.update-check")
    wait_for(lambda: update(app)["latest"] == newer and update(app)["badge"], "the newer version's button")


# --- E14-16 ----------------------------------------------------------------------------

def test_E14_16_how_often_and_check_now(session, home, app_factory, releases):
    """Preferences › General › Updates: weekly, monthly or never. "Never"
    stops the automatic check (Steward logs that it skipped it); Check Now
    still asks."""
    releases.publish(NEW, every_edition())
    steward(App(session, home), "set", "update-check", "'never'")
    app = start(app_factory, releases, "ubuntu-24.04")
    wait_for(lambda: "update check: automatic checks are off" in app.log_text(), "the skipped check")
    assert releases.asked == [], "nothing was asked"
    assert update(app)["frequency"] == "never"

    app.action("app.preferences")
    wait_for(lambda: app.state()["active_window"]["dialog"], "Preferences")
    wait_for(lambda: app.find_node("Check Now", within="Preferences"), "the Updates section")
    app.a11y_click("Check Now", within="Preferences")
    wait_for(lambda: app.state()["dialog"] == "update", "Software Update")
    phase_is(app, "available")
    assert releases.asked[:1] == ["/latest"]
    wait_for(lambda: "Automatic checks are off · Last checked: Today" in app.a11y_names(),
             "the dialog says automatic checks are off")

    for value in ("weekly", "monthly", "daily"):
        steward(app, "set", "update-check", f"'{value}'")
        wait_for(lambda: update(app)["frequency"] == value, f"{value} shown")
