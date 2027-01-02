# SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""PX: Preferences › Extensions. Pivot's card says whether Pivot is part of
this Steward, installed on its own or missing; only a Pivot Steward can use
has a switch, and the switch is the one that turns Convert… off and on."""

import json
import subprocess
import sys
from pathlib import Path

from harness.settings import steward
from harness.wait import wait_for

from test_pv3_pivot import open_with_selection, subtitles, wheel_showing

INSTALLED = "Installed. Steward uses the Pivot installed on this computer."

# How Qt's Switch reaches the accessibility tree, by release.
SWITCH = ("check box", "toggle button", "switch")


def flip_pivot(app):
    """Presses the card's switch (not its title, which is also "Pivot")."""
    role = wait_for(lambda: next((r for r in SWITCH if app.find_node("Pivot", role=r, within="Preferences")), None),
                    "Pivot's switch")
    app.a11y_click("Pivot", role=role, within="Preferences")


def open_extensions(app):
    app.action("app.preferences")
    wait_for(lambda: app.state()["active_window"]["dialog"], "Preferences")
    app.a11y_click("Extensions", role="button", within="Preferences pages")
    wait_for(lambda: app.find_node("Extensions", role="heading", within="Preferences"), "the Extensions page")


def test_PVX_01_the_card_turns_pivot_off_and_on(app, home):
    folder = subtitles(home)
    open_with_selection(app, folder, "talk.srt")
    open_extensions(app)
    assert app.find_node("Part of this Steward.", within="Preferences")
    assert app.find_node("Tap Shift while dragging to convert", within="Preferences"), "shown while on"
    flip_pivot(app)
    wait_for(lambda: steward(app, "get", "pivot-enabled") == "false", "Pivot off")
    wait_for(lambda: not app.find_node("Tap Shift while dragging to convert", within="Preferences"),
             "the Shift switch goes with it")
    app.press("escape")
    wait_for(lambda: not app.state()["active_window"]["dialog"], "Preferences to close")
    app.action("win.pivot-convert")
    app.wait_idle()
    assert not wheel_showing(app), "nothing of Pivot while it is off"

    open_extensions(app)
    flip_pivot(app)
    wait_for(lambda: steward(app, "get", "pivot-enabled") == "true", "Pivot on again")
    app.press("escape")
    wait_for(lambda: not app.state()["active_window"]["dialog"], "Preferences to close")
    app.action("win.pivot-convert")
    wait_for(lambda: wheel_showing(app), "the wheel once it is on again")


def test_PVX_02_a_steward_without_pivot_says_whether_it_is_installed(app_factory, home):
    app = app_factory(extra_env={"STEWARD_TEST_NO_PIVOT": "1"})
    open_extensions(app)
    assert app.find_node("Not installed.", within="Preferences")
    assert not any(app.find_node("Pivot", role=r, within="Preferences") for r in SWITCH), "nothing to turn on"
    app.press("escape")
    wait_for(lambda: not app.state()["active_window"]["dialog"], "Preferences to close")

    # Pivot's package (or `make install`) puts its D-Bus service here.
    service = home / ".local" / "share" / "dbus-1" / "services" / "io.github.m_umair_khan_dev.pivot.service"
    service.parent.mkdir(parents=True, exist_ok=True)
    service.write_text("[D-BUS Service]\nName=io.github.m_umair_khan_dev.pivot\nExec=/bin/false\n")
    open_extensions(app)
    wait_for(lambda: app.find_node(INSTALLED, within="Preferences"), "the card sees the installed Pivot")


def stand_in(tmp_path, home, works: bool):
    """The stand-in for `pkexec steward-update-helper install-pivot`: it
    notes the verb and, if it works, puts Pivot's D-Bus service where its
    package would (here, the test home's data folder)."""
    log = tmp_path / "helper.log"
    service = home / ".local" / "share" / "dbus-1" / "services" / "io.github.m_umair_khan_dev.pivot.service"
    script = tmp_path / "helper.sh"
    body = f'#!/bin/sh\necho "$1" >> "{log}"\n'
    if works:
        body += (f'mkdir -p "{service.parent}"\n'
                 f'printf "[D-BUS Service]\\nName=io.github.m_umair_khan_dev.pivot\\nExec=/bin/false\\n" > "{service}"\n')
    body += "exit 0\n" if works else "exit 1\n"
    script.write_text(body)
    script.chmod(0o755)
    return log, script


