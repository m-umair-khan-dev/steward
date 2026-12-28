# SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""E14-33 to E14-56: the UX pass (UX_GUIDELINES.md section 11): keyboard
regions, items Orca reads as selected, names checked while typed, a way out
of empty pages, larger text, and a right-to-left layout."""

import pytest
from gi.repository import GLib

from harness.qt import reports_disabled
from harness.wait import WaitTimeout, wait_for


def reveal(app, name: str, within: str = "Preferences") -> dict:
    """Scrolls the page inside `within` until the control named `name` shows."""
    def found():
        node = app.locate(name, within=within)
        if node:
            return node
        x, y, w, h = app.locate(within)["extents"]
        app.scroll_at(x + w * 0.6, y + h * 0.6, 3)
        return None
    return wait_for(found, f"{name!r} scrolled into view", timeout=20)


def test_E14_33_f6_moves_between_regions_and_keys_press_buttons(app, home):
    """Qt does not report keyboard focus over AT-SPI, so the scenario checks
    what focus does: F6 from the files reaches the sidebar's first button
    ("Collapse sidebar"), and Space presses it (WCAG 2.1.1)."""
    app.open_folder(home / "Downloads")
    app.select("notes.txt")
    assert app.state()["sidebar"]["expanded"]
    app.press("f6")
    app.press("space")
    wait_for(lambda: not app.state()["sidebar"]["expanded"], "the sidebar collapsed from the keyboard")
    # Shift+F6 goes back the other way, and Escape returns to the files,
    # where the arrow keys move the selection again.
    app.action("win.toggle-sidebar")
    wait_for(lambda: app.state()["sidebar"]["expanded"], "the sidebar back")
    app.press("f6")
    app.press("escape")
    app.press("right")
    wait_for(lambda: app.state()["folder"]["selection"] != ["notes.txt"], "the arrow keys act on the files")


def test_E14_34_grid_items_are_selectable_list_items(app, home):
    app.open_folder(home / "Downloads")
    app.select("notes.txt")
    wait_for(lambda: (app.find_node("notes.txt", role="list item") or {}).get("selected"),
             "the card is a list item Orca reads as selected")
    other = app.find_node("Meeting-notes.docx", role="list item")
    assert other is not None and not other["selected"]


def test_E14_35_rename_explains_a_bad_name_and_waits(app, home):
    downloads = home / "Downloads"
    app.open_folder(downloads)
    app.select("notes.txt")
    app.press("f2")
    wait_for(lambda: app.find_node("New name"), "the rename field")
    app.press("ctrl+a")
    app.type_text("a/b")
    wait_for(lambda: app.find_node("A name can't contain “/”"), "the reason under the field")
    app.press("enter")
    # Enter does nothing while the name can't be used: the field stays.
    with pytest.raises(WaitTimeout):
        wait_for(lambda: app.find_node("New name") is None, "the field closing", timeout=1.5)
    app.press("escape")
    wait_for(lambda: app.find_node("New name") is None, "the field closes on Escape")
    assert (downloads / "notes.txt").exists()

    # A name already used in the folder is caught the same way.
    app.press("f2")
    wait_for(lambda: app.find_node("New name"), "the rename field")
    app.press("ctrl+a")
    app.type_text("export.csv")
    wait_for(lambda: app.find_node("Another item here already has this name"), "the clash said")
    app.press("escape")


def test_E14_36_an_empty_page_offers_the_next_step(app, home):
    app.open_folder(home / "Downloads")
    app.action("win.filter")
    wait_for(lambda: app.find_node("Filter this folder"), "the filter field")
    app.type_text("zzqqxx")
    wait_for(lambda: app.state()["folder"]["page"] == "status", "No Matches")
    wait_for(lambda: app.find_node("Clear Filter", role="button"), "the way out")
    app.mouse_click("Clear Filter", role="button")
    wait_for(lambda: app.state()["folder"]["name_filter"] == "", "the filter cleared")
    wait_for(lambda: app.state()["folder"]["page"] != "status", "the items back")


def test_E14_37_text_follows_the_larger_text_setting(app_factory, home):
    app = app_factory(extra_env={"STEWARD_TEXT_SCALE": "1.5"})
    app.open_folder(home / "Downloads")
    app.select("notes.txt")  # scrolls it into view
    wait_for(lambda: app.find_node("notes.txt", role="list item"), "the grid")
    card = app.find_node("notes.txt", role="list item")
    _, _, width, height = card["extents"]
    # Under the picture (0.8 of the width) a card keeps two lines of name and
    # one of details: about 13 px past the picture at normal size, over 30 at
    # 1.5 times.
    assert height - 0.8 * width > 25, card["extents"]


def test_E14_38_right_to_left_mirrors_the_window(app_factory, home):
    app = app_factory(extra_env={"STEWARD_RTL": "1"})
    app.open_folder(home / "Downloads")
    back = wait_for(lambda: app.find_node("Back", role="button"), "the Back button")
    close = app.find_node("Close", role="button")
    assert close is not None
    # Window controls move to the left and navigation to the right.
    assert close["extents"][0] < back["extents"][0], (close["extents"], back["extents"])


def test_E14_39_compress_checks_the_name_and_selection_is_announced(app, home):
    folder = home / "Documents" / "pack"
    folder.mkdir()
    (folder / "a.txt").write_text("one")
    (folder / "b.txt").write_text("two")
    app.open_folder(folder)
    wait_for(lambda: "b.txt" in app.folder()["items"], "the files listed")

    # Ctrl+A is said out loud for Orca (WCAG 4.1.3).
    app.press("ctrl+a")
    wait_for(lambda: app.find_node("2 items selected"), "the selection announced")

    app.action("win.compress-ask")
    wait_for(lambda: (app.state()["active_window"]["dialog"] or {}).get("type") == "compress",
             "the Compress dialog")
    wait_for(lambda: app.find_node("Archive name"), "the name field")
    app.press("ctrl+a")
    app.type_text("x/y")
    wait_for(lambda: app.find_node("A name can't contain “/”"), "the reason in the dialog")
    if reports_disabled():
        wait_for(lambda: not app.find_node("Create Archive", role="button")["enabled"],
                 "Create Archive off while the name is wrong")
    app.press("enter")
    assert (app.state()["active_window"]["dialog"] or {}).get("type") == "compress", "the dialog stays"
    assert not [p for p in folder.iterdir() if p.name.startswith("x")]
    app.press("escape")


def test_E14_40_the_undo_toast_shows_its_key_and_stays_while_pointed_at(app, home):
    downloads = home / "Downloads"
    app.open_folder(downloads)
    app.select("notes.txt")
    app.action("win.trash")
    wait_for(lambda: app.find_node("Undo", role="button"), "the Undo button")
    # The toast springs into place; point at it once it has stopped moving, or
    # the pointer lands where it was mid-flight (slow under load).
    seen = []

    def settled():
        node = app.find_node("Undo", role="button")
        seen.append(tuple(node["extents"]) if node else None)
        return len(seen) >= 3 and seen[-1] is not None and seen[-1] == seen[-2] == seen[-3]

    wait_for(settled, "the toast settled in place")
    x, y, w, h = seen[-1]
    app.point_at(x + w / 2, y + h / 2)
    # An Undo toast hides after 7 s; pointed at, it stays.
    with pytest.raises(WaitTimeout):
        wait_for(lambda: app.find_node("Undo", role="button") is None, "the toast hiding",
                 timeout=9)
    app.point_at(x, y - 300)
    wait_for(lambda: app.find_node("Undo", role="button") is None, "the toast hides once left",
             timeout=10)


def test_E14_41_an_empty_folder_offers_new_folder_where_one_can_be_made(app, home):
    empty = home / "Documents" / "empty-here"
    empty.mkdir()
    app.open_folder(empty)
    wait_for(lambda: (app.folder().get("status_action") or {}).get("action") == "win.new-folder",
             "New Folder offered")
    app.mouse_click("New Folder", role="button")
    wait_for(lambda: [p for p in empty.iterdir() if p.is_dir()], "a folder made from the page")
    app.press("escape")

    # Not where nothing can be made: a read-only folder, and the Trash.
    locked = home / "Documents" / "locked-empty"
    locked.mkdir()
    locked.chmod(0o555)
    try:
        app.open_folder(locked)
        wait_for(lambda: app.folder()["page"] == "status", "the empty page")
        assert app.folder().get("status_action") is None, "no New Folder in a read-only folder"
    finally:
        locked.chmod(0o755)


def test_E14_42_items_that_arrive_are_marked_to_fade_in(app, home):
    downloads = home / "Downloads"
    app.open_folder(downloads)
    assert app.folder()["fresh"] == [], "a folder's first listing doesn't fade"
    (downloads / "arrived.txt").write_text("new")
    wait_for(lambda: "arrived.txt" in app.folder()["fresh"], "the new file marked fresh")
    wait_for(lambda: app.folder()["fresh"] == [], "the mark cleared a moment later")


def test_E14_43_the_search_field_says_where_it_looks(app, home):
    from harness.settings import steward

    app.action("win.search")
    wait_for(lambda: app.state()["search"]["scope"] == "Search Home", "Home by default")
    wait_for(lambda: app.find_node("Find anything"), "the search field")
    app.press("escape")
    steward(app, "set", "index-roots", f"['{home.path}', '{home.path / 'Documents'}', '{home.path / 'Music'}']")
    app.action("win.search")
    wait_for(lambda: app.state()["search"]["scope"] == "Search Home and 2 other folders",
             "the chosen folders")


def test_E14_44_the_toolbar_can_be_customised(app, home):
    app.open_folder(home / "Downloads")
    assert app.find_node("Sort and size", role="button")
    assert app.find_node("New Folder", role="button", within="Main toolbar") is None
    app.action("win.customize-toolbar")
    wait_for(lambda: (app.state()["active_window"]["dialog"] or {}).get("type") == "toolbar", "the dialog")
    wait_for(lambda: app.find_node("New Folder"), "the New Folder switch")
    app.a11y_click("New Folder", within="Customise Toolbar")
    wait_for(lambda: app.find_node("New Folder", role="button", within="Main toolbar"), "the button added")
    app.a11y_click("Sort and Size", within="Customise Toolbar")
    wait_for(lambda: app.find_node("Sort and size", role="button") is None, "Sort hidden")
    app.press("escape")
    # Hidden, Sort is still in the main menu.
    app.mouse_click("Main menu", role="button")
    wait_for(lambda: app.find_node("Sort and View", role="menu item"), "Sort in the main menu")
    app.press("escape")
    app.action("win.toolbar-reset")
    wait_for(lambda: app.find_node("Sort and size", role="button"), "defaults back")
    assert app.find_node("New Folder", role="button", within="Main toolbar") is None


def test_E14_45_a_small_dialog_opens_as_a_popover_beside_its_button(app, home):
    app.open_folder(home / "Downloads")
    # Opened with nothing pressed (the command palette's route), the dialog is
    # centred as before.
    app.action("win.collection-new")
    card = wait_for(lambda: app.find_node("New Collection", role="dialog"), "the centred dialog")
    window = app.state()["window"]
    cx, cy, cw, ch = card["extents"]
    assert abs((cy + ch / 2) - window["height"] / 2) < 40, (card["extents"], window)
    app.press("escape")
    wait_for(lambda: app.state()["active_window"]["dialog"] is None, "closed")

    # From the sidebar's + button, it opens just under the button (GNOME
    # HIG, Popovers).
    button = wait_for(lambda: app.find_node("New collection", role="button"), "the sidebar's + button")
    app.mouse_click("New collection", role="button")
    card = wait_for(lambda: app.find_node("New Collection", role="dialog"), "the popover")
    bx, by, bw, bh = button["extents"]
    cx, cy, cw, ch = card["extents"]
    assert by + bh <= cy <= by + bh + 40, (button["extents"], card["extents"])
    app.type_text("Reading")
    app.press("enter")
    wait_for(lambda: app.state()["active_window"]["dialog"] is None, "it closes once made")


def test_E14_46_each_layout_change_has_a_switch_back(app, home):
    """UX_GUIDELINES T48: the layout changes are on by default (the Group
    label is off), each has a switch in Preferences › Appearance › Layout,
    and off brings back the earlier look. The Layout section starts folded
    and its header opens it, from the keyboard too."""
    from harness.settings import steward

    def status_bar():
        return (app.find_node_role(("status bar",)) or {}).get("name", "")

    app.open_folder(home / "Documents")
    user = home.path.name
    # On: the status bar leaves out the count, and the path starts at Home.
    wait_for(lambda: "available" in status_bar() and "items" not in status_bar(), "the short status")
    wait_for(lambda: app.find_node("Home", role="button", within="Location"), "Home in the path")
    assert app.find_node(user, role="button", within="Location") is None

    app.action("app.preferences")
    wait_for(lambda: app.state()["active_window"]["dialog"], "Preferences")
    app.a11y_click("Appearance", within="Preferences")
    # Folded: the switches are not there until the header is pressed.
    reveal(app, "Layout")
    assert app.locate("Short status bar", within="Preferences") is None
    app.a11y_click("Layout", role="button", within="Preferences")
    for name in ("Small windows open beside their button", "Long names use two lines", "Quieter folder cards",
                 "“Home” in the path", "Short status bar", "Label the grouping buttons"):
        reveal(app, name)
    assert steward(app, "get", "ui-group-label") == "false"
    app.a11y_click("Short status bar", within="Preferences")
    wait_for(lambda: steward(app, "get", "ui-short-status") == "false", "the switch writes the setting")
    app.press("escape")
    wait_for(lambda: app.state()["active_window"]["dialog"] is None, "Preferences closed")

    # Off: the count is back, the path shows the real folders, and a small
    # dialog opens in the middle even from its button.
    wait_for(lambda: status_bar().startswith(app.folder()["status"].split(" ·")[0]) and "items" in status_bar(),
             "the full status")
    steward(app, "set", "ui-home-in-path", "false")
    wait_for(lambda: app.find_node(user, role="button", within="Location"), "the real folder name")
    steward(app, "set", "ui-popovers", "false")
    app.mouse_click("New collection", role="button")
    card = wait_for(lambda: app.find_node("New Collection", role="dialog"), "the dialog")
    _, cy, _, ch = card["extents"]
    assert abs((cy + ch / 2) - app.state()["window"]["height"] / 2) < 40, card["extents"]
    app.press("escape")


def test_E14_47_list_rows_are_selectable_list_items(app, home):
    """UX_GUIDELINES T16: in the List view too, Orca hears a row as selected."""
    app.open_folder(home / "Downloads")
    app.action("win.view-mode", GLib.Variant("s", "list"))
    wait_for(lambda: app.folder()["view_mode"] == "list", "the list view")
    app.select("notes.txt")
    wait_for(lambda: (app.find_node("notes.txt", role="list item") or {}).get("selected"),
             "the row read as selected")
    other = app.find_node("Meeting-notes.docx", role="list item")
    assert other is not None and not other["selected"]


def test_E14_48_a_drag_of_several_items_shows_their_count(app, home, tmp_path):
    """UX_GUIDELINES T23 (Apple HIG, Drag and drop): the picture a drag of
    the selection carries has a count in its top corner; a drag of one item
    has none. The picture is taken when the button goes down, so a click is
    enough to make one."""
    from PIL import Image, ImageChops

    app.open_folder(home / "Downloads")
    app.select("notes.txt")  # scrolls it into view
    card = wait_for(lambda: app.find_node("notes.txt", role="list item"), "the card")
    x, y, w, h = card["extents"]

    def picture(path, before=None):
        """Holds the button down on the card (no click, so the selection
        stays) until the drag's picture is a new one, then lets go."""
        app.pointer_down(x + w / 2, y + h / 2)
        try:
            def new_one():
                saved = _saved(app, path)
                if saved is None:
                    return None
                return saved if before is None or saved.read_bytes() != before else None
            return wait_for(new_one, "the drag picture")
        finally:
            app.pointer_up()

    app.select("notes.txt")
    one = picture(tmp_path / "one.png")
    app.select("notes.txt", "Meeting-notes.docx")
    assert len(app.folder()["selection"]) == 2
    two = picture(tmp_path / "two.png", before=one.read_bytes())
    with Image.open(one) as a, Image.open(two) as b:
        assert a.size == b.size, (a.size, b.size)
        width, height = a.size
        corner = (width - min(60, width), 0, width, min(36, height))
        diff = ImageChops.difference(a.convert("RGB"), b.convert("RGB"))
        changed = sum(1 for px in diff.crop(corner).getdata() if max(px) > 40)
        rest = diff.copy()
        rest.paste((0, 0, 0), corner)
        elsewhere = sum(1 for px in rest.getdata() if max(px) > 40)
    assert changed > 30 and elsewhere < changed, (changed, elsewhere)


