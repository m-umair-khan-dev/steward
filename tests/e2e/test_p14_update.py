# SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Phase 14: Check for Updates (P14-T05, ADR 0023).

A local server stands in for GitHub's releases: the API, and the release's
web page with its files (the fallback). Test builds read variables the
release build ignores: STEWARD_UPDATE_URL and STEWARD_UPDATE_PAGE_URL (where
to ask), STEWARD_TEST_EDITION (which edition to be) and
STEWARD_UPDATE_INSTALLER (a stand-in for `pkexec apt-get install`, which
notes the file it was given).
STEWARD_UPDATE_DELAY sets the first automatic check to one second after
start, not 45. STEWARD_UPDATE_HELPER stands in for `pkexec
steward-update-helper VERB` (automatic updates, P14-T14, ADR 0024).

Each edition must be offered its own file and nothing else; the snap is
told the Snap Store brings it; a download that fails its checksum installs
nothing; Skip This Version hides the button until a newer version comes;
"never" turns the automatic check off but Check Now still works.
"""

import hashlib
import json
import socket
import socketserver
import threading
import time
import urllib.parse
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

import pytest
from gi.repository import GLib

from harness.app import App
from harness.settings import gsettings, steward
from harness.wait import wait_for

NEW = "9.9.0"
KEYS = ("update-check", "update-last-check", "update-skipped", "update-auto")


class Releases:
    """A stand-in for api.github.com and the release downloads. It notes
    every path asked for, so a test can tell what Steward fetched."""

    def __init__(self) -> None:
        self.files: dict[str, bytes] = {}
        self.asked: list[str] = []
        # Path -> (status, headers): redirects and refusals.
        self.answers: dict[str, tuple[int, dict[str, str]]] = {}
        outer = self

        class Handler(BaseHTTPRequestHandler):
            def do_GET(self) -> None:  # noqa: N802 (http.server's name)
                outer.asked.append(self.path)
                if self.path in outer.answers:
                    status, headers = outer.answers[self.path]
                    self.send_response(status)
                    for name, value in headers.items():
                        self.send_header(name, value)
                    self.send_header("Content-Length", "0")
                    self.end_headers()
                    return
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

    @property
    def page(self) -> str:
        """The release page's "latest" address, like
        github.com/<repo>/releases/latest."""
        return f"{self.base}/r/releases/latest"

    def limit_api(self, wait: int = 600) -> None:
        """The API answers as GitHub does when this network's hourly limit
        is used up."""
        self.answers["/latest"] = (403, {"x-ratelimit-remaining": "0",
                                         "x-ratelimit-reset": str(int(time.time()) + wait)})

    def take_down_page(self) -> None:
        for path in [p for p in self.files if p.startswith("/r/")]:
            del self.files[path]
        self.answers.pop("/r/releases/latest", None)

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
        for name in [n for n in files if n.endswith((".flatpak", ".pkg.tar.zst"))]:
            assets[f"{name}.sha256"] = f"{hashlib.sha256(listed[name]).hexdigest()}  {name}\n".encode()
        self.files = {f"/download/{name}": body for name, body in assets.items()}
        # The web page: "latest" redirects to the tag, whose files sit in
        # releases/download/<tag>/.
        self.answers.pop("/latest", None)
        self.answers["/r/releases/latest"] = (302, {"Location": f"/r/releases/tag/v{version}"})
        self.files[f"/r/releases/tag/v{version}"] = b"<html>Steward</html>"
        for name, body in assets.items():
            self.files[f"/r/releases/download/v{version}/{name}"] = body
        self.files["/latest"] = json.dumps({
            "tag_name": f"v{version}", "draft": False, "prerelease": False,
            "html_url": f"{self.base}/release/v{version}",
            "published_at": "2026-12-20T10:00:00Z",
            "body": notes or "## What's new in Steward\n\n- **Faster folders**\n- Fixed a crash in Tabs\n",
            "assets": [{"name": n, "size": len(b), "browser_download_url": f"{self.base}/download/{n}"}
                       for n, b in assets.items()],
        }).encode()

    def downloads(self) -> list[str]:
        return [p.rsplit("/", 1)[1] for p in self.asked
                if p.startswith(("/download/", "/r/releases/download/"))]

    def close(self) -> None:
        self.server.shutdown()


def every_edition(version: str = NEW) -> dict[str, bytes]:
    """A release like the real ones: three .debs, the snap, the Flatpak and the Arch package,
    each with different bytes so the test can tell which was installed."""
    names = [f"steward_{version}-1.ubuntu{u}_amd64.deb" for u in ("24.04", "26.04", "26.10")]
    names += [f"steward_{version}_amd64.snap", f"steward_{version}_x86_64.flatpak",
              f"steward-file-manager-{version}-1-x86_64.pkg.tar.zst"]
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
    env = {"STEWARD_UPDATE_URL": releases.latest, "STEWARD_UPDATE_PAGE_URL": releases.page,
           "STEWARD_TEST_EDITION": edition, "STEWARD_UPDATE_DELAY": delay}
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


# --- E14-17: GitHub's limit, and no connection --------------------------------

def test_E14_17_a_rate_limited_api_falls_back_to_the_release_page(app_factory, releases, installer):
    """GitHub allows 60 unsigned API requests an hour per network. When the
    API refuses, the check reads the release's web page and its SHA256SUMS
    instead, and the update installs as usual, checksum and all."""
    releases.publish(NEW, every_edition())
    releases.limit_api()
    app = start(app_factory, releases, "ubuntu-24.04", installer)

    u = phase_is(app, "available")
    assert u["latest"] == NEW and u["badge"] and u["problem"] == ""
    assert "/latest" in releases.asked and "/r/releases/latest" in releases.asked
    assert u["highlights"] == [], "the page gives no notes"
    assert u["page"].endswith(f"/r/releases/tag/v{NEW}")

    app.action("win.update-show")
    wait_for(lambda: app.state()["dialog"] == "update", "Software Update")
    app.a11y_click("Download and Install", role="button")
    phase_is(app, "installed")
    mark, _ = installer
    wanted = f"steward_{NEW}-1.ubuntu24.04_amd64.deb"
    assert Path(mark.read_text()).name == wanted
    assert Path(f"{mark}.bytes").read_bytes() == every_edition()[wanted]
    assert f"r/releases/download/v{NEW}/{wanted}" in " ".join(releases.asked)


def test_E14_17_when_both_fail_the_reason_is_kept(app_factory, releases):
    """With the API limited and the page gone too, the check fails with the
    same message as before; the app keeps why (for a later dialog), with
    GitHub's wait in minutes, and logs it."""
    releases.publish(NEW, every_edition())
    releases.limit_api(wait=600)
    releases.take_down_page()
    app = start(app_factory, releases, "ubuntu-24.04")
    u = phase_is(app, "failed")
    assert u["error"] == "Steward could not reach GitHub. Check your connection and try again."
    assert u["problem"] == "rate-limited"
    assert 9 <= u["retryMinutes"] <= 10
    assert "update check failed: GitHub is limiting requests" in app.log_text()