def test_PVX_03_install_pivot_from_the_card(app_factory, home, tmp_path):
    log, script = stand_in(tmp_path, home, works=False)
    app = app_factory(extra_env={"STEWARD_TEST_NO_PIVOT": "1", "STEWARD_TEST_EDITION": "ubuntu-26.10",
                                 "STEWARD_UPDATE_HELPER": str(script)})
    open_extensions(app)
    app.a11y_click("Install Pivot", role="button", within="Preferences")
    wait_for(lambda: app.find_node("Pivot was not installed. Try again, or install it from its release page.",
                                   within="Preferences"), "a refused install is said")
    assert log.read_text().split() == ["install-pivot"], "the helper's fixed verb, nothing more"

    (tmp_path / "again").mkdir()
    log2, works = stand_in(tmp_path / "again", home, works=True)
    app.stop()
    app = app_factory(extra_env={"STEWARD_TEST_NO_PIVOT": "1", "STEWARD_TEST_EDITION": "ubuntu-26.10",
                                 "STEWARD_UPDATE_HELPER": str(works)})
    open_extensions(app)
    app.a11y_click("Install Pivot", role="button", within="Preferences")
    wait_for(lambda: app.find_node(INSTALLED, within="Preferences"), "the card sees Pivot once it is in")
    assert not app.find_node("Install Pivot", role="button", within="Preferences"), "no button once installed"
    assert log2.read_text().split() == ["install-pivot"]


def test_PVX_04_where_steward_cannot_install_it_the_page_opens(app_factory, home):
    app = app_factory(extra_env={"STEWARD_TEST_NO_PIVOT": "1", "STEWARD_TEST_EDITION": "flatpak"})
    open_extensions(app)
    app.a11y_click("Get Pivot", role="button", within="Preferences")
    wait_for(lambda: app.state()["update"]["opened"].endswith("/pivot/releases/latest"), "Pivot's release page")


def test_PVX_05_pivot_wears_stewards_colours_or_its_own(app, home):
    """The choice is Pivot's own setting, kept in Pivot's settings file, so
    Pivot's windows make the same choice (PX-T06)."""
    settings = home / ".config" / "pivot" / "settings.json"
    open_extensions(app)
    assert not settings.exists(), "Steward's colours unless chosen"
    app.a11y_click("Pivot’s own", role="button", within="Preferences")
    wait_for(lambda: settings.exists() and json.loads(settings.read_text()).get("colours") == "own",
             "saved in Pivot's settings")
    app.a11y_click("Steward’s", role="button", within="Preferences")
    wait_for(lambda: json.loads(settings.read_text()).get("colours") == "host", "back to Steward's")


def test_PVX_06_pivot_opens_its_window_for_other_apps_only_when_chosen(app, home):
    """Pivot's floating wheel is the default for files from other file
    managers; the switch on Pivot's card is Pivot's own setting, kept with
    the colours in Pivot's settings file (Pivot's PV2-T15)."""
    settings = home / ".config" / "pivot" / "settings.json"
    open_extensions(app)
    label = "Open files from other apps in Pivot’s window"
    assert not settings.exists(), "the wheel unless chosen"
    app.a11y_click(label, within="Preferences")
    wait_for(lambda: settings.exists() and json.loads(settings.read_text()).get("opens") == "window",
             "saved in Pivot's settings")
    app.a11y_click("Pivot’s own", role="button", within="Preferences")
    wait_for(lambda: json.loads(settings.read_text()).get("colours") == "own", "the colours saved too")
    assert json.loads(settings.read_text())["opens"] == "window", "each setting keeps the other"
    app.a11y_click(label, within="Preferences")
    wait_for(lambda: json.loads(settings.read_text()).get("opens") == "wheel", "back to the wheel")


def test_PVX_07_a_pivot_installed_alone_shows_its_window_setting(app_factory, home):
    """A Steward without Pivot inside still shows Pivot's own setting once
    Pivot is installed, and saves it in Pivot's settings file; Steward's
    colours and the Shift drag need Pivot inside, so they stay hidden
    (P14-T112)."""
    settings = home / ".config" / "pivot" / "settings.json"
    app = app_factory(extra_env={"STEWARD_TEST_NO_PIVOT": "1"})
    label = "Open files from other apps in Pivot’s window"
    open_extensions(app)
    assert app.find_node("Not installed.", within="Preferences")
    assert not app.find_node(label, within="Preferences"), "nothing to set without Pivot"
    app.press("escape")
    wait_for(lambda: not app.state()["active_window"]["dialog"], "Preferences to close")

    service = home / ".local" / "share" / "dbus-1" / "services" / "io.github.m_umair_khan_dev.pivot.service"
    service.parent.mkdir(parents=True, exist_ok=True)
    service.write_text("[D-BUS Service]\nName=io.github.m_umair_khan_dev.pivot\nExec=/bin/false\n")
    open_extensions(app)
    wait_for(lambda: app.find_node(INSTALLED, within="Preferences"), "the card sees the installed Pivot")
    wait_for(lambda: app.find_node(label, within="Preferences"), "Pivot's window setting")
    assert not app.find_node("Pivot’s own", role="button", within="Preferences"), "no colours without Pivot inside"
    assert not app.find_node("Tap Shift while dragging to convert", within="Preferences"), "no Shift drag either"
    app.a11y_click(label, within="Preferences")
    wait_for(lambda: settings.exists() and json.loads(settings.read_text()).get("opens") == "window",
             "saved in Pivot's settings")