def _saved(app, path):
    try:
        app.drag_picture(path)
    except GLib.Error:  # no picture yet
        return None
    return path if path.exists() and path.stat().st_size > 0 else None


def test_E14_49_arrows_turn_round_right_to_left(app_factory, home, tmp_path):
    """UX_GUIDELINES T32 (Apple HIG, Right to left): in a right-to-left
    layout the Back arrow points the other way: its picture is the left-to-
    right one mirrored."""
    from PIL import Image, ImageChops, ImageOps, ImageStat

    def back_picture(app, name):
        app.open_folder(home / "Downloads")
        x, y, w, h = wait_for(lambda: app.find_node("Back", role="button"), "the Back button")["extents"]
        with Image.open(app.screenshot(tmp_path / name)) as shot:
            return shot.convert("L").crop((x, y, x + w, y + h))

    first = app_factory()
    ltr = back_picture(first, "ltr.png")
    first.stop()
    second = app_factory(extra_env={"STEWARD_RTL": "1"})
    rtl = back_picture(second, "rtl.png")
    assert ltr.size == rtl.size, (ltr.size, rtl.size)

    def difference(a, b):
        return ImageStat.Stat(ImageChops.difference(a, b)).mean[0]

    mirrored = difference(ImageOps.mirror(ltr), rtl)
    same = difference(ltr, rtl)
    assert mirrored < same / 2, (mirrored, same)


