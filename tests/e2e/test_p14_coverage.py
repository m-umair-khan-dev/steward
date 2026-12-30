# SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Phase 14: features no scenario exercised yet (P14-T04).

A check of every user command against the scenarios found these used at
most by the control sweep (E10-02), which clicks them but does not look at
what they do: the folder filter, Swap Panes, saving a Markdown file, zoom by
keyboard, Delete Permanently, Open With, Home and Reload by keyboard, the
settings that must survive a restart, and the four languages besides German.
"""

import re
from pathlib import Path

import pytest
from gi.repository import GLib

from harness.settings import steward
from harness.sweep import PROBLEM
from harness.wait import wait_for

PO = Path(__file__).resolve().parents[2] / "po"


def s(text: str) -> GLib.Variant:
    return GLib.Variant("s", text)


def folder(app) -> dict:
    return app.state()["folder"]


def at(app, path) -> dict:
    path = str(path)
    return wait_for(lambda: (f := folder(app))["path"] == path and f["state"] != "loading" and f,
                    f"{path} to be listed", 15)


def listing(path: Path) -> list[str]:
    return sorted(p.name for p in path.iterdir() if not p.name.startswith("."))


def quit_app(app) -> None:
    app.action("app.quit")
    app.wait_exit(10)


# --- E14-04 ----------------------------------------------------------------------------

def test_E14_04_filter_this_folder(app, home):
    """Ctrl+F filters by name as you type; Escape and leaving the folder end it."""
    downloads = home / "Downloads"
    app.open_folder(downloads)
    everything = at(app, downloads)["items"]
    assert everything, "the fixture's Downloads has files"

    app.press("ctrl+f")
    app.type_text("NOT")
    wanted = sorted(n for n in listing(downloads) if "not" in n.lower())
    assert wanted, "the fixture has a name with 'not' in it"
    wait_for(lambda: folder(app)["name_filter"] == "not", "the filter text, lower case")
    wait_for(lambda: sorted(folder(app)["items"]) == wanted, "only the matching names")

    app.press("escape")
    wait_for(lambda: folder(app)["name_filter"] == "", "Escape to clear the filter")
    wait_for(lambda: folder(app)["items"] == everything, "every item back")

    # A filter belongs to one visit: opening another folder ends it.
    app.press("ctrl+f")
    app.type_text("zz")
    wait_for(lambda: folder(app)["name_filter"] == "zz", "a filter again")
    app.open_folder(home / "Documents")
    at(app, home / "Documents")
    assert folder(app)["name_filter"] == ""
    assert sorted(folder(app)["items"]) == listing(home / "Documents")


# --- E14-05 ----------------------------------------------------------------------------

def test_E14_05_swap_panes(app, home):
    left, right = home / "Downloads", home / "Documents"
    app.open_folder(left)
    app.press("f3")
    wait_for(lambda: app.state()["pane"]["open"], "two panes")
    app.action("win.pane-go", s(str(right)))
    wait_for(lambda: app.state()["pane"]["path"] == str(right), "the right pane on Documents")

    app.press("ctrl+u")
    at(app, right)
    wait_for(lambda: app.state()["pane"]["path"] == str(left), "Downloads on the right")
    # The pane lists the folder once it has read it.
    wait_for(lambda: sorted(app.state()["pane"]["items"]) == listing(left), "Downloads listed on the right")

    app.press("ctrl+u")
    at(app, left)
    wait_for(lambda: app.state()["pane"]["path"] == str(right), "back as they were")
    # Swapping is navigation: Back returns the left pane to where it was.
    app.press("alt+Left")
    at(app, right)


# --- E14-06 ----------------------------------------------------------------------------

def test_E14_06_save_and_revert_a_markdown_file(app, home):
    notes = home / "Documents" / "Notes"
    notes.mkdir(exist_ok=True)
    doc = notes / "plan.md"
    doc.write_text("# Plan\n\nFirst.\n")
    app.open_folder(notes)
    app.select("plan.md")
    # The command Return runs: a key sent before the list has the keyboard
    # focus opened nothing on CI (P14-T87).
    app.action("win.open-selected")
    wait_for(lambda: app.state()["tools"]["page"] == "markdown", "the Markdown page")
    md = lambda: app.state()["markdown"]  # noqa: E731
    wait_for(lambda: md()["buffer"] == doc.read_text(), "the file in the editor")

    # An edit is only in the editor until Ctrl+S.
    app.action("win.md-edit", s("# Plan\n\nFirst.\n\n## Second\n"))
    wait_for(lambda: md()["modified"], "the edit")
    assert doc.read_text() == "# Plan\n\nFirst.\n"
    assert md()["outline"] == ["Plan", "Second"]
    app.press("ctrl+s")
    wait_for(lambda: doc.read_text() == "# Plan\n\nFirst.\n\n## Second\n", "the file saved")
    wait_for(lambda: not md()["modified"], "nothing left to save")
    assert app.state()["last_toast"] == "Saved"

    # Revert throws away an edit and reads the file again.
    app.action("win.md-edit", s("gone"))
    wait_for(lambda: md()["modified"], "a second edit")
    app.action("win.md-revert")
    wait_for(lambda: md()["buffer"] == doc.read_text() and not md()["modified"], "the file again")


# --- E14-07 ----------------------------------------------------------------------------

def test_E14_07_zoom_with_the_keyboard_and_after_a_restart(app_factory, home):
    app = app_factory()
    app.open_folder(home / "Documents")
    size = lambda a: folder(a)["row_size"]  # noqa: E731
    assert size(app) == "medium"
    app.press("ctrl+minus")
    wait_for(lambda: size(app) == "small", "smaller")
    app.press("ctrl+minus")
    app.wait_idle()
    assert size(app) == "small", "small is the smallest"
    app.press("ctrl+0")
    wait_for(lambda: size(app) == "medium", "the normal size")
    app.press("ctrl+equal")
    wait_for(lambda: size(app) == "large", "larger")
    app.press("ctrl+equal")
    app.wait_idle()
    assert size(app) == "large", "large is the largest"

    quit_app(app)
    again = app_factory()
    again.open_folder(home / "Documents")
    at(again, home / "Documents")
    assert size(again) == "large", "the size is kept"


# --- E14-08 ----------------------------------------------------------------------------

def test_E14_08_delete_permanently_asks_first(app, home):
    folder_path = home / "Documents" / "shred"
    folder_path.mkdir()
    (folder_path / "secret.txt").write_text("x")
    (folder_path / "keep.txt").write_text("y")
    trash = home / ".local" / "share" / "Trash" / "files"
    in_trash = sorted(p.name for p in trash.iterdir()) if trash.exists() else []
    app.open_folder(folder_path)
    at(app, folder_path)
    app.select("secret.txt")
    wait_for(lambda: folder(app)["selection"] == ["secret.txt"], "the file selected")

    # Escape keeps the file.
    app.press("shift+Delete")
    wait_for(lambda: app.state()["dialog"] == "delete", "the question")
    app.press("escape")
    wait_for(lambda: not app.state()["dialog"], "the question gone")
    app.wait_idle()
    assert (folder_path / "secret.txt").exists()

    # Confirmed, the file is gone: not in the Trash, and not offered for Undo.
    undo_before = app.state()["ops"]["undo"]
    app.press("shift+Delete")
    wait_for(lambda: app.state()["dialog"] == "delete", "the question again")
    app.action("win.delete-confirm")
    wait_for(lambda: not (folder_path / "secret.txt").exists(), "the file deleted")
    app.wait_idle()
    assert (folder_path / "keep.txt").exists(), "only the selection"
    now = sorted(p.name for p in trash.iterdir()) if trash.exists() else []
    assert now == in_trash, "nothing went to the Trash"
    assert app.state()["ops"]["undo"] == undo_before, "a permanent delete cannot be undone"
    wait_for(lambda: sorted(folder(app)["items"]) == ["keep.txt"], "the view to follow")


# --- E14-09 ----------------------------------------------------------------------------

def test_E14_09_open_with_another_app(session, home, app_factory, tmp_path):
    """Open With lists the apps for the file's type and opens the file in the
    one chosen. The two apps are stand-ins that note the file they were given."""
    apps = home.path / ".local" / "share" / "applications"
    apps.mkdir(parents=True, exist_ok=True)
    marks = {}
    for name in ("Fake Editor", "Fake Viewer"):
        slug = name.replace(" ", "-").lower()
        script = tmp_path / f"{slug}.sh"
        marks[name] = tmp_path / f"{slug}.opened"
        script.write_text(f'#!/bin/sh\nprintf "%s" "$1" > "{marks[name]}"\n')
        script.chmod(0o755)
        (apps / f"{slug}.desktop").write_text(
            f"[Desktop Entry]\nType=Application\nName={name}\nExec={script} %f\n"
            "MimeType=text/plain;\n")
    (apps / "mimeinfo.cache").write_text(
        "[MIME Cache]\ntext/plain=fake-editor.desktop;fake-viewer.desktop;\n")
    target = home / "Documents" / "openme.txt"
    target.write_text("hello")

    app = app_factory()
    app.open_folder(target.parent)
    at(app, target.parent)
    app.select("openme.txt")
    wait_for(lambda: folder(app)["selection"] == ["openme.txt"], "the file selected")
    app.action("win.open-with")
    wait_for(lambda: app.state()["dialog"] == "open-with", "the Open With dialog")
    names = app.a11y_names()
    assert "Fake Editor" in names and "Fake Viewer" in names, "both apps listed"
    app.a11y_click("Fake Viewer")
    wait_for(lambda: marks["Fake Viewer"].exists(), "the chosen app to start")
    assert marks["Fake Viewer"].read_text() == str(target)
    assert not marks["Fake Editor"].exists(), "only the chosen one"
    wait_for(lambda: not app.state()["dialog"], "the dialog to close")


# --- E14-10 ----------------------------------------------------------------------------

def test_E14_10_home_and_reload_from_the_keyboard(app, home):
    deep = home / "Documents" / "Projects"
    app.open_folder(deep)
    at(app, deep)
    app.press("alt+Home")
    at(app, home.path)
    app.press("alt+Left")
    at(app, deep)
    # Reload keeps the folder, its selection and Back.
    names = folder(app)["items"]
    app.select(names[0])
    wait_for(lambda: folder(app)["selection"] == [names[0]], "a selection")
    app.press("ctrl+r")
    at(app, deep)
    wait_for(lambda: folder(app)["selection"] == [names[0]], "the selection kept")
    assert app.state()["navigation"]["can_go_back"]


# --- E14-11 ----------------------------------------------------------------------------

def test_E14_11_settings_survive_a_restart(app_factory, home):
    """Everything a person sets comes back at the next start."""
    app = app_factory()
    docs = home / "Documents"
    app.open_folder(docs)
    at(app, docs)
    app.press("ctrl+2")                       # list view, for this folder
    app.action("win.sort-by", s("size"))      # by size
    app.action("win.sort-descending")     # largest first
    app.press("ctrl+h")                       # hidden files
    app.press("ctrl+minus")                   # smaller rows
    wait_for(lambda: (f := folder(app))["view_mode"] == "list" and f["sort"] == "size"
             and f["descending"] and f["show_hidden"] and f["row_size"] == "small", "the settings")
    preview = steward(app, "get", "preview-visible") == "true"
    app.action("win.toggle-preview")
    wait_for(lambda: steward(app, "get", "preview-visible") == str(not preview).lower(),
             "the preview pane toggled")
    quit_app(app)

    again = app_factory()
    again.open_folder(docs)
    f = at(again, docs)
    assert (f["view_mode"], f["sort"], f["descending"], f["show_hidden"], f["row_size"]) == \
        ("list", "size", True, True, "small")
    assert steward(again, "get", "preview-visible") == str(not preview).lower()
    # The view belongs to Documents, not to every folder.
    again.open_folder(home / "Music")
    assert at(again, home / "Music")["view_mode"] == steward(again, "get", "default-view").strip("'")


# --- E14-12 ----------------------------------------------------------------------------

def translations(lang: str) -> dict[str, str]:
    """msgid -> msgstr from po/<lang>.po, translated entries only."""
    text = (PO / f"{lang}.po").read_text()
    pairs = {}
    for block in text.split("\n\n"):
        if "msgctxt" in block or "msgid_plural" in block or "#, fuzzy" in block:
            continue
        mid = re.search(r'^msgid ((?:".*"\n?)+)', block, re.M)
        mstr = re.search(r'^msgstr ((?:".*"\n?)+)', block, re.M)
        if not (mid and mstr):
            continue
        join = lambda m: "".join(re.findall(r'"(.*)"', m.group(1)))  # noqa: E731
        msgid, msgstr = join(mid), join(mstr)
        if msgid and msgstr and msgstr != msgid:
            pairs[msgid] = msgstr
    return pairs


LANGUAGES = {"de": "de_DE", "es": "es_ES", "fr": "fr_FR", "ja": "ja_JP", "zh_CN": "zh_CN"}


@pytest.mark.parametrize("lang", list(LANGUAGES))
def test_E14_12_the_main_window_in_every_language(app_factory, home, lang):
    """Every label on the main window that has a translation shows it: no
    English left where the language has its own words."""
    english = app_factory()
    english.open_folder(home / "Documents")
    at(english, home / "Documents")
    shown_in_english = english.a11y_names()
    quit_app(english)

    words = translations(lang)
    # Names of real files and folders (Documents, Projects…) are the
    # person's data, shown as they are on disk in every language; only the
    # interface's own labels must change.
    on_disk = {p.name for p in home.path.rglob("*")} | set(home.path.parts)
    expected = {name: words[name] for name in shown_in_english if name in words and name not in on_disk}
    assert len(expected) >= 15, f"few translated labels found for {lang}: {sorted(expected)}"

    locale = f"{LANGUAGES[lang]}.UTF-8"
    app = app_factory(extra_env={"LANG": locale, "LC_ALL": locale, "LANGUAGE": lang})
    app.open_folder(home / "Documents")
    at(app, home / "Documents")
    names = app.a11y_names()
    untranslated = sorted(e for e in expected if e in names and expected[e] not in names)
    missing = sorted(t for t in expected.values() if t not in names)
    assert not untranslated, f"{lang}: still in English: {untranslated}"
    assert len(missing) <= len(expected) // 5, f"{lang}: translations not shown: {missing}"
    problems = [line for line in app.log_text().splitlines() if PROBLEM.search(line)]
    assert not problems, f"{lang}: QML problems: {problems[:5]}"
