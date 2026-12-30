# SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""The release notes are written for the person using Steward (P14-T52;
docs/release/releasing.md, "What's New"). They appear in the What's New dialog,
Steward's update dialog, the website and the top of each GitHub Release.

Checks what a machine can check: the form, the formatting the dialogs
understand, and words that only make sense to the people building Steward.
Whether a line says something a person would notice is for the reviewer."""

import re
import subprocess
import sys
from pathlib import Path

import pytest

REPO = Path(__file__).resolve().parents[2]
NOTES = sorted((REPO / "site/src/content/changelog").glob("*.md"))

# Words for contributors, not for the person using Steward.
BUILDERS = re.compile(
    r"\bP\d+-T\d+\b|#\d+\b|pull request|\bPR\b|\bCI\b|\bcommits?\b|refactor|website|\bsite\b|README"
    r"|\bADR\b|\.rs\b|\.qml\b|\.py\b|unit tests?|end-to-end|\bscenarios?\b|\bclippy\b|\bcargo\b",
    re.IGNORECASE)
# The dialogs understand **bold** and nothing else.
FORMATTING = re.compile(r"(?<![*\w])\*(?!\*)[^*\n]+?\*(?![*\w])|`|<[a-zA-Z/]|\]\(|^#", re.MULTILINE)


def version_of(path: Path) -> tuple[int, ...]:
    return tuple(int(p) for p in path.stem.split("."))


def parts(path: Path) -> tuple[dict, list[str]]:
    front, body = path.read_text().split("---", 2)[1:]
    meta = dict(line.split(": ", 1) for line in front.strip().splitlines() if ": " in line)
    return meta, [line for line in body.splitlines() if line.strip()]


@pytest.mark.parametrize("path", NOTES, ids=lambda p: p.stem)
def test_written_for_the_person_using_steward(path):
    meta, lines = parts(path)
    assert meta.get("version") == path.stem and meta.get("date") and meta.get("summary"), "front matter"
    assert meta.get("title", "").startswith("Steward ")
    for line in [meta["summary"], *lines]:
        assert not FORMATTING.search(line), f"only **bold**, as the dialogs show the rest as raw characters: {line}"
        found = BUILDERS.search(line)
        assert not found, f"{found.group(0)!r} is for contributors, not for the person using Steward: {line}"
    for line in lines:
        assert line.startswith("- **"), f"one line per change, starting with a bold label: {line}"


@pytest.mark.parametrize("path", [p for p in NOTES if version_of(p) >= (1, 14, 0)], ids=lambda p: p.stem)
def test_the_form_since_1_14(path):
    meta, lines = parts(path)
    assert meta["title"] == f"Steward {path.stem}"
    assert 1 <= len(lines) <= 6, "at most six lines"
    for line in lines:
        assert re.match(r"^- \*\*[^*]+\*\*: \S", line), f"- **Label**: what changed: {line}"
    fixes = [i for i, line in enumerate(lines) if line.startswith("- **Fixed**")]
    assert fixes == list(range(len(lines) - len(fixes), len(lines))), "new things first, fixes last"


def test_a_release_starts_with_whats_new(tmp_path):
    """The update dialog shows the "What's new" section only; the pull
    requests are numbered, so older Steward versions skip them too."""
    newest = max(NOTES, key=version_of)
    generated = tmp_path / "generated.md"
    generated.write_text("## What's Changed\n* P1-T01: A task by @x in https://github.com/o/r/pull/1\n")
    body = subprocess.run([sys.executable, "-I", str(REPO / "packaging/release-body"), newest.stem, str(generated)],
                          capture_output=True, text=True, check=True).stdout
    assert body.startswith(f"## What's new in Steward {newest.stem}\n")
    bullets = [line for line in body.splitlines() if line.startswith(("- ", "* "))]
    short = [line.partition(". ")[0] + "." if ". " in line else line for line in parts(newest)[1]]
    assert bullets == short, "the only bulleted lines are the notes' labels and first sentences"
    assert parts(newest)[0]["summary"].strip() in body.split("## Install", 1)[0]
    assert "1. P1-T01: A task" in body.split("## For contributors", 1)[1]


@pytest.mark.parametrize("path", [p for p in NOTES if version_of(p) >= (1, 16, 0)], ids=lambda p: p.stem)
def test_each_first_sentence_stands_alone(path):
    """Since 1.16.0 the update dialog shows each line's label and first
    sentence only (packaging/release-body), so that sentence has to say
    what the person gets on its own, and briefly."""
    meta, lines = parts(path)
    assert len(meta["summary"]) <= 140, "the summary is one short sentence"
    for line in lines:
        first = line.partition(". ")[0]
        assert len(first) <= 200, f"a short first sentence: {first}"
        assert not re.search(r"\b(e\.g|i\.e|etc|vs)$", first), f"an abbreviation ends the first sentence early: {first}"