def test_E14_50_stronger_contrast_is_an_option_and_follows_the_system(app_factory, home):
    """UX_GUIDELINES T39: "Stronger contrast" is off by default and can be
    turned on in Preferences › Appearance; while GNOME's High Contrast is on
    (STEWARD_HIGH_CONTRAST=1 stands in for it), it is on and held there."""
    from harness.settings import steward

    def open_appearance(app):
        app.action("app.preferences")
        wait_for(lambda: app.state()["active_window"]["dialog"], "Preferences")
        app.a11y_click("Appearance", within="Preferences")
        return reveal(app, "Stronger contrast")

    first = app_factory()
    assert steward(first, "get", "ui-strict-contrast") == "false"
    switch = open_appearance(first)
    assert switch["enabled"]
    first.a11y_click("Stronger contrast", within="Preferences")
    wait_for(lambda: steward(first, "get", "ui-strict-contrast") == "true", "turned on")
    steward(first, "set", "ui-strict-contrast", "false")
    first.stop()

    second = app_factory(extra_env={"STEWARD_HIGH_CONTRAST": "1"})
    switch = open_appearance(second)
    assert not switch["enabled"], "held on by the system setting"
    reveal(second, "On while High Contrast is on in Settings › Accessibility.")


def test_E14_51_screen_readers_hear_where_keyboard_focus_goes(app, home):
    """UX_GUIDELINES E4: Orca and GNOME's Zoom follow the AT-SPI focus
    event. Moving focus with the keyboard must send it, naming the control,
    or a screen reader stays silent and a magnifier stays put."""
    app.open_folder(home / "Downloads")
    app.select("notes.txt")
    with app.watch_focus() as watch:
        app.press("f6")
        wait_for(lambda: "Collapse sidebar" in watch.names(), "focus on the sidebar's first button heard")
        app.press("tab")
        wait_for(lambda: len([n for n in watch.names() if n]) >= 2, "the next control heard too")
        assert all(watch.names()), f"every focused control has a name: {watch.events}"


