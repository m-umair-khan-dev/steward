"""Phase 11: power features from the best file managers (P11-T44 on).

Select Matching and Invert Selection, columns sized to fit, the command
palette, pinned tabs and moving a tab to its own window, browsing inside
archives, colour tags, the column view, and administrator access.
"""

from gi.repository import GLib

from harness.wait import wait_for


def s(value: str) -> GLib.Variant:
    return GLib.Variant("s", value)


def dialog(app):
    return (app.state()["active_window"]["dialog"] or {}).get("type")


def make(folder, *names):
    folder.mkdir(parents=True, exist_ok=True)
    for name in names:
        (folder / name).write_text(name)
    return folder


def test_E11_36_select_matching_and_invert(app, home):
    folder = make(home / "Documents" / "pick", "beach.jpg", "Sunset.JPG", "logo.png",
                  "notes.txt", "Q3 report.pdf")
    app.open_folder(folder)
    wait_for(lambda: len(app.folder()["items"]) == 5, "the files listed")

    app.press("ctrl+shift+s")
    wait_for(lambda: dialog(app) == "select-matching", "Select Matching")
    app.type_text("*.jpg")
    app.press("return")
    wait_for(lambda: sorted(app.folder()["selection"]) == ["Sunset.JPG", "beach.jpg"],
             "the pictures, whatever the case")
    assert dialog(app) is None

    # Several patterns, and a word alone.
    app.action("win.select-matching", s("*.png, report"))
    wait_for(lambda: sorted(app.folder()["selection"]) == ["Q3 report.pdf", "logo.png"], "two patterns")

    # Nothing matches: the dialog stays and says so; the selection stays.
    app.action("win.select-matching-ask")
    wait_for(lambda: dialog(app) == "select-matching", "Select Matching again")
    assert app.state()["dialog_data"]["pattern"] == "*.png, report", "the last pattern offered"
    app.action("win.select-matching", s("*.zip"))
    wait_for(lambda: app.state()["dialog_data"]["error"] != "", "nothing matches")
    assert "Nothing here matches." in app.a11y_names()
    assert sorted(app.folder()["selection"]) == ["Q3 report.pdf", "logo.png"]
    app.press("escape")
    wait_for(lambda: dialog(app) is None, "closed")

    app.press("ctrl+shift+i")
    wait_for(lambda: sorted(app.folder()["selection"]) == ["Sunset.JPG", "beach.jpg", "notes.txt"],
             "the others")
    app.action("win.select-all")
    app.action("win.invert-selection")
    wait_for(lambda: app.folder()["selection"] == [], "nothing")