def test_E14_17_no_connection_is_told_apart(app_factory, releases):
    """Nothing listening: the reason is "offline", with no wait."""
    releases.publish(NEW, every_edition())
    closed = socket.socket()
    closed.bind(("127.0.0.1", 0))
    port = closed.getsockname()[1]
    closed.close()  # a port nobody listens on
    app = app_factory(extra_env={"STEWARD_UPDATE_URL": f"http://127.0.0.1:{port}/latest",
                                 "STEWARD_UPDATE_PAGE_URL": f"http://127.0.0.1:{port}/r/releases/latest",
                                 "STEWARD_TEST_EDITION": "ubuntu-24.04", "STEWARD_UPDATE_DELAY": "1"})
    u = phase_is(app, "failed")
    assert u["problem"] == "offline" and u["retryMinutes"] is None


# --- E14-18: the system's proxy -------------------------------------------------

class Proxy:
    """A small HTTP proxy that notes each request and passes it on (CONNECT
    tunnels, and plain absolute-URL requests)."""

    def __init__(self) -> None:
        self.seen: list[str] = []
        outer = self

        def pipe(source, target) -> None:
            try:
                while chunk := source.recv(65536):
                    target.sendall(chunk)
            except OSError:
                pass
            finally:
                try:
                    target.shutdown(socket.SHUT_WR)
                except OSError:
                    pass

        class Handler(socketserver.BaseRequestHandler):
            def handle(self) -> None:
                client = self.request
                data = b""
                while b"\r\n\r\n" not in data:
                    chunk = client.recv(4096)
                    if not chunk:
                        return
                    data += chunk
                head, _, rest = data.partition(b"\r\n\r\n")
                lines = head.split(b"\r\n")
                method, target, _ = lines[0].decode().split(" ", 2)
                outer.seen.append(f"{method} {target}")
                if method == "CONNECT":
                    host, port = target.rsplit(":", 1)
                    upstream = socket.create_connection((host, int(port)), timeout=10)
                    client.sendall(b"HTTP/1.1 200 Connection established\r\n\r\n")
                    if rest:
                        upstream.sendall(rest)
                else:
                    url = urllib.parse.urlsplit(target)
                    upstream = socket.create_connection((url.hostname, url.port or 80), timeout=10)
                    path = (url.path or "/") + (f"?{url.query}" if url.query else "")
                    lines[0] = f"{method} {path} HTTP/1.1".encode()
                    upstream.sendall(b"\r\n".join(lines) + b"\r\n\r\n" + rest)
                back = threading.Thread(target=pipe, args=(upstream, client), daemon=True)
                back.start()
                pipe(client, upstream)
                back.join(timeout=30)
                upstream.close()

        socketserver.ThreadingTCPServer.daemon_threads = True
        self.server = socketserver.ThreadingTCPServer(("127.0.0.1", 0), Handler)
        self.port = self.server.server_address[1]
        threading.Thread(target=self.server.serve_forever, daemon=True).start()

    def close(self) -> None:
        self.server.shutdown()


