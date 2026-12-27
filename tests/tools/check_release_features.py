# SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Release packages are built without the development features.

`e2e` compiles in the test interface and `observe` the OTLP span exporter
and the QML profiler switch (P14-T68, P14-T69). Neither may reach what end
users install, so no build of a release package may turn them on: the .deb,
the Snap, the Flatpak, the Arch package and the release workflow.

    python3 tests/tools/check_release_features.py

Exit 0: clean. Exit 1: a release build names a development feature, printed
as path:line: text.
"""

import re
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
RELEASE_BUILDS = [
    REPO / "packaging" / "build-deb",
    REPO / "snap" / "snapcraft.yaml",
    REPO / "packaging" / "arch" / "PKGBUILD",
    REPO / ".github" / "workflows" / "release.yml",
    *sorted((REPO / "packaging" / "flatpak").glob("*.yml")),
]
DEV_FEATURES = re.compile(r"\b(e2e|observe)\b")
CARGO = re.compile(r"\bcargo\s+(build|install|run|rustc)\b|--features|--all-features")


def main() -> int:
    problems = []
    for path in RELEASE_BUILDS:
        if not path.exists():
            continue
        for number, line in enumerate(path.read_text().splitlines(), 1):
            if CARGO.search(line) and (DEV_FEATURES.search(line) or "--all-features" in line):
                problems.append(f"{path.relative_to(REPO)}:{number}: {line.strip()}")
    for problem in problems:
        print(problem)
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