def test_E14_52_the_folder_info_button_stays_shown_with_an_assistive_tool(app_factory, home, tmp_path):
    """UX_GUIDELINES E3: with "Quieter folders" the ⓘ shows only when a
    folder is pointed at, selected or focused; while a screen reader,
    magnifier or on-screen keyboard is on in Settings (STEWARD_ASSISTIVE=1
    stands in for that) it stays shown, so people who aim by name or see
    part of the screen at a time can find it."""
    from PIL import Image, ImageStat

    def spot(shot, box):
        x, y, w, h = box
        with Image.open(shot) as image:
            return ImageStat.Stat(image.convert("L").crop((x, y, x + w, y + h))).stddev[0]

    first = app_factory()
    first.open_folder(home.path)
    first.point_at(2, 2)
    wait_for(lambda: first.find_node("Documents", role="list item"), "the folders")
    # Hidden, it is out of the accessibility tree too (Qt drops see-through
    # items), which is why it stays shown while a screen reader is on.
    assert first.find_node("About Documents", role="button") is None
    quiet = first.screenshot(tmp_path / "quiet.png")
    first.stop()

    second = app_factory(extra_env={"STEWARD_ASSISTIVE": "1"})
    second.open_folder(home.path)
    second.point_at(2, 2)
    node = wait_for(lambda: second.find_node("About Documents", role="button"),
                    "the ⓘ shown and readable while an assistive tool is on")
    shown = second.screenshot(tmp_path / "assistive.png")
    assert spot(shown, node["extents"]) > spot(quiet, node["extents"]) + 8, "and drawn"