def test_E14_18_checks_go_through_the_gnome_proxy(session, home, app_factory, releases, installer):
    """A network that needs a proxy: GNOME's setting (Settings › Network ›
    Proxy) is used for the check and the download."""
    proxy = Proxy()
    try:
        releases.publish(NEW, every_edition())
        probe = App(session, home)
        system = "org.gnome.system.proxy"
        gsettings(probe, "set", system, "ignore-hosts", "[]")
        gsettings(probe, "set", f"{system}.http", "host", "'127.0.0.1'")
        gsettings(probe, "set", f"{system}.http", "port", str(proxy.port))
        gsettings(probe, "set", system, "mode", "'manual'")
        env = {"STEWARD_UPDATE_URL": releases.latest, "STEWARD_UPDATE_PAGE_URL": releases.page,
               "STEWARD_TEST_EDITION": "ubuntu-24.04", "STEWARD_UPDATE_DELAY": "1",
               "STEWARD_UPDATE_INSTALLER": str(installer[1]), "XDG_CURRENT_DESKTOP": "GNOME"}
        app = app_factory(extra_env=env)
        u = phase_is(app, "available")
        assert u["latest"] == NEW
        port = str(releases.server.server_port)
        checked = [seen for seen in proxy.seen if port in seen]
        assert checked, f"the check bypassed the proxy: {proxy.seen}"

        app.action("win.update-install")
        phase_is(app, "installed")
        # The checksum list and the package came through it too.
        later = [seen for seen in proxy.seen if port in seen]
        assert len(later) >= len(checked) + 2, proxy.seen
    finally:
        proxy.close()


# --- E14-19: Install updates automatically (P14-T14, ADR 0024) -------------------------

@pytest.fixture
def helper(tmp_path):
    """The stand-in for `pkexec steward-update-helper VERB`: it notes each
    verb, and says no to the ones listed in the file `refuse`."""
    log = tmp_path / "helper.log"
    refuse = tmp_path / "refuse"
    refuse.write_text("")
    script = tmp_path / "helper.sh"
    script.write_text(f'#!/bin/sh\necho "$1" >> "{log}"\n'
                      f'grep -qx "$1" "{refuse}" && exit 1\nexit 0\n')
    script.chmod(0o755)
    return log, refuse, script


def s(text: str) -> GLib.Variant:
    return GLib.Variant("s", text)


