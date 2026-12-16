# SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""P11-T10: Aqua Splash, the colour of the year 2027, as a featured colour
(product owner's request, 2026-12-03), with the real pointer.

It sits in a row of its own below Preferences › Appearance › Colour. On, it
wins over the chosen colour and over Ubuntu's accent; the chosen colour is
kept underneath, and picking a colour above turns Aqua Splash off.
"""

from harness.wait import wait_for
from test_p11_sidebar import click_pref, reveal


def appearance(app):
    return app.state()["appearance"]


def open_appearance(app):
    app.action("app.preferences")
    wait_for(lambda: app.state()["dialog"] == "preferences", "Preferences")
    app.a11y_click("Appearance", within="Preferences")
    reveal(app, "Aqua Splash")


def test_E11_11_aqua_splash_is_its_own_row_and_wins_over_ubuntus_accent(app):
    open_appearance(app)
    names = app.a11y_names()
    assert "Colour of the Year 2027" in names, "the row says what it is"
    assert "New · Free" in names, "marked as a free feature"
    assert appearance(app)["style"] == "system", "the default style follows Ubuntu"
    before = appearance(app)["accent"]

    click_pref(app, "Use Aqua Splash")
    wait_for(lambda: appearance(app)["featured"] == "aqua-splash", "Aqua Splash on")
    assert appearance(app)["accent"] == before, "the chosen colour is kept underneath"

    click_pref(app, "Use Aqua Splash")
    wait_for(lambda: appearance(app)["featured"] == "", "Aqua Splash off again")
    assert appearance(app)["accent"] == before


def test_E11_12_picking_a_colour_above_turns_aqua_splash_off(app):
    open_appearance(app)
    click_pref(app, "Use Aqua Splash")
    wait_for(lambda: appearance(app)["featured"] == "aqua-splash", "Aqua Splash on")
    # Light shows Steward's own colours; choosing one ends the featured colour.
    click_pref(app, "Light")
    wait_for(lambda: appearance(app)["style"] == "light", "Light")
    wait_for(lambda: "Orange" in app.a11y_names(), "Steward's own colours")
    click_pref(app, "Orange")
    wait_for(lambda: appearance(app)["accent"] == "orange", "orange chosen")
    wait_for(lambda: appearance(app)["featured"] == "", "Aqua Splash turned off by the choice above")


def test_E11_13_palettes_show_only_when_on_and_surf_and_turf_comes_first(app):
    open_appearance(app)
    assert "Surf & Turf" not in app.a11y_names(), "no palette list while Aqua Splash is off"
    click_pref(app, "Use Aqua Splash")
    wait_for(lambda: appearance(app)["featured"] == "aqua-splash", "Aqua Splash on")
    wait_for(lambda: "Surf & Turf" in app.a11y_names(), "the palettes appear")
    assert appearance(app)["palette"] == "surf-turf", "Surf & Turf is the default"
    names = app.a11y_names()
    for palette in ("A Place in Space", "A Treasured Medley", "Destinations", "Birds of a Feather", "Pool Party"):
        assert palette in names, palette

    click_pref(app, "Pool Party", role="radio button")
    wait_for(lambda: appearance(app)["palette"] == "pool", "Pool Party chosen")
    # The choice is remembered when Aqua Splash is turned off and on again.
    click_pref(app, "Use Aqua Splash")
    wait_for(lambda: appearance(app)["featured"] == "", "off")
    wait_for(lambda: "Pool Party" not in app.a11y_names(), "the list closes")
    click_pref(app, "Use Aqua Splash")
    wait_for(lambda: appearance(app)["featured"] == "aqua-splash", "on again")
    assert appearance(app)["palette"] == "pool", "the palette chosen before"