def palette_offers_convert(app) -> bool:
    """Whether the command palette lists Convert the selection."""
    app.action("win.palette")
    wait_for(lambda: app.state()["active_window"]["dialog"], "the command palette")
    app.type_text("Convert the")
    app.wait_idle()
    found = "Convert the selection" in app.a11y_names()
    app.press("escape")
    wait_for(lambda: not app.state()["active_window"]["dialog"], "the palette to close")
    return found


def test_PVX_08_convert_with_pivot_hands_the_files_to_the_installed_pivot(app_factory, session, home, tmp_path):
    """A Steward without Pivot inside offers Convert with Pivot… once Pivot
    is installed: the right-click menu item sends the selection to Pivot
    over D-Bus (org.freedesktop.Application.Open), as other file managers
    do, and Pivot opens its wheel. The card's switch turns it off and on,
    and without Pivot there is nothing (P14-T116)."""
    folder = subtitles(home)
    app = app_factory(extra_env={"STEWARD_TEST_NO_PIVOT": "1"})
    open_with_selection(app, folder, "talk.srt")
    app.mouse_click("talk.srt", role="list item", button="right")
    app.wait_idle()
    assert not app.find_node("Convert with Pivot…", role="menu item"), "nothing of Pivot without it"
    app.press("escape")
    assert not palette_offers_convert(app), "not in the command palette either"
    app.stop()

    log = tmp_path / "pivot.log"
    log.write_text("")
    pivot = subprocess.Popen([sys.executable, "-I", str(Path(__file__).parent / "harness" / "fake_pivot.py"), str(log)],
                             env=session.base_env(), stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    try:
        wait_for(lambda: "READY" in log.read_text(), "the stand-in Pivot", timeout=10)
        service = home / ".local" / "share" / "dbus-1" / "services" / "io.github.m_umair_khan_dev.pivot.service"
        service.parent.mkdir(parents=True, exist_ok=True)
        service.write_text("[D-BUS Service]\nName=io.github.m_umair_khan_dev.pivot\nExec=/bin/false\n")
        app = app_factory(extra_env={"STEWARD_TEST_NO_PIVOT": "1"})
        open_with_selection(app, folder, "talk.srt")
        # The real right-click menu.
        app.mouse_click("talk.srt", role="list item", button="right")
        app.mouse_click("Convert with Pivot…", role="menu item")
        uri = (folder / "talk.srt").as_uri()
        wait_for(lambda: uri in log.read_text().split(), "Pivot is handed the selected file")
        assert palette_offers_convert(app), "in the command palette"

        # Off on the card: no menu item, and the action does nothing.
        open_extensions(app)
        assert app.find_node(INSTALLED, within="Preferences")
        flip_pivot(app)
        wait_for(lambda: steward(app, "get", "pivot-enabled") == "false", "Pivot off")
        app.press("escape")
        wait_for(lambda: not app.state()["active_window"]["dialog"], "Preferences to close")
        calls = log.read_text()
        app.mouse_click("talk.srt", role="list item", button="right")
        app.wait_idle()
        assert not app.find_node("Convert with Pivot…", role="menu item"), "gone while off"
        app.press("escape")
        app.action("win.pivot-convert")
        app.wait_idle()
        assert log.read_text() == calls, "nothing sent while off"

        open_extensions(app)
        flip_pivot(app)
        wait_for(lambda: steward(app, "get", "pivot-enabled") == "true", "Pivot on again")
        app.press("escape")
        wait_for(lambda: not app.state()["active_window"]["dialog"], "Preferences to close")
        app.action("win.pivot-convert")
        wait_for(lambda: log.read_text().count(uri) == 2, "handed over again once it is on")
    finally:
        pivot.terminate()
        pivot.wait(5)
