# SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""PX: Preferences › Extensions. Pivot's card says whether Pivot is part of
this Steward, installed on its own or missing; only a Pivot Steward can use
has a switch, and the switch is the one that turns Convert… off and on."""

from harness.settings import steward
from harness.wait import wait_for

from test_pv3_pivot import open_with_selection, subtitles, wheel_showing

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
    wait_for(lambda: app.find_node("Installed, but this Steward cannot use it yet. A later Steward will.",
                                   within="Preferences"), "the card sees the installed Pivot")

