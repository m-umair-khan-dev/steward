# SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Writes tests/e2e/durations.json from end-to-end JUnit reports.

CI splits the end-to-end suite over several machines and deals the tests out
by these times (tests/e2e/conftest.py), so the shards finish together. Run it
after the suite grows or slows noticeably, with the reports of one full run
(each shard's artifacts hold artifacts/e2e/junit.xml):

    python3 -I tests/tools/e2e_durations.py shard-*/e2e/junit.xml
"""

import json
import sys
import xml.etree.ElementTree as ET
from pathlib import Path

OUT = Path(__file__).resolve().parents[2] / "tests" / "e2e" / "durations.json"


def main(reports: list[str]) -> int:
    if not reports:
        print(__doc__, file=sys.stderr)
        return 2
    times: dict[str, float] = {}
    for report in reports:
        for case in ET.parse(report).iter("testcase"):
            module = case.get("classname", "").split(".")[-1]
            times[f"{module}::{case.get('name')}"] = round(float(case.get("time", 0)), 1)
    OUT.write_text(json.dumps(dict(sorted(times.items())), indent=1, ensure_ascii=False) + "\n")
    print(f"{len(times)} tests, {sum(times.values()) / 60:.0f} min in all -> {OUT}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