def verbs(log: Path) -> list[str]:
    return log.read_text().split() if log.exists() else []


def start_auto(app_factory, releases, edition: str, helper, **extra):
    env = {"STEWARD_UPDATE_URL": releases.latest, "STEWARD_UPDATE_PAGE_URL": releases.page,
           "STEWARD_TEST_EDITION": edition, "STEWARD_UPDATE_DELAY": "1",
           "STEWARD_UPDATE_HELPER": str(helper[2]), **extra}
    return app_factory(extra_env=env)


def auto_switch_in_preferences(app):
    app.action("app.preferences")
    wait_for(lambda: app.state()["dialog"] == "preferences", "Preferences")
    app.a11y_click("Install updates automatically")


def test_E14_19_turning_it_on_asks_once_then_the_deb_installs_itself(app_factory, releases, helper):
    """Off at first. Turning it on runs the helper's `enable` (Ubuntu's one
    password question); the waiting update then installs with no click and
    no further password, and Restart Steward is offered."""
    log, _, _ = helper
    releases.publish(NEW, every_edition())
    app = start_auto(app_factory, releases, "ubuntu-24.04", helper)
    u = phase_is(app, "available")
    assert u["auto"] is False and u["canInstall"], "off until the person turns it on"
    assert verbs(log) == [], "nothing runs as root before consent"

    auto_switch_in_preferences(app)
    phase_is(app, "installed")
    assert verbs(log) == ["enable", "install"]
    u = update(app)
    assert u["auto"] is True and u["badge"], "the quiet button says it is in"
    assert releases.downloads() == [], "the helper fetches the release itself, not Steward"
    app.press("escape")
    # Keys reach the app through the compositor a moment after a direct
    # action: let Escape close Preferences first, or it closes the update
    # dialog opened next (seen on CI).
    wait_for(lambda: app.state()["dialog"] != "preferences", "Preferences closed")
    app.action("win.update-show")
    wait_for(lambda: "Restart Steward" in app.a11y_names(), "Restart Steward offered")


def test_E14_19_a_refused_password_keeps_it_off(app_factory, releases, helper):
    """If Ubuntu's password question is cancelled, it stays off and says so."""
    log, refuse, _ = helper
    refuse.write_text("enable\n")
    releases.publish(NEW, every_edition())
    app = start_auto(app_factory, releases, "ubuntu-26.10", helper)
    phase_is(app, "available")
    auto_switch_in_preferences(app)
    wait_for(lambda: verbs(log) == ["enable"] and not update(app)["autoPending"], "the helper's answer")
    u = update(app)
    assert u["auto"] is False and u["phase"] == "available", "nothing installed"
    assert steward(app, "get", "update-auto") == "false"


def test_E14_19_turning_it_off_takes_the_permission_back(session, home, app_factory, releases, helper):
    """Off again: the helper's `disable` removes the rule; checks still run,
    installs wait for a click."""
    log, _, _ = helper
    steward(App(session, home), "set", "update-auto", "true")
    app = start_auto(app_factory, releases, "ubuntu-24.04", helper, STEWARD_UPDATE_DELAY="600")
    app.action("win.update-auto", s("false"))
    wait_for(lambda: verbs(log) == ["disable"], "the helper's disable")
    wait_for(lambda: update(app)["auto"] is False, "off")


def test_E14_19_the_flatpak_is_downloaded_and_waits_for_one_click(session, home, app_factory, releases, helper,
                                                                 tmp_path):
    """The Flatpak never runs anything outside its sandbox: with it on, the
    update is downloaded and checked by itself, then waits; Install Update
    hands it to the software installer."""
    log, _, _ = helper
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

    steward(App(session, home), "set", "update-auto", "true")
    releases.publish(NEW, every_edition())
    app = start_auto(app_factory, releases, "flatpak", helper)
    u = phase_is(app, "ready")
    wanted = f"steward_{NEW}_x86_64.flatpak"
    assert releases.downloads() == [f"{wanted}.sha256", wanted]
    assert u["badge"] and not mark.exists(), "ready, not opened without a click"
    assert verbs(log) == [], "no helper for the Flatpak"
    assert not app.state()["dialog"], "no pop-up"

    app.action("win.update-show")
    wait_for(lambda: app.state()["dialog"] == "update", "Software Update")
    assert f"Steward {NEW} is ready to install" in app.a11y_names()
    app.a11y_click("Install Update", role="button")
    phase_is(app, "opened")
    wait_for(lambda: mark.exists(), "the software installer to open")
    assert Path(mark.read_text()).name == wanted


