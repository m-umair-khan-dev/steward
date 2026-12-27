# SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""The overview in docs/PROGRESS.md, made from the phase files.

Each phase's tasks live in docs/progress/phase-NN-*.md, and what waits for a
person in docs/progress/human-checks.md. docs/PROGRESS.md stays short: it
holds the current phase and what is next, written by hand, and between the
`progress-summary` markers a table of the phases and a list of the tasks that
are not done yet, which this script writes.

    python3 tests/tools/progress_summary.py          # rewrite the overview
    python3 tests/tools/progress_summary.py --check  # exit 1 if it is stale

A task is a table row whose first cell is a task ID (P14-T65, P8-S1); it is
done when its status starts with "done".
"""

import re
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
INDEX = REPO / "docs" / "PROGRESS.md"
PHASES = REPO / "docs" / "progress"
BEGIN = "<!-- progress-summary: begin (tests/tools/progress_summary.py writes this part) -->"
END = "<!-- progress-summary: end -->"
TASK_ID = re.compile(r"^P\d+-[A-Z]+\d+[a-z]?$")


def cells(line: str) -> list[str]:
    return [c.strip() for c in line.strip().strip("|").split("|")]


def short(text: str, limit: int) -> str:
    text = text.replace("|", "\\|")
    return text if len(text) <= limit else text[: limit - 1].rstrip() + "…"


def summary() -> str:
    phase_rows, open_rows = [], []
    for path in sorted(PHASES.glob("phase-*.md")):
        lines = path.read_text().splitlines()
        title = lines[0].lstrip("# ").strip()
        link = f"[{path.name}](progress/{path.name})"
        done = total = 0
        for line in lines:
            if not line.startswith("| "):
                continue
            row = cells(line)
            if len(row) < 3 or not TASK_ID.match(row[0]):
                continue
            total += 1
            if row[2].lower().startswith("done"):
                done += 1
            else:
                open_rows.append(f"| {row[0]} | {short(row[1], 70)} | {short(row[2], 50)} | {link} |")
        phase_rows.append(f"| {short(title, 80)} | {done} of {total} | {link} |")
    human = (PHASES / "human-checks.md").read_text().splitlines()
    waiting = sum(1 for line in human if line.startswith("- "))
    parts = [
        BEGIN,
        "",
        "## Phases",
        "",
        "| Phase | Tasks done | Details |",
        "|---|---|---|",
        *phase_rows,
        "",
        "## Tasks not done yet",
        "",
        "| ID | Task | Status | Details |",
        "|---|---|---|---|",
        *(open_rows or ["| | Nothing open | | |"]),
        "",
        "## Waiting for a human",
        "",
        f"{waiting} checks need real hardware, a real desktop session, a decision or a secret"
        " (AGENTS.md rule 9): [progress/human-checks.md](progress/human-checks.md).",
        "",
        END,
    ]
    return "\n".join(parts)


def main() -> int:
    text = INDEX.read_text()
    if BEGIN not in text or END not in text:
        print(f"{INDEX.relative_to(REPO)}: the progress-summary markers are missing")
        return 1
    before, rest = text.split(BEGIN, 1)
    after = rest.split(END, 1)[1]
    fresh = before + summary() + after
    if "--check" in sys.argv[1:]:
        if fresh != text:
            print(f"{INDEX.relative_to(REPO)} is out of date: run python3 tests/tools/progress_summary.py")
            return 1
        return 0
    INDEX.write_text(fresh)
    return 0


if __name__ == "__main__":
    sys.exit(main())