def test_E14_53_kind_folders_can_open_in_place(app, home):
    """Preferences › Appearance › Open kind folders in place, off by
    default. Off, a click on a kind folder under Group by Kind filters the
    view to that kind, as before. On, it opens that kind's files below its
    row, the rest of the folder stays, the folder reads as selected, and a
    second press (here a screen reader's) closes it. Another grouping
    closes it too."""
    from harness.settings import steward

    def headers():
        return app.folder()["grid_headers"]

    app.open_folder(home / "Downloads")
    app.action("win.group-by", GLib.Variant("s", "kind"))
    wait_for(lambda: app.folder()["group_by"] == "kind" and headers(), "Group by Kind")
    whole = headers()
    assert steward(app, "get", "ui-expand-kinds") == "false"

    # Off: the click filters.
    app.mouse_click("PDFs", role="list item")
    wait_for(lambda: app.folder()["filter_kind"] == "pdfs", "the PDFs view")
    assert app.folder()["expanded_kind"] is None
    app.action("win.filter-kind", GLib.Variant("s", "all"))
    wait_for(lambda: headers() == whole, "every kind again")

    # On: the click opens PDFs below the row, and nothing else goes away.
    steward(app, "set", "ui-expand-kinds", "true")
    wait_for(lambda: app.find_node("PDFs", role="list item"), "the PDFs folder")
    app.mouse_click("PDFs", role="list item")
    wait_for(lambda: app.folder()["expanded_kind"] == "pdfs", "PDFs open in place")
    opened = headers()
    assert app.folder()["filter_kind"] == "all"
    assert all(h in opened for h in whole), (whole, opened)
    assert any(h.startswith("PDFs ") for h in opened), opened
    assert opened.index(next(h for h in opened if h.startswith("PDFs "))) > opened.index(whole[-1])
    wait_for(lambda: (app.find_node("PDFs", role="list item") or {}).get("selected"),
             "the open kind read as selected")

    # A second press closes it.
    app.a11y_click("PDFs", role="list item")
    wait_for(lambda: app.folder()["expanded_kind"] is None and headers() == whole, "PDFs closed")

    # Another grouping, or turning the switch off, closes it.
    app.action("win.open-kind", GLib.Variant("s", "pdfs"))
    wait_for(lambda: app.folder()["expanded_kind"] == "pdfs", "PDFs open again")
    app.action("win.group-by", GLib.Variant("s", "none"))
    wait_for(lambda: app.folder()["expanded_kind"] is None, "closed by another grouping")


