# SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Phase 11: dragging cards with the real pointer (P11-T29).

Drag and drop (P2-T05) was only ever exercised through the drop handler,
never with a pointer, and on a real desktop a drag did nothing visible: the
compositor's drag had no image, and the scrolling list took vertical drags
for itself. These scenarios drag the way a person does: the button goes
down on a card, the pointer moves onto a folder card, the button comes up,
and the file system must show the move.
"""

from gi.repository import GLib

from harness.wait import wait_for

# Enough files that the folder scrolls: the list then competes for the drag.
FILLERS = 40


def _folder(home):
    folder = home / "Drag test"
    (folder / "Archive").mkdir(parents=True)
    (folder / "Projects").mkdir()
    (folder / "Projects" / "plan.txt").write_text("plan\n")
    for n in range(FILLERS):
        (folder / f"filler {n:02}.txt").write_text(f"{n}\n")
    # Written last, so it is the newest file and sorts first by name too.
    (folder / "a note.txt").write_text("note\n")
    return folder


def test_E11_21_drag_a_file_and_a_folder_onto_a_folder(app, home):
    folder = _folder(home)
    app.open_folder(folder)
    app.wait_for(lambda: app.find_node("a note.txt", "list item") is not None, "the note's card")

    # A file card dragged up onto a folder card moves the file into it.
    app.mouse_drag("a note.txt", "Archive", role="list item")
    wait_for(lambda: (folder / "Archive" / "a note.txt").exists(), "the note moved into Archive")
    assert not (folder / "a note.txt").exists()
    assert app.running(), "the app quit during the drag"

    # A folder card dragged onto another folder card moves the whole folder.
    app.wait_for(lambda: app.find_node("Projects", "list item") is not None, "the Projects card")
    app.mouse_drag("Projects", "Archive", role="list item")
    wait_for(lambda: (folder / "Archive" / "Projects" / "plan.txt").exists(),
             "Projects moved into Archive")
    assert not (folder / "Projects").exists()
    assert app.running(), "the app quit during the drag"


def _s(value):
    return GLib.Variant("s", value)


def test_E14_20_drag_rows_in_the_list_and_column_views(app, home):
    """P14-T18: rows in the List and Columns views drag like the cards do.
    Before, only the Icons view could start a drag, so nothing (a folder,
    an MP3, a PDF) could be dragged to a folder or to another app from a
    list."""
    folder = _folder(home)
    (folder / "a song.mp3").write_bytes(b"ID3")
    app.open_folder(folder)

    app.action("win.view-mode", _s("list"))
    wait_for(lambda: app.folder()["view_mode"] == "list", "the list view")
    app.mouse_drag("a note.txt", "Archive", role="list item")
    wait_for(lambda: (folder / "Archive" / "a note.txt").exists(), "the note moved into Archive")
    assert not (folder / "a note.txt").exists()
    app.mouse_drag("Projects", "Archive", role="list item")
    wait_for(lambda: (folder / "Archive" / "Projects" / "plan.txt").exists(),
             "Projects moved into Archive")
    assert app.running(), "the app quit during the drag"

    app.action("win.view-mode", _s("columns"))
    wait_for(lambda: app.folder()["view_mode"] == "columns", "the column view")
    app.mouse_drag("a song.mp3", "Archive", role="list item")
    wait_for(lambda: (folder / "Archive" / "a song.mp3").exists(), "the song moved into Archive")
    assert not (folder / "a song.mp3").exists()
    assert app.running(), "the app quit during the drag"