# --- E14-21 ----------------------------------------------------------------------------

def test_E14_21_long_notes_scroll_and_the_buttons_stay_in_reach(app_factory, releases, installer):
    """A release's text as the Release workflow writes it (P14-T52): eight
    long lines of What's new, the install steps, then the pull requests for
    contributors. The dialog lists the eight lines as plain sentences and
    none of the pull requests; the list scrolls inside its box, and Download
    and Install is still there to click with the pointer."""
    long = ("and it keeps the selection, the scroll position and the preview where they were, "
            "even when the folder is large and the computer is slow")
    notes = (f"## What's new in Steward {NEW}\n\nA summary.\n\n"
             + "".join(f"- **Change number {n}**: {long}\n" for n in range(30, 38))
             + "\n## Install\n\n- Download the file for your Ubuntu version\n"
             + "\n## For contributors\n\n"
             + "".join(f"* P14-T{n}: a task by @someone in https://github.com/o/r/pull/{n}\n" for n in range(30, 38)))
    releases.publish(NEW, every_edition(), notes=notes)
    app = start(app_factory, releases, "ubuntu-26.10", installer)
    u = phase_is(app, "available")
    assert len(u["highlights"]) == 8, u["highlights"]
    for line in u["highlights"]:
        assert line.startswith("Change number ") and "@" not in line and "https://" not in line, line

    app.a11y_click(f"Update to Steward {NEW}", role="button")
    wait_for(lambda: app.state()["dialog"] == "update", "Software Update")
    app.mouse_click("Download and Install", role="button")
    phase_is(app, "installed")


# --- E14-29: the Arch package (P14-T56) ------------------------------------------------

def test_E14_29_the_arch_package_installs_with_pacman(app_factory, releases, installer):
    """The Arch edition downloads its .pkg.tar.zst, checks it against its
    .sha256 and hands it to pacman (`pkexec pacman -U`, here the stand-in)."""
    files = every_edition()
    releases.publish(NEW, files)
    app = start(app_factory, releases, "arch", installer)
    u = phase_is(app, "available")
    assert u["badge"] and u["canInstall"] and u["edition"] == "arch"
    app.action("win.update-show")
    wait_for(lambda: app.state()["dialog"] == "update", "Software Update")
    app.a11y_click("Download and Install", role="button")
    phase_is(app, "installed")
    mark, _ = installer
    wanted = f"steward-file-manager-{NEW}-1-x86_64.pkg.tar.zst"
    assert Path(mark.read_text()).name == wanted, "pacman was given the Arch package"
    assert Path(f"{mark}.bytes").read_bytes() == files[wanted], "the file as published"
    assert releases.downloads() == [f"{wanted}.sha256", wanted], "nothing else was downloaded"


def test_E14_29_automatic_updates_leave_the_arch_package_ready(session, home, app_factory, releases, installer):
    """With automatic updates on, the Arch package is downloaded and checked
    by itself, then waits: installing asks for the password, so it is one
    click, never done behind the person's back."""
    steward(App(session, home), "set", "update-auto", "true")
    releases.publish(NEW, every_edition())
    app = start(app_factory, releases, "arch", installer)
    u = phase_is(app, "ready")
    mark, _ = installer
    wanted = f"steward-file-manager-{NEW}-1-x86_64.pkg.tar.zst"
    assert releases.downloads() == [f"{wanted}.sha256", wanted]
    assert u["badge"] and not mark.exists(), "ready, not installed without a click"
    app.action("win.update-show")
    wait_for(lambda: app.state()["dialog"] == "update", "Software Update")
    assert "One click installs it, after your password." in " ".join(app.a11y_names())
    app.a11y_click("Install Update", role="button")
    phase_is(app, "installed")
    assert Path(mark.read_text()).name == wanted