def test_E14_54_tips_for_the_keyboard_reading_and_the_default_app(app_factory, home):
    """P14-T73: the tips draw Steward's own window (a named sidebar, the
    header, folders and file cards), and three new tips under "Make It
    Yours" each open the Preferences page that does what they say. Every
    scene is drawn, light, dark and right to left; the pictures are kept
    under artifacts/e2e/tip-scenes/ for a person to look at."""
    from PIL import Image, ImageStat

    from conftest import ARTIFACTS

    shots = ARTIFACTS / "tip-scenes"
    shots.mkdir(parents=True, exist_ok=True)
    pages = {"keyboard": ("Open Shortcuts", "shortcuts"),
             "readable": ("Open Appearance", "appearance"),
             "default-app": ("Open General", "general")}

    def dialog(app):
        return (app.state()["active_window"]["dialog"] or {}).get("type")

    def animation(app):
        def walk(node):
            if node["showing"] and node["name"].startswith("Animation: ") and node.get("extents"):
                return node
            return next((f for f in map(walk, node["children"]) if f), None)
        return walk(app.a11y_tree())

    def scene(app, tip, name):
        app.action("win.tips", GLib.Variant("s", tip))
        wait_for(lambda: dialog(app) == "tips" and app.state()["dialog_data"].get("current") == tip,
                 f"the {tip} tip")
        x, y, w, h = wait_for(lambda: animation(app), "its scene")["extents"]
        path = app.screenshot(shots / f"{name}-{tip}.png")
        with Image.open(path) as shot:
            area = shot.convert("RGB").crop((x, y, x + w, y + h))
        area.save(path)
        return area

    def drawn(area):
        # A scene, not an empty box: its colours spread well.
        return max(ImageStat.Stat(area).stddev) > 12

    app = app_factory()
    app.open_folder(home / "Documents")
    for tip, (button, page) in pages.items():
        assert drawn(scene(app, tip, "light")), tip
        app.mouse_click(button, role="button", within="Tips")
        wait_for(lambda: dialog(app) == "preferences", f"{button} opens Preferences")
        assert app.state()["dialog_data"].get("page") == page, app.state()["dialog_data"]
        app.press("escape")
        wait_for(lambda: dialog(app) is None, "Preferences closed")
    app.action("win.tips", GLib.Variant("s", "tabs"))
    wait_for(lambda: dialog(app) == "tips", "Tips")
    every = [t["id"] for t in app.state()["dialog_data"]["tips"]]
    for tip in every:
        assert drawn(scene(app, tip, "light")), tip
    app.action("app.color-scheme", GLib.Variant("s", "dark"))
    for tip in every:
        assert drawn(scene(app, tip, "dark")), tip
    app.stop()

    rtl = app_factory(extra_env={"STEWARD_RTL": "1"})
    rtl.open_folder(home / "Documents")
    for tip in ("tabs", "find", "keyboard", "readable", "default-app"):
        assert drawn(scene(rtl, tip, "rtl")), tip


