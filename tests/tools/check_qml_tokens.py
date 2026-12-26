# SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Text in the QML follows the system's text size (UX_GUIDELINES F1, T8).

Every UI font size goes through Theme.px() or a Theme text role, so GNOME's
Large Text makes Steward's text bigger too (WCAG 1.4.4). This fails on a
literal font size above 10 px. Smaller literals are allowed: they are the
letters printed inside a fixed-size badge or icon, which must not grow out
of it. TipScene.qml draws miniature illustrations, not UI text, and is
skipped.

    python3 tests/tools/check_qml_tokens.py [files...]

Exit 0: clean. Exit 1: violations, printed as path:line: text.
"""

import re
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
QML = REPO / "crates" / "app" / "qml"
SKIP = {"TipScene.qml"}
LITERAL = re.compile(r"pixelSize:\s*(\d+)\b(?!\.)")


def shown(path: Path) -> str:
    return str(path.relative_to(REPO)) if path.is_relative_to(REPO) else str(path)


def violations(path: Path):
    for number, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
        for match in LITERAL.finditer(line):
            if int(match.group(1)) > 10:
                yield f"{shown(path)}:{number}: {line.strip()}"


def main(argv: list[str]) -> int:
    files = [Path(a).resolve() for a in argv] or sorted(QML.glob("*.qml"))
    found = [v for f in files if f.name not in SKIP for v in violations(f)]
    for v in found:
        print(v)
    if found:
        print(f"{len(found)} fixed font size(s): use Theme.px(n) or a Theme text role",
              file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