def test_E14_55_a_kind_opens_in_place_without_moving_the_view(app_factory, home):
    """A kind folder that opens in place opens where it is: below many
    folders, after scrolling down to it, the view does not jump back to the
    top, the kind folders stay where they were, and the other kinds and the
    folders stay in the list. Reported by the product owner, 2026-12-27:
    the whole list was rebuilt and scrolled to the top. Closing it keeps
    the view too. With animations on, so the rows that come and go fade."""
    from harness.settings import steward

    mixed = home / "Mixed"
    mixed.mkdir()
    for i in range(36):
        (mixed / f"Folder {i:02}").mkdir()
    for i in range(6):
        (mixed / f"report-{i}.pdf").write_bytes(b"%PDF-1.4\n%%EOF\n")
        (mixed / f"notes-{i}.txt").write_text("notes\n")

    app = app_factory(extra_env={"STEWARD_MOTION": "1"})
    steward(app, "set", "ui-expand-kinds", "true")
    app.open_folder(mixed)
    app.action("win.group-by", GLib.Variant("s", "kind"))
    wait_for(lambda: app.folder()["group_by"] == "kind" and app.state()["flying"] == 0, "Mixed by kind", 10)

    def pdfs():
        return app.find_node("PDFs", role="list item")

    # Scroll down until the kind folders are on screen, below the folders.
    grid = wait_for(lambda: app.find_node("Folder contents"), "the grid")
    x, y, w, h = grid["extents"]
    def on_screen():
        node = pdfs()
        return node if node and y < node["extents"][1] < y + h - node["extents"][3] else None

    for _ in range(40):
        if on_screen():
            break
        app.scroll_at(x + w / 2, y + h / 2, 5)
    # The list glides after a wheel turn: wait until it has stopped.
    last = {}

    def settled():
        node = on_screen()
        if not node:
            return None
        still = last.get("at") == node["extents"]
        last["at"] = node["extents"]
        return node if still else None

    before = wait_for(settled, "the PDFs kind folder on screen, the list still", 10)["extents"]
    assert before[1] > y + 60, "the kind folders are below the top, so a jump would show"
    top_folder = app.find_node("Folder 00", role="list item")

    app.mouse_click("PDFs", role="list item")
    wait_for(lambda: app.folder()["expanded_kind"] == "pdfs" and app.state()["flying"] == 0, "PDFs open in place")
    wait_for(lambda: (pdfs() or {}).get("selected"), "PDFs read as selected")
    after = pdfs()["extents"]
    assert abs(after[1] - before[1]) <= 2 and abs(after[0] - before[0]) <= 2, (before, after)
    assert app.find_node("Documents", role="list item"), "the other kinds stay"
    if top_folder is None:
        assert app.find_node("Folder 00", role="list item") is None, "still scrolled down"

    # Closing it keeps the view as well.
    app.mouse_click("PDFs", role="list item")
    wait_for(lambda: app.folder()["expanded_kind"] is None, "PDFs closed")
    closed = pdfs()["extents"]
    assert abs(closed[1] - before[1]) <= 2, (before, closed)


def test_E14_56_folder_sizes_are_a_choice_and_start_off(app, home, tmp_path):
    """Preferences › Appearance › Show sizes on folders, off by default:
    folder cards show how many items they hold and no size. Turned on, the
    size appears under the count on every folder card. Requested by the
    product owner, 2026-12-27."""
    from PIL import Image, ImageChops, ImageStat

    from harness.settings import steward

    assert steward(app, "get", "folder-sizes") == "false"
    app.open_folder(home.path)
    app.wait_index_idle()
    app.wait_idle()

    def front_of(name, shot):
        x, y, w, h = wait_for(lambda: app.find_node(name, role="list item"), name)["extents"]
        with Image.open(app.screenshot(tmp_path / shot)) as image:
            # The lower part of the folder's front, where the size goes.
            return image.convert("L").crop((x, y + int(h * 0.45), x + w, y + int(h * 0.8)))

    off = front_of("Documents", "off.png")

    app.action("app.preferences")
    wait_for(lambda: app.state()["active_window"]["dialog"], "Preferences")
    app.a11y_click("Appearance", within="Preferences")
    reveal(app, "Show sizes on folders")
    app.a11y_click("Show sizes on folders", within="Preferences")
    wait_for(lambda: steward(app, "get", "folder-sizes") == "true", "turned on")
    app.press("escape")
    wait_for(lambda: app.state()["active_window"]["dialog"] is None, "Preferences closed")
    app.wait_idle()

    def drawn():
        # Count the pixels that clearly changed: a short label like "1.1 GB"
        # is too small a part of the crop to move its average much.
        on = front_of("Documents", "on.png")
        if off.size != on.size:
            return False
        changed = ImageChops.difference(off, on).point(lambda v: 255 if v > 48 else 0)
        return ImageStat.Stat(changed).sum[0] / 255 >= 30
    wait_for(drawn, "the size drawn on the folder")
